//! QR pairing (docs/PLAN.md §6).
//!
//! 1. The PC shows a one-time token `T` with its address and static key as a
//!    QR code and as copyable text (`opendocx://pair?...`).
//! 2. The client runs `Noise_XXpsk3` with `psk = HKDF-SHA256(salt="opendocx",
//!    ikm=T, info="pair-v1")` and aborts unless the server's static key is the
//!    one in the code.
//! 3. Inside the channel both exchange who they are; the server applies the
//!    joining rule, asks the user and assigns the device tag. Both store the
//!    peer key and `S = HKDF-SHA256(salt=handshake_hash, ikm=T, info="sync-v1")`.
//!    `T` is wiped.

use crate::channel::{self, Channel, Incoming, Mode, PAIRING_PARAMS};
use crate::error::{Error, Result};
use crate::identity::{self, Identity, NewPeer, Peer, KEY_LEN};
use crate::rows::{self, Change};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hkdf::Hkdf;
use opendocx_core::audit;
use opendocx_core::db::{Db, WriteTx};
use opendocx_core::model::{DeviceEntry, DeviceRegistry};
use opendocx_core::settings::{self, KEY_DEVICES, KEY_INSTALLATION};
use percent_encoding::{percent_decode_str, utf8_percent_encode, NON_ALPHANUMERIC};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};
use zeroize::{Zeroize, Zeroizing};

/// A pairing code is valid for five minutes and for one successful handshake.
pub const TOKEN_TTL: Duration = Duration::from_secs(5 * 60);
/// How long the client waits for the user on the PC to accept.
pub const APPROVAL_TIMEOUT: Duration = Duration::from_secs(120);
const TOKEN_LEN: usize = 32;
const URI_PREFIX: &str = "opendocx://pair?";
const MAX_HOSTS: usize = 8;
const MAX_NAME: usize = 60;

fn hkdf32(salt: &[u8], ikm: &[u8], info: &[u8]) -> Result<Zeroizing<[u8; KEY_LEN]>> {
    let mut okm = Zeroizing::new([0u8; KEY_LEN]);
    Hkdf::<Sha256>::new(Some(salt), ikm)
        .expand(info, okm.as_mut())
        .map_err(|_| Error::Protocol("hkdf_length"))?;
    Ok(okm)
}

fn pairing_psk(token: &[u8; TOKEN_LEN]) -> Result<Zeroizing<[u8; KEY_LEN]>> {
    hkdf32(b"opendocx", token, b"pair-v1")
}

fn session_psk(handshake_hash: &[u8], token: &[u8; TOKEN_LEN]) -> Result<Zeroizing<[u8; KEY_LEN]>> {
    hkdf32(handshake_hash, token, b"sync-v1")
}

/// Name and platform a device announces when pairing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub name: String,
    /// `android`, `windows` or `linux`.
    pub platform: String,
}

fn clean_name(name: &str) -> String {
    let name: String = name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME)
        .collect();
    if name.is_empty() {
        "Dispositivo".to_owned()
    } else {
        name
    }
}

fn clean_platform(platform: &str) -> String {
    if !platform.is_empty()
        && platform.len() <= 16
        && platform.bytes().all(|b| b.is_ascii_lowercase())
    {
        platform.to_owned()
    } else {
        "otro".to_owned()
    }
}

/// The server side of a pairing: the token behind the QR code.
pub struct PairingCode {
    token: Zeroizing<[u8; TOKEN_LEN]>,
    created: Instant,
    used: bool,
    uri: Zeroizing<String>,
}

