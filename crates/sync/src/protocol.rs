//! The sync conversation over an open session (docs/PLAN.md §6):
//! `HELLO` both ways → client `CHANGES`/`ACK` batches → server batches →
//! missing files (`BLOB_GET`/`BLOB`) both ways → `BYE`.
//!
//! Each side remembers, per peer, the last of its own changes the peer
//! acknowledged, and sends only newer rows next time. Each batch is applied
//! in one transaction; resending a batch is harmless.

use crate::channel::Channel;
use crate::error::{Error, Result};
use crate::identity::{self, Identity};
use crate::lease;
use crate::merge::{self, Applied, BATCH_ROWS};
use crate::rows::Change;
use crate::session::{self, Accepted};
use opendocx_core::blobs;
use opendocx_core::db::{now_ms, Db, SCHEMA_VERSION};
use opendocx_core::settings;
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::net::TcpStream;
use std::path::{Path, PathBuf};

/// How this device syncs.
#[derive(Debug, Clone)]
pub struct SyncOptions {
    /// Folder of the content-addressed files (`app_data/blobs`); `None`
    /// skips file transfer.
    pub blobs_dir: Option<PathBuf>,
    pub app_version: String,
    /// "Traer el talonario a este dispositivo": ask the peer for the lease
    /// once all changes are exchanged.
    pub want_lease: bool,
}

impl SyncOptions {
    pub fn new(blobs_dir: Option<PathBuf>) -> Self {
        SyncOptions {
            blobs_dir,
            app_version: env!("CARGO_PKG_VERSION").to_owned(),
            want_lease: false,
        }
    }
}

/// What happened to the talonario in a session.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaseMove {
    #[default]
    None,
    /// This device now holds it.
    Received,
    /// This device handed it to the peer.
    Given,
    /// Asked for it, but the peer does not hold it.
    Refused,
}

/// What a sync did, for the status line and the log.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct SyncReport {
    /// Rows sent to the peer.
    pub sent: usize,
    /// What the peer's rows did here.
    pub received: Applied,
    /// Files fetched from the peer.
    pub blobs_received: usize,
    pub lease: LeaseMove,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "SCREAMING_SNAKE_CASE")]
enum Msg {
    Hello {
        device_id: String,
        installation_id: Option<String>,
        schema_version: u32,
        app_version: String,
    },
    Changes {
        rows: Vec<Change>,
        /// The sender's sequence number of the last row in this batch.
        upto: i64,
        /// No more batches follow.
        done: bool,
    },
    Ack {
        watermark: i64,
    },
    BlobGet {
        hash: String,
    },
    /// Followed by one message holding the bytes.
    Blob {
        hash: String,
        size: u64,
    },
    BlobMissing {
        hash: String,
    },
    BlobsDone,
    LeaseRequest,
    LeaseSkip,
    /// The holder already committed the transfer when it sends this.
    LeaseGrant {
        lease: Change,
        counters: Vec<Change>,
    },
    LeaseRefused {
        code: String,
    },
    Bye,
    Error {
        code: String,
    },
}

/// Refusals one device can report to the other.
const PEER_REFUSALS: [&str; 2] = ["schema_mismatch", "different_installation"];