impl PairingCode {
    /// A new code ("Generar otro código" simply calls this again).
    pub fn new(
        identity: &Identity,
        hosts: &[IpAddr],
        port: u16,
        server_name: &str,
    ) -> Result<Self> {
        let hosts: Vec<IpAddr> = hosts
            .iter()
            .copied()
            .filter(|ip| channel::is_private_peer(*ip))
            .take(MAX_HOSTS)
            .collect();
        if hosts.is_empty() || port == 0 {
            return Err(Error::Refused("no_local_network"));
        }
        let mut token = Zeroizing::new([0u8; TOKEN_LEN]);
        getrandom::fill(token.as_mut()).map_err(|_| Error::Protocol("random"))?;
        let uri = Zeroizing::new(format!(
            "{URI_PREFIX}v=1&h={}&p={port}&t={}&k={}&n={}",
            hosts
                .iter()
                .map(IpAddr::to_string)
                .collect::<Vec<_>>()
                .join(","),
            URL_SAFE_NO_PAD.encode(token.as_ref()),
            URL_SAFE_NO_PAD.encode(identity.public_key()),
            utf8_percent_encode(&clean_name(server_name), NON_ALPHANUMERIC),
        ));
        Ok(PairingCode {
            token,
            created: Instant::now(),
            used: false,
            uri,
        })
    }

    /// The text behind the QR code, also offered for copy and paste.
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// The QR code as an SVG image.
    pub fn qr_svg(&self) -> Result<String> {
        qr_svg(&self.uri)
    }

    /// False once used or older than [`TOKEN_TTL`].
    pub fn is_usable(&self) -> bool {
        !self.used && self.created.elapsed() < TOKEN_TTL
    }
}

/// A QR code of `text` as a standalone SVG image (black on white).
pub fn qr_svg(text: &str) -> Result<String> {
    let code = qrcode::QrCode::new(text.as_bytes()).map_err(|_| Error::Protocol("qr_too_long"))?;
    Ok(code
        .render::<qrcode::render::svg::Color<'_>>()
        .min_dimensions(240, 240)
        .quiet_zone(true)
        .build())
}

/// The client side: a pairing code read from the QR or pasted.
pub struct PairingOffer {
    pub hosts: Vec<IpAddr>,
    pub port: u16,
    pub server_key: [u8; KEY_LEN],
    pub name: String,
    token: Zeroizing<[u8; TOKEN_LEN]>,
}

fn decode32(value: &str) -> Option<[u8; 32]> {
    let bytes = Zeroizing::new(URL_SAFE_NO_PAD.decode(value).ok()?);
    <[u8; 32]>::try_from(bytes.as_slice()).ok()
}

impl PairingOffer {
    /// Reads a pairing code. Any mistake gives `pairing_code_invalid`.
    pub fn parse(text: &str) -> Result<Self> {
        const INVALID: Error = Error::Refused("pairing_code_invalid");
        let query = text.trim().strip_prefix(URI_PREFIX).ok_or(INVALID)?;
        let (mut v, mut h, mut p, mut t, mut k, mut n) = (None, None, None, None, None, None);
        for pair in query.split('&') {
            let (name, value) = pair.split_once('=').ok_or(INVALID)?;
            let slot = match name {
                "v" => &mut v,
                "h" => &mut h,
                "p" => &mut p,
                "t" => &mut t,
                "k" => &mut k,
                "n" => &mut n,
                _ => continue,
            };
            if slot.replace(value).is_some() {
                return Err(INVALID);
            }
        }
        if v != Some("1") {
            return Err(INVALID);
        }
        let hosts = h
            .ok_or(INVALID)?
            .split(',')
            .map(|host| {
                host.parse::<IpAddr>()
                    .ok()
                    .filter(|ip| channel::is_private_peer(*ip))
            })
            .collect::<Option<Vec<_>>>()
            .filter(|hosts| !hosts.is_empty() && hosts.len() <= MAX_HOSTS)
            .ok_or(INVALID)?;
        let port = p
            .and_then(|p| p.parse::<u16>().ok())
            .filter(|p| *p != 0)
            .ok_or(INVALID)?;
        let token = Zeroizing::new(t.and_then(decode32).ok_or(INVALID)?);
        let server_key = k.and_then(decode32).ok_or(INVALID)?;
        let name = match n {
            Some(n) => clean_name(&percent_decode_str(n).decode_utf8().map_err(|_| INVALID)?),
            None => clean_name(""),
        };
        Ok(PairingOffer {
            hosts,
            port,
            server_key,
            name,
            token,
        })
    }
}

/// What the client tells the server once the channel is open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairRequest {
    pub device_id: String,
    pub name: String,
    pub platform: String,
    pub installation_id: Option<String>,
    /// The device's current series tag ("" if it has none or is a first device).
    #[serde(default)]
    pub tag: String,
    /// True if the device has never numbered a document, so it may adopt
    /// another installation (joining rule, docs/PLAN.md §6).
    pub joinable: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
enum PairReply {
    Accept {
        device_id: String,
        name: String,
        platform: String,
        server_tag: String,
        /// The installation rows: `installation_id`, `device_registry`, `lease`.
        installation: Vec<Change>,
    },
    Refuse {
        code: String,
    },
}

/// Codes a server may refuse pairing with.
const REFUSALS: [&str; 4] = [
    "pair_declined",
    "join_refused",
    "server_not_set_up",
    "same_device",
];

fn refusal(code: &str) -> &'static str {
    REFUSALS
        .iter()
        .find(|known| **known == code)
        .copied()
        .unwrap_or("pair_refused")
}

/// True if this device has never numbered any document (no issued invoice,
/// no finalised quote or delivery note, no series counter): its data can
/// join another installation without any number colliding.
pub fn joinable(conn: &Connection) -> Result<bool> {
    let numbered: i64 = conn.query_row(
        "SELECT (SELECT count(*) FROM documents WHERE number IS NOT NULL)
              + (SELECT count(*) FROM series_counters)",
        [],
        |row| row.get(0),
    )?;
    Ok(numbered == 0)
}

/// A tag the client may keep: what [`settings::register_device`] hands out.
fn valid_tag(tag: &str) -> bool {
    (1..=4).contains(&tag.len())
        && tag
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && !tag.starts_with(['A', 'P', 'R'])
        && tag.as_bytes()[0].is_ascii_uppercase()
}

/// Client: pairs with the PC that shows `offer`, trying each of its addresses.
pub fn pair(
    db: &mut Db,
    identity: &Identity,
    offer: &PairingOffer,
    me: &DeviceInfo,
) -> Result<Peer> {
    let stream = channel::connect(&offer.hosts, offer.port)?;
    pair_on(db, identity, offer, me, stream)
}