fn recv(channel: &mut Channel) -> Result<Msg> {
    match channel.recv_json()? {
        Msg::Error { code } => Err(Error::Refused(
            PEER_REFUSALS
                .iter()
                .find(|known| **known == code)
                .copied()
                .unwrap_or("peer_error"),
        )),
        message => Ok(message),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Client,
    Server,
}

/// Client: syncs with the paired device `peer` over a connected stream.
pub fn sync(
    db: &mut Db,
    identity: &Identity,
    peer: &str,
    stream: TcpStream,
    options: &SyncOptions,
) -> Result<SyncReport> {
    let channel = session::open(db, identity, peer, stream)?;
    sync_over(db, peer, channel, options)
}

/// Client: syncs with the paired device `peer` over a session already open
/// ([`session::open`] or [`session::open_any`]).
pub fn sync_over(
    db: &mut Db,
    peer: &str,
    mut channel: Channel,
    options: &SyncOptions,
) -> Result<SyncReport> {
    let addr = channel.peer_addr().map(|a| a.to_string());
    let outcome = converse(db, &mut channel, peer, options, Role::Client, None);
    finish(db.conn(), peer, addr.as_deref(), &outcome)?;
    outcome
}

/// Server: runs the conversation of an accepted session.
pub(crate) fn serve(
    db: &mut Db,
    accepted: Accepted,
    options: &SyncOptions,
) -> Result<(String, SyncReport)> {
    let Accepted {
        mut channel,
        peer,
        first,
    } = accepted;
    let addr = channel.peer_addr().map(|a| a.ip().to_string());
    let outcome = converse(db, &mut channel, &peer, options, Role::Server, Some(first));
    finish(db.conn(), &peer, addr.as_deref(), &outcome)?;
    outcome.map(|report| (peer, report))
}

fn converse(
    db: &mut Db,
    channel: &mut Channel,
    peer: &str,
    options: &SyncOptions,
    role: Role,
    first: Option<Vec<u8>>,
) -> Result<SyncReport> {
    let installation = settings::installation_id(db.conn())?;
    let hello = Msg::Hello {
        device_id: db.device_id().to_owned(),
        installation_id: installation.clone(),
        schema_version: SCHEMA_VERSION,
        app_version: options.app_version.clone(),
    };
    let theirs = match first {
        Some(bytes) => serde_json::from_slice(&bytes)?,
        None => {
            channel.send_json(&hello)?;
            recv(channel)?
        }
    };
    let Msg::Hello {
        device_id,
        installation_id,
        schema_version,
        ..
    } = theirs
    else {
        return Err(Error::Protocol("expected_hello"));
    };
    if device_id != peer {
        return Err(Error::Protocol("device_id_mismatch"));
    }
    let refusal = if schema_version != SCHEMA_VERSION {
        Some("schema_mismatch")
    } else if installation.is_none() || installation_id != installation {
        Some("different_installation")
    } else {
        None
    };
    if let Some(code) = refusal {
        channel.send_json(&Msg::Error { code: code.into() })?;
        return Err(Error::Refused(code));
    }
    if role == Role::Server {
        channel.send_json(&hello)?;
    }

    let mut report = SyncReport::default();
    if role == Role::Client {
        report.sent = send_changes(db, channel, peer)?;
        report.received = receive_changes(db, channel, peer)?;
        report.blobs_received = fetch_blobs(db.conn(), channel, options)?;
        answer_blobs(db.conn(), channel, options)?;
        report.lease = request_lease(db, channel, peer, options.want_lease)?;
        if answer_lease(db, channel, peer)? {
            report.lease = LeaseMove::Given;
        }
        channel.send_json(&Msg::Bye)?;
        expect_bye(channel)?;
    } else {
        report.received = receive_changes(db, channel, peer)?;
        report.sent = send_changes(db, channel, peer)?;
        answer_blobs(db.conn(), channel, options)?;
        report.blobs_received = fetch_blobs(db.conn(), channel, options)?;
        let given = answer_lease(db, channel, peer)?;
        report.lease = request_lease(db, channel, peer, options.want_lease)?;
        if given {
            report.lease = LeaseMove::Given;
        }
        expect_bye(channel)?;
        channel.send_json(&Msg::Bye)?;
    }
    Ok(report)
}

fn expect_bye(channel: &mut Channel) -> Result<()> {
    match recv(channel)? {
        Msg::Bye => Ok(()),
        _ => Err(Error::Protocol("expected_bye")),
    }
}

/// Asks the peer for the talonario if wanted (and not already held here).
fn request_lease(db: &mut Db, channel: &mut Channel, peer: &str, want: bool) -> Result<LeaseMove> {
    if !want || lease::holds(db.conn(), db.device_id())? {
        channel.send_json(&Msg::LeaseSkip)?;
        return Ok(LeaseMove::None);
    }
    channel.send_json(&Msg::LeaseRequest)?;
    match recv(channel)? {
        Msg::LeaseGrant { lease, counters } => {
            // Counters first, then the lease, in one transaction.
            let mut rows = counters;
            rows.push(lease);
            crate::write(db, |tx| merge::apply_batch(tx, peer, &rows))?;
            if lease::holds(db.conn(), db.device_id())? {
                Ok(LeaseMove::Received)
            } else {
                Err(Error::Protocol("bad_lease_grant"))
            }
        }
        Msg::LeaseRefused { .. } => Ok(LeaseMove::Refused),
        _ => Err(Error::Protocol("expected_lease_answer")),
    }
}

/// Answers the peer's lease request. True if the talonario was handed over.
fn answer_lease(db: &mut Db, channel: &mut Channel, peer: &str) -> Result<bool> {
    match recv(channel)? {
        Msg::LeaseSkip => Ok(false),
        Msg::LeaseRequest => match lease::grant(db, peer) {
            Ok((lease, counters)) => {
                channel.send_json(&Msg::LeaseGrant { lease, counters })?;
                Ok(true)
            }
            Err(Error::Refused(code)) => {
                channel.send_json(&Msg::LeaseRefused { code: code.into() })?;
                Ok(false)
            }
            Err(other) => Err(other),
        },
        _ => Err(Error::Protocol("expected_lease_request")),
    }
}

fn ensure_state(conn: &Connection, peer: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO sync_state (peer_device_id) VALUES (?1) ON CONFLICT DO NOTHING",
        [peer],
    )?;
    Ok(())
}