/// Client: pairs over an already connected stream.
pub fn pair_on(
    db: &mut Db,
    identity: &Identity,
    offer: &PairingOffer,
    me: &DeviceInfo,
    mut stream: TcpStream,
) -> Result<Peer> {
    channel::prepare(&stream, channel::HANDSHAKE_TIMEOUT)?;
    let prologue = channel::send_prelude(&mut stream, Mode::Pair, identity.device_id())?;
    let psk = pairing_psk(&offer.token)?;
    let state = snow::Builder::new(PAIRING_PARAMS.parse()?)
        .local_private_key(identity.private_key())?
        .psk(3, &psk)?
        .prologue(&prologue)?
        .build_initiator()?;
    // Abort before proving the token unless the server is the PC in the code.
    let state = channel::handshake(&mut stream, state, |state| {
        match state.get_remote_static() {
            Some(key) if key != offer.server_key => Err(Error::Handshake),
            _ => Ok(()),
        }
    })?;
    if state.get_remote_static() != Some(offer.server_key.as_slice()) {
        return Err(Error::Handshake);
    }
    let session_key = session_psk(state.get_handshake_hash(), &offer.token)?;
    let mut channel = Channel::new(stream, state)?;

    let installation_id = settings::installation_id(db.conn())?;
    channel.send_json(&PairRequest {
        device_id: identity.device_id().to_owned(),
        name: clean_name(&me.name),
        platform: clean_platform(&me.platform),
        installation_id: installation_id.clone(),
        tag: settings::device_tag(db.conn(), identity.device_id())?,
        joinable: joinable(db.conn())?,
    })?;
    channel.set_timeout(APPROVAL_TIMEOUT)?;
    let (device_id, name, platform, server_tag, installation) = match channel.recv_json()? {
        PairReply::Accept {
            device_id,
            name,
            platform,
            server_tag,
            installation,
        } => (device_id, name, platform, server_tag, installation),
        PairReply::Refuse { code } => return Err(Error::Refused(refusal(&code))),
    };
    if device_id.is_empty() || device_id.len() > 64 || device_id == identity.device_id() {
        return Err(Error::Protocol("bad_device_id"));
    }
    let peer = NewPeer {
        device_id,
        name: clean_name(&name),
        platform: clean_platform(&platform),
        tag: server_tag,
        static_pubkey: offer.server_key,
    };
    crate::write(db, |tx| {
        adopt_installation(tx, installation_id.as_deref(), &installation)?;
        identity::save_peer(tx, &peer, &session_key)?;
        audit::record(
            tx,
            "pair",
            Some(&peer.device_id),
            serde_json::json!({ "tag": peer.tag }),
        )?;
        Ok(())
    })?;
    identity::record_seen(
        db.conn(),
        &peer.device_id,
        channel.peer_addr().map(|a| a.to_string()).as_deref(),
    )?;
    identity::peer(db.conn(), &peer.device_id)?.ok_or(Error::Protocol("peer_not_saved"))
}

/// Client: takes the server's installation rows. A device that joins another
/// installation drops its own installation id, synced settings and lease (it
/// has numbered nothing, see [`joinable`]); its clients, catalogue and drafts
/// are kept and sync normally.
fn adopt_installation(tx: &WriteTx<'_>, current: Option<&str>, rows: &[Change]) -> Result<()> {
    let find = |table: &str, key: &str| -> Result<&Change> {
        let table = rows::table(table)?;
        rows.iter()
            .find(|c| c.table == table.name && rows::key(table, &c.row).ok() == Some(key))
            .ok_or(Error::Protocol("missing_installation_row"))
    };
    let installation = find("settings", KEY_INSTALLATION)?;
    let registry = find("settings", KEY_DEVICES)?;
    let lease = find("lease", "fiscal")?;
    let server_installation: String = rows::text(&installation.row, "value_json")
        .and_then(|json| serde_json::from_str(json).ok())
        .ok_or(Error::Protocol("bad_installation_row"))?;
    let settings_table = rows::table("settings")?;
    if current == Some(server_installation.as_str()) {
        // Paired again: keep everything, learn tags assigned since.
        let remote: DeviceRegistry = rows::text(&registry.row, "value_json")
            .and_then(|json| serde_json::from_str(json).ok())
            .ok_or(Error::Protocol("bad_registry_row"))?;
        let mut merged = settings::device_registry(tx)?;
        let before = merged.clone();
        merged.extend(remote);
        if merged != before {
            settings::set(tx, KEY_DEVICES, &merged)?;
        }
        return Ok(());
    }
    // Checked here too: never drop numbered data on the server's word alone.
    if current.is_some() && !joinable(tx)? {
        return Err(Error::Refused("join_refused"));
    }
    tx.execute("DELETE FROM settings", [])?;
    tx.execute("DELETE FROM lease", [])?;
    rows::upsert(tx, settings_table, &installation.row)?;
    rows::upsert(tx, settings_table, &registry.row)?;
    rows::upsert(tx, rows::table("lease")?, &lease.row)?;
    Ok(())
}

/// Server: handles a pairing connection whose prelude was already read.
/// `approve` shows "¿Vincular «…»?" and returns the user's answer.
pub(crate) fn accept(
    db: &mut Db,
    identity: &Identity,
    code: &mut PairingCode,
    me: &DeviceInfo,
    incoming: Incoming,
    approve: &mut dyn FnMut(&PairRequest) -> bool,
) -> Result<Peer> {
    let Incoming {
        mut stream,
        prelude,
        prologue,
    } = incoming;
    if !code.is_usable() {
        return Err(Error::Refused("pairing_code_expired"));
    }
    let psk = pairing_psk(&code.token)?;
    let state = snow::Builder::new(PAIRING_PARAMS.parse()?)
        .local_private_key(identity.private_key())?
        .psk(3, &psk)?
        .prologue(&prologue)?
        .build_responder()?;
    let state = channel::handshake(&mut stream, state, |_| Ok(()))?;
    let client_key: [u8; KEY_LEN] = state
        .get_remote_static()
        .and_then(|key| key.try_into().ok())
        .ok_or(Error::Handshake)?;
    let session_key = session_psk(state.get_handshake_hash(), &code.token)?;
    // The token proved itself: it is wiped and never accepted again.
    code.used = true;
    code.token.zeroize();
    code.uri.zeroize();
    let mut channel = Channel::new(stream, state)?;
    let request: PairRequest = channel.recv_json()?;
    if request.device_id != prelude.device_id {
        return Err(Error::Protocol("device_id_mismatch"));
    }
    let request = PairRequest {
        name: clean_name(&request.name),
        platform: clean_platform(&request.platform),
        ..request
    };

    let refuse = |channel: &mut Channel, code: &'static str| -> Result<Peer> {
        channel.send_json(&PairReply::Refuse {
            code: code.to_owned(),
        })?;
        Err(Error::Refused(code))
    };
    if request.device_id == identity.device_id() {
        return refuse(&mut channel, "same_device");
    }
    let Some(installation_id) = settings::installation_id(db.conn())? else {
        return refuse(&mut channel, "server_not_set_up");
    };
    // Joining rule: a device of another installation may join only if it
    // never numbered anything; it then adopts this installation and lease.
    if request.installation_id.as_deref() != Some(installation_id.as_str()) && !request.joinable {
        return refuse(&mut channel, "join_refused");
    }
    if !approve(&request) {
        return refuse(&mut channel, "pair_declined");
    }

    let mut new_peer = NewPeer {
        device_id: request.device_id.clone(),
        name: request.name.clone(),
        platform: request.platform.clone(),
        tag: String::new(),
        static_pubkey: client_key,
    };
    let same_installation = request.installation_id.as_deref() == Some(installation_id.as_str());
    let installation = crate::write(db, |tx| {
        // The device keeps its tag (its quotes and delivery notes are numbered
        // with it) unless another device here uses it; used tags stay reserved.
        // A tag kept for it by a restore (`reserved:*`, a device of this
        // installation paired after the copy was made) is its own again.
        let mut registry = settings::device_registry(tx)?;
        let holders: Vec<String> = registry
            .iter()
            .filter(|(_, entry)| entry.tag == request.tag)
            .map(|(id, _)| id.clone())
            .collect();
        let reserved_for_it = !holders.is_empty()
            && same_installation
            && holders.iter().all(|id| settings::is_reserved(id));
        let keep = !registry.contains_key(&request.device_id)
            && valid_tag(&request.tag)
            && (holders.is_empty() || reserved_for_it);
        new_peer.tag = if keep {
            for placeholder in &holders {
                registry.remove(placeholder);
            }
            registry.insert(
                request.device_id.clone(),
                DeviceEntry {
                    name: request.name.clone(),
                    tag: request.tag.clone(),
                    ..DeviceEntry::default()
                },
            );
            settings::set(tx, KEY_DEVICES, &registry)?;
            request.tag.clone()
        } else {
            settings::register_device(tx, &request.device_id, &request.name)?
        };
        identity::save_peer(tx, &new_peer, &session_key)?;
        audit::record(
            tx,
            "pair",
            Some(&new_peer.device_id),
            serde_json::json!({ "tag": new_peer.tag }),
        )?;
        let settings_table = rows::table("settings")?;
        [
            rows::read(tx, settings_table, KEY_INSTALLATION)?,
            rows::read(tx, settings_table, KEY_DEVICES)?,
            rows::read(tx, rows::table("lease")?, "fiscal")?,
        ]
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or(Error::Refused("server_not_set_up"))
    })?;
    let server_tag = settings::device_tag(db.conn(), identity.device_id())?;
    channel.send_json(&PairReply::Accept {
        device_id: identity.device_id().to_owned(),
        name: clean_name(&me.name),
        platform: clean_platform(&me.platform),
        server_tag,
        installation,
    })?;
    let addr = channel.peer_addr().map(|a: SocketAddr| a.ip().to_string());
    identity::record_seen(db.conn(), &new_peer.device_id, addr.as_deref())?;
    identity::peer(db.conn(), &new_peer.device_id)?.ok_or(Error::Protocol("peer_not_saved"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::{self, Served, ServerState};
    use std::net::{Ipv4Addr, TcpListener};

    fn device(name: &str, platform: &str) -> DeviceInfo {
        DeviceInfo {
            name: name.into(),
            platform: platform.into(),
        }
    }

    #[test]
    fn pairing_code_round_trips_and_rejects_bad_input() {
        let db = Db::open_in_memory().unwrap();
        let identity = Identity::load_or_create(&db).unwrap();
        let hosts = ["192.168.1.10".parse().unwrap(), "8.8.8.8".parse().unwrap()];
        let code = PairingCode::new(&identity, &hosts, 47615, "PC de casa").unwrap();
        assert!(
            !code.uri().contains("8.8.8.8"),
            "public addresses are dropped"
        );
        let offer = PairingOffer::parse(code.uri()).unwrap();
        assert_eq!(offer.hosts, vec![hosts[0]]);
        assert_eq!((offer.port, offer.name.as_str()), (47615, "PC de casa"));
        assert_eq!(&offer.server_key, identity.public_key());
        assert_eq!(*offer.token, *code.token);
        let svg = code.qr_svg().unwrap();
        assert!(svg.contains("<svg") && svg.contains("</svg>"));

        let bad = [
            "https://example.org/?v=1",
            &code.uri().replace("v=1", "v=2"),
            &code.uri().replace("192.168.1.10", "8.8.4.4"),
            &code.uri().replace("p=47615", "p=0"),
            &format!("{}&t=AAAA", code.uri()),
        ];
        for text in bad {
            assert_eq!(
                PairingOffer::parse(text).err().map(|e| e.code()),
                Some("pairing_code_invalid")
            );
        }
    }

    #[test]
    fn xxpsk3_pairing_over_loopback() {
        let mut pc = Db::open_in_memory().unwrap();
        pc.write(|tx| settings::initialize_installation(tx, "PC de casa"))
            .unwrap();
        let pc_id = Identity::load_or_create(&pc).unwrap();
        let mut phone = Db::open_in_memory().unwrap();
        let phone_id = Identity::load_or_create(&phone).unwrap();

        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let code =
            PairingCode::new(&pc_id, &[Ipv4Addr::LOCALHOST.into()], port, "PC de casa").unwrap();
        let offer = PairingOffer::parse(code.uri()).unwrap();
        // A code with another server key must be refused before the token is used.
        let mut forged = PairingOffer::parse(code.uri()).unwrap();
        forged.server_key = *phone_id.public_key();

        let server = std::thread::spawn(move || {
            let mut state = ServerState::new(
                device("PC de casa", "linux"),
                crate::protocol::SyncOptions::new(None),
            );
            state.pairing = Some(code);
            let mut answers = Vec::new();
            for _ in 0..2 {
                let (stream, _) = listener.accept().unwrap();
                let served = server::serve(&mut pc, &pc_id, &mut state, stream, &mut |request| {
                    answers.push(request.name.clone());
                    true
                });
                answers.push(format!(
                    "{:?}",
                    served.as_ref().map(|_| ()).map_err(Error::code)
                ));
                if let Ok(Served::Paired(peer)) = served {
                    assert_eq!(peer.tag, "B");
                }
            }
            assert!(!state.pairing.as_ref().unwrap().is_usable(), "single use");
            (pc, answers)
        });

        let err = pair(&mut phone, &phone_id, &forged, &device("Móvil", "android")).unwrap_err();
        assert_eq!(err.code(), "handshake_failed");
        let peer = pair(&mut phone, &phone_id, &offer, &device("Móvil", "android")).unwrap();
        let (pc, answers) = server.join().unwrap();
        assert_eq!(
            answers,
            vec!["Err(\"handshake_failed\")", "Móvil", "Ok(())"]
        );

        assert_eq!(peer.name, "PC de casa");
        // Same session key and each other's static key on both sides.
        let on_phone = identity::peer_keys(phone.conn(), pc.device_id())
            .unwrap()
            .unwrap();
        let on_pc = identity::peer_keys(pc.conn(), phone.device_id())
            .unwrap()
            .unwrap();
        assert_eq!(*on_phone.psk, *on_pc.psk);
        assert_eq!(
            &on_phone.static_pubkey,
            Identity::load_or_create(&pc).unwrap().public_key()
        );
        assert_eq!(&on_pc.static_pubkey, phone_id.public_key());
        // The phone joined the PC's installation, without the talonario.
        assert_eq!(
            settings::installation_id(phone.conn()).unwrap(),
            settings::installation_id(pc.conn()).unwrap()
        );
        let lease = opendocx_core::numbering::lease(phone.conn())
            .unwrap()
            .unwrap();
        assert_eq!(lease.holder_device, pc.device_id());
        assert_eq!(
            settings::device_tag(phone.conn(), phone.device_id()).unwrap(),
            "B"
        );
    }

    #[test]
    fn joining_rule_adopts_or_refuses_another_installation() {
        use crate::testutil::{self, Device};
        use opendocx_core::clients;
        use opendocx_core::model::{ClientInput, DocKind};

        let (mut pc, _) = testutil::pc();
        // A phone that finished its own wizard but numbered nothing joins,
        // adopts the PC's installation and talonario, and keeps its clients.
        let mut phone = Device::new();
        let phone_client = phone
            .db
            .write(|tx| {
                settings::initialize_installation(tx, "Móvil")?;
                clients::save_client(
                    tx,
                    None,
                    &ClientInput {
                        name: "Cliente del Móvil".into(),
                        ..ClientInput::default()
                    },
                )
            })
            .unwrap();
        testutil::pair(&mut pc, &mut phone);
        assert_eq!(
            settings::installation_id(phone.db.conn()).unwrap(),
            settings::installation_id(pc.db.conn()).unwrap()
        );
        assert!(!crate::lease::holds(phone.db.conn(), &phone.id()).unwrap());
        testutil::sync(&mut phone, &mut pc);
        assert_eq!(
            clients::get_client(pc.db.conn(), &phone_client.id)
                .unwrap()
                .data
                .name,
            "Cliente del Móvil"
        );

        // A device that already issued invoices elsewhere is refused; nothing changes.
        let (mut other, other_client) = testutil::pc();
        let draft = testutil::draft(&mut other, DocKind::Factura, &other_client);
        testutil::issue(&mut other, &draft.id).unwrap();
        let installation = settings::installation_id(other.db.conn()).unwrap();
        let (mine, theirs) = testutil::try_pair(&mut pc, &mut other);
        assert_eq!(mine.unwrap_err().code(), "join_refused");
        assert_eq!(theirs.unwrap_err().code(), "join_refused");
        assert_eq!(
            settings::installation_id(other.db.conn()).unwrap(),
            installation
        );
        assert!(identity::peer(pc.db.conn(), &other.id()).unwrap().is_none());
        assert!(identity::peers(other.db.conn()).unwrap().is_empty());
    }
}