/// The last of this device's changes that `peer` acknowledged.
fn acked(conn: &Connection, peer: &str) -> Result<i64> {
    Ok(conn
        .query_row(
            "SELECT last_seq_acked FROM sync_state WHERE peer_device_id = ?1",
            [peer],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

fn send_changes(db: &mut Db, channel: &mut Channel, peer: &str) -> Result<usize> {
    ensure_state(db.conn(), peer)?;
    let mut after = acked(db.conn(), peer)?;
    let mut sent = 0;
    loop {
        let rows = merge::feed(db.conn(), after, BATCH_ROWS)?;
        let done = rows.len() < BATCH_ROWS;
        let upto = rows.last().map_or(after, |change| change.seq);
        sent += rows.len();
        channel.send_json(&Msg::Changes { rows, upto, done })?;
        match recv(channel)? {
            Msg::Ack { watermark } if watermark == upto => {}
            _ => return Err(Error::Protocol("expected_ack")),
        }
        db.conn().execute(
            "UPDATE sync_state SET last_seq_acked = ?2 WHERE peer_device_id = ?1",
            rusqlite::params![peer, upto],
        )?;
        after = upto;
        if done {
            return Ok(sent);
        }
    }
}

fn receive_changes(db: &mut Db, channel: &mut Channel, peer: &str) -> Result<Applied> {
    ensure_state(db.conn(), peer)?;
    let mut total = Applied::default();
    loop {
        let Msg::Changes { rows, upto, done } = recv(channel)? else {
            return Err(Error::Protocol("expected_changes"));
        };
        total += crate::write(db, |tx| {
            let applied = merge::apply_batch(tx, peer, &rows)?;
            tx.execute(
                "UPDATE sync_state SET last_seq_received = ?2 WHERE peer_device_id = ?1",
                rusqlite::params![peer, upto],
            )?;
            Ok(applied)
        })?;
        channel.send_json(&Msg::Ack { watermark: upto })?;
        if done {
            return Ok(total);
        }
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Files listed in `blobs` but missing from the folder.
fn missing_blobs(conn: &Connection, dir: &Path) -> Result<Vec<String>> {
    let mut statement = conn.prepare("SELECT hash FROM blobs ORDER BY hash")?;
    let hashes = statement.query_map([], |row| row.get::<_, String>(0))?;
    let mut missing = Vec::new();
    for hash in hashes {
        let hash = hash?;
        if blobs::is_hash(&hash) && !dir.join(&hash).is_file() {
            missing.push(hash);
        }
    }
    Ok(missing)
}

fn fetch_blobs(conn: &Connection, channel: &mut Channel, options: &SyncOptions) -> Result<usize> {
    let mut fetched = 0;
    if let Some(dir) = &options.blobs_dir {
        for hash in missing_blobs(conn, dir)? {
            channel.send_json(&Msg::BlobGet { hash: hash.clone() })?;
            match recv(channel)? {
                Msg::Blob { hash: sent, size } if sent == hash => {
                    let bytes = channel.recv()?;
                    // The name is the SHA-256 of the content: check before keeping it.
                    if bytes.len() as u64 != size || sha256_hex(&bytes) != hash {
                        return Err(Error::Protocol("blob_damaged"));
                    }
                    std::fs::create_dir_all(dir).map_err(Error::Io)?;
                    let partial = dir.join(format!("{hash}.part"));
                    std::fs::write(&partial, &bytes).map_err(Error::Io)?;
                    std::fs::rename(&partial, dir.join(&hash)).map_err(Error::Io)?;
                    fetched += 1;
                }
                Msg::BlobMissing { hash: sent } if sent == hash => {}
                _ => return Err(Error::Protocol("expected_blob")),
            }
        }
    }
    channel.send_json(&Msg::BlobsDone)?;
    Ok(fetched)
}

fn answer_blobs(conn: &Connection, channel: &mut Channel, options: &SyncOptions) -> Result<()> {
    loop {
        match recv(channel)? {
            Msg::BlobGet { hash } => {
                // Only files listed in the synced `blobs` table are ever sent.
                let bytes = match &options.blobs_dir {
                    Some(dir) if blobs::exists(conn, &hash)? => blobs::read(dir, &hash).ok(),
                    _ => None,
                };
                match bytes {
                    Some(bytes) => {
                        channel.send_json(&Msg::Blob {
                            hash,
                            size: bytes.len() as u64,
                        })?;
                        channel.send(&bytes)?;
                    }
                    None => channel.send_json(&Msg::BlobMissing { hash })?,
                }
            }
            Msg::BlobsDone => return Ok(()),
            _ => return Err(Error::Protocol("expected_blob_request")),
        }
    }
}

/// Records the result for the status line ("Sincronizado hace 2 min").
fn finish(
    conn: &Connection,
    peer: &str,
    addr: Option<&str>,
    outcome: &Result<SyncReport>,
) -> Result<()> {
    ensure_state(conn, peer)?;
    match outcome {
        Ok(_) => {
            conn.execute(
                "UPDATE sync_state SET last_sync_at = ?2, last_error = NULL WHERE peer_device_id = ?1",
                rusqlite::params![peer, now_ms() as i64],
            )?;
            identity::record_seen(conn, peer, addr)?;
        }
        Err(error) => {
            conn.execute(
                "UPDATE sync_state SET last_error = ?2 WHERE peer_device_id = ?1",
                rusqlite::params![peer, error.code()],
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rows;
    use crate::testutil::{self, Device};
    use opendocx_core::error::Error as CoreError;
    use opendocx_core::model::{ClientInput, DocKind, PaymentStatus};
    use opendocx_core::{clients, documents, numbering, privacy};
    use std::net::TcpStream;

    /// Every synced row (without the device's own sequence numbers), sorted.
    fn contents(conn: &Connection) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for table in &rows::TABLES {
            for change in rows::changed_after(conn, table, 0, usize::MAX).unwrap() {
                out.push((change.table, serde_json::to_string(&change.row).unwrap()));
            }
        }
        out.sort();
        out
    }

    #[test]
    fn two_databases_converge_over_loopback() {
        let (mut pc, client_id) = testutil::pc();
        let mut phone = Device::new();
        testutil::pair(&mut pc, &mut phone);
        let invoice = testutil::draft(&mut pc, DocKind::Factura, &client_id);
        let invoice = testutil::issue(&mut pc, &invoice.id).unwrap();

        let (report, _) = testutil::sync(&mut phone, &mut pc);
        assert!(report.received.changed > 0);
        assert_eq!(report.received.quarantined, 0);
        assert_eq!(report.blobs_received, 1, "the logo file travels too");
        assert_eq!(
            documents::get(phone.db.conn(), &invoice.id).unwrap(),
            invoice
        );
        assert_eq!(
            numbering::peek_number(phone.db.conn(), "F", 2026).unwrap(),
            2
        );
        let not_holder = testutil::draft(&mut phone, DocKind::Factura, &client_id);
        assert!(matches!(
            testutil::issue(&mut phone, &not_holder.id),
            Err(CoreError::LeaseNotHeld { .. })
        ));

        // Offline on both: the PC erases the client; afterwards the phone
        // edits that client, marks the invoice paid and writes a quote for them.
        pc.db
            .write(|tx| privacy::erase_client(tx, &client_id))
            .unwrap();
        phone
            .db
            .write(|tx| {
                clients::save_client(
                    tx,
                    Some(&client_id),
                    &ClientInput {
                        name: "Nombre Nuevo SL".into(),
                        nif: "B12345674".into(),
                        ..ClientInput::default()
                    },
                )?;
                documents::set_payment(tx, &invoice.id, PaymentStatus::Pagada, Some("2026-03-05"))
            })
            .unwrap();
        let quote = testutil::draft(&mut phone, DocKind::Presupuesto, &client_id);

        // Sync settles in a few rounds (no ping-pong) to identical data.
        let mut rounds = 0;
        loop {
            rounds += 1;
            let (mine, theirs) = testutil::sync(&mut phone, &mut pc);
            assert_eq!(mine.received.quarantined + theirs.received.quarantined, 0);
            if mine.received.changed + theirs.received.changed == 0 {
                break;
            }
            assert!(rounds < 5, "sync does not settle");
        }
        assert_eq!(contents(phone.db.conn()), contents(pc.db.conn()));
        for db in [&phone.db, &pc.db] {
            let client = clients::get_client(db.conn(), &client_id).unwrap();
            assert_eq!(client.data.name, privacy::ERASED_NAME, "erasure is sticky");
            assert!(client.data.nif.is_empty() && client.erased_at.is_some());
            let quote = documents::get(db.conn(), &quote.id).unwrap();
            assert!(quote.client.is_none() && quote.client_id.is_none());
            let paid = documents::get(db.conn(), &invoice.id).unwrap();
            assert_eq!(paid.payment_status, PaymentStatus::Pagada);
            assert_eq!(paid.content_hash, invoice.content_hash);
            assert_eq!(
                paid.client, invoice.client,
                "issued invoices keep their data"
            );
        }
    }

    #[test]
    fn a_dropped_link_during_transfer_never_gives_two_holders() {
        use crate::pairing::DeviceInfo;
        use crate::server::{self, ServerState};
        use std::net::{Ipv4Addr, TcpListener};

        let (mut pc, client_id) = testutil::pc();
        let mut phone = Device::new();
        testutil::pair(&mut pc, &mut phone);
        let first = testutil::draft(&mut pc, DocKind::Factura, &client_id);
        testutil::issue(&mut pc, &first.id).unwrap();
        testutil::sync(&mut phone, &mut pc);

        // The phone asks for the talonario and the link drops right after.
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let (pc_id, phone_id) = (pc.id(), phone.id());
        let device = DeviceInfo {
            name: "PC".into(),
            platform: "linux".into(),
        };
        let mut state = ServerState::new(device, pc.options());
        std::thread::scope(|scope| {
            let server = scope.spawn(|| {
                let (stream, _) = listener.accept().unwrap();
                server::serve(&mut pc.db, &pc.identity, &mut state, stream, &mut |_| false)
            });
            let stream = TcpStream::connect(addr).unwrap();
            let mut channel = session::open(&phone.db, &phone.identity, &pc_id, stream).unwrap();
            channel
                .send_json(&Msg::Hello {
                    device_id: phone_id.clone(),
                    installation_id: settings::installation_id(phone.db.conn()).unwrap(),
                    schema_version: SCHEMA_VERSION,
                    app_version: "prueba".into(),
                })
                .unwrap();
            assert!(matches!(recv(&mut channel).unwrap(), Msg::Hello { .. }));
            channel
                .send_json(&Msg::Changes {
                    rows: Vec::new(),
                    upto: 0,
                    done: true,
                })
                .unwrap();
            assert!(matches!(recv(&mut channel).unwrap(), Msg::Ack { .. }));
            loop {
                let Msg::Changes { upto, done, .. } = recv(&mut channel).unwrap() else {
                    panic!("expected changes");
                };
                channel.send_json(&Msg::Ack { watermark: upto }).unwrap();
                if done {
                    break;
                }
            }
            channel.send_json(&Msg::BlobsDone).unwrap();
            assert!(matches!(recv(&mut channel).unwrap(), Msg::BlobsDone));
            channel.send_json(&Msg::LeaseRequest).unwrap();
            drop(channel);
            assert!(server.join().unwrap().is_err());
        });

        // The PC committed the transfer, the phone never saw it: nobody issues.
        assert!(!lease::holds(pc.db.conn(), &pc_id).unwrap());
        assert!(!lease::holds(phone.db.conn(), &phone_id).unwrap());
        for device in [&mut pc, &mut phone] {
            let draft = testutil::draft(device, DocKind::Factura, &client_id);
            assert!(matches!(
                testutil::issue(device, &draft.id),
                Err(CoreError::LeaseNotHeld { .. })
            ));
        }
        // The next sync delivers it: exactly one holder, numbering continues.
        testutil::sync(&mut phone, &mut pc);
        assert!(lease::holds(phone.db.conn(), &phone_id).unwrap());
        assert!(!lease::holds(pc.db.conn(), &pc_id).unwrap());
        let next = testutil::draft(&mut phone, DocKind::Factura, &client_id);
        let next = testutil::issue(&mut phone, &next.id).unwrap();
        assert_eq!(next.display_number.as_deref(), Some("2026-002"));
    }
}
