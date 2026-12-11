//! This device's long-term Noise key and the trust store of paired devices
//! (docs/PLAN.md §6). Both live in local tables (`secrets`, `devices`) that
//! are never synced, exported or backed up.

use crate::error::{Error, Result};
use opendocx_core::db::{now_ms, Db};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use zeroize::{Zeroize, Zeroizing};

/// Name of the secret holding this device's static X25519 key pair
/// (32 bytes private key followed by 32 bytes public key).
const DEVICE_KEY: &str = "device_key";
/// How many recent addresses of a peer are remembered for reconnecting.
const ADDRS_KEPT: usize = 4;

pub const KEY_LEN: usize = 32;

/// This device: its id and its static key pair.
pub struct Identity {
    device_id: String,
    public: [u8; KEY_LEN],
    private: Zeroizing<[u8; KEY_LEN]>,
}

impl Identity {
    /// Loads the device key, creating it with snow's key generator on first use.
    pub fn load_or_create(db: &Db) -> Result<Identity> {
        let conn = db.conn();
        let stored: Option<Zeroizing<Vec<u8>>> = conn
            .query_row(
                "SELECT value FROM secrets WHERE name = ?1",
                [DEVICE_KEY],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()?
            .map(Zeroizing::new);
        let pair = match stored {
            Some(pair) if pair.len() == 2 * KEY_LEN => pair,
            Some(_) => return Err(Error::Protocol("device_key_damaged")),
            None => {
                let params: snow::params::NoiseParams = crate::channel::SESSION_PARAMS.parse()?;
                let mut keypair = snow::Builder::new(params).generate_keypair()?;
                let mut pair = Zeroizing::new(Vec::with_capacity(2 * KEY_LEN));
                pair.extend_from_slice(&keypair.private);
                pair.extend_from_slice(&keypair.public);
                keypair.private.zeroize();
                conn.execute(
                    "INSERT INTO secrets (name, value) VALUES (?1, ?2)",
                    (DEVICE_KEY, pair.as_slice()),
                )?;
                pair
            }
        };
        let mut private = Zeroizing::new([0u8; KEY_LEN]);
        private.copy_from_slice(&pair[..KEY_LEN]);
        let mut public = [0u8; KEY_LEN];
        public.copy_from_slice(&pair[KEY_LEN..]);
        Ok(Identity {
            device_id: db.device_id().to_owned(),
            public,
            private,
        })
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    pub fn public_key(&self) -> &[u8; KEY_LEN] {
        &self.public
    }

    pub(crate) fn private_key(&self) -> &[u8; KEY_LEN] {
        &self.private
    }
}

/// A paired device as listed in "Dispositivos vinculados".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Peer {
    pub device_id: String,
    pub name: String,
    /// `android`, `windows` or `linux`.
    pub platform: String,
    /// Series tag of the device (quotes `P<tag>`, delivery notes `A<tag>`).
    pub tag: String,
    pub paired_at: i64,
    /// Last addresses it was reached at, newest first.
    pub last_addrs: Vec<String>,
    pub last_seen_at: Option<i64>,
    /// Set by "Desvincular": the device can no longer connect.
    pub revoked_at: Option<i64>,
}

/// What pairing learns about a device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPeer {
    pub device_id: String,
    pub name: String,
    pub platform: String,
    pub tag: String,
    pub static_pubkey: [u8; KEY_LEN],
}

fn psk_name(device_id: &str) -> String {
    format!("psk:{device_id}")
}

const PEER_COLUMNS: &str =
    "device_id, name, platform, tag, paired_at, last_addrs, last_seen_at, revoked_at";

fn peer_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Peer> {
    let addrs: String = row.get(5)?;
    Ok(Peer {
        device_id: row.get(0)?,
        name: row.get(1)?,
        platform: row.get(2)?,
        tag: row.get(3)?,
        paired_at: row.get(4)?,
        last_addrs: serde_json::from_str(&addrs).unwrap_or_default(),
        last_seen_at: row.get(6)?,
        revoked_at: row.get(7)?,
    })
}

/// Every device ever paired, newest first (unlinked ones included).
pub fn peers(conn: &Connection) -> Result<Vec<Peer>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {PEER_COLUMNS} FROM devices ORDER BY paired_at DESC, device_id"
    ))?;
    let rows = statement.query_map([], peer_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn peer(conn: &Connection, device_id: &str) -> Result<Option<Peer>> {
    Ok(conn
        .query_row(
            &format!("SELECT {PEER_COLUMNS} FROM devices WHERE device_id = ?1"),
            [device_id],
            peer_from_row,
        )
        .optional()?)
}

/// Keys needed to open a session with a device that is paired and not unlinked.
pub(crate) struct PeerKeys {
    pub static_pubkey: [u8; KEY_LEN],
    pub psk: Zeroizing<[u8; KEY_LEN]>,
}

pub(crate) fn peer_keys(conn: &Connection, device_id: &str) -> Result<Option<PeerKeys>> {
    let key: Option<Vec<u8>> = conn
        .query_row(
            "SELECT static_pubkey FROM devices WHERE device_id = ?1 AND revoked_at IS NULL",
            [device_id],
            |row| row.get(0),
        )
        .optional()?;
    let psk: Option<Zeroizing<Vec<u8>>> = conn
        .query_row(
            "SELECT value FROM secrets WHERE name = ?1",
            [psk_name(device_id)],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .optional()?
        .map(Zeroizing::new);
    match (key, psk) {
        (Some(key), Some(psk)) if key.len() == KEY_LEN && psk.len() == KEY_LEN => {
            let mut keys = PeerKeys {
                static_pubkey: [0; KEY_LEN],
                psk: Zeroizing::new([0; KEY_LEN]),
            };
            keys.static_pubkey.copy_from_slice(&key);
            keys.psk.copy_from_slice(&psk);
            Ok(Some(keys))
        }
        _ => Ok(None),
    }
}

/// Stores (or replaces, when a device is paired again) a peer and the
/// long-term session key shared with it. Re-pairing clears `revoked_at`.
/// Call it inside the pairing transaction.
pub(crate) fn save_peer(conn: &Connection, peer: &NewPeer, psk: &[u8; KEY_LEN]) -> Result<()> {
    conn.execute(
        "INSERT INTO devices (device_id, name, platform, tag, static_pubkey, paired_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (device_id) DO UPDATE SET name = excluded.name, platform = excluded.platform,
           tag = excluded.tag, static_pubkey = excluded.static_pubkey,
           paired_at = excluded.paired_at, revoked_at = NULL",
        rusqlite::params![
            peer.device_id,
            peer.name,
            peer.platform,
            peer.tag,
            peer.static_pubkey.as_slice(),
            now_ms() as i64
        ],
    )?;
    conn.execute(
        "INSERT INTO secrets (name, value) VALUES (?1, ?2)
         ON CONFLICT (name) DO UPDATE SET value = excluded.value",
        (psk_name(&peer.device_id), psk.as_slice()),
    )?;
    Ok(())
}

/// "Desvincular": the device can no longer open a session. Its public key and
/// the shared session key are wiped; pairing again needs a new QR code.
/// Returns false if the device was not paired.
pub fn revoke(conn: &Connection, device_id: &str) -> Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let changed = revoke_in(&tx, device_id)?;
    tx.commit()?;
    Ok(changed)
}

/// [`revoke`] inside the caller's transaction.
pub(crate) fn revoke_in(conn: &Connection, device_id: &str) -> Result<bool> {
    let changed = conn.execute(
        "UPDATE devices SET revoked_at = COALESCE(revoked_at, ?2), static_pubkey = X''
         WHERE device_id = ?1",
        rusqlite::params![device_id, now_ms() as i64],
    )?;
    conn.execute("DELETE FROM secrets WHERE name = ?1", [psk_name(device_id)])?;
    Ok(changed > 0)
}

/// Remembers that a session with the device succeeded, and at which address.
pub(crate) fn record_seen(conn: &Connection, device_id: &str, addr: Option<&str>) -> Result<()> {
    let Some(peer) = peer(conn, device_id)? else {
        return Ok(());
    };
    let mut addrs = peer.last_addrs;
    if let Some(addr) = addr {
        addrs.retain(|known| known != addr);
        addrs.insert(0, addr.to_owned());
        addrs.truncate(ADDRS_KEPT);
    }
    conn.execute(
        "UPDATE devices SET last_seen_at = ?2, last_addrs = ?3 WHERE device_id = ?1",
        rusqlite::params![device_id, now_ms() as i64, serde_json::to_string(&addrs)?],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_key_is_created_once_and_revocation_wipes_peer_keys() {
        let db = Db::open_in_memory().unwrap();
        let first = Identity::load_or_create(&db).unwrap();
        let again = Identity::load_or_create(&db).unwrap();
        assert_eq!(first.public_key(), again.public_key());
        assert_eq!(first.private_key(), again.private_key());
        assert_ne!(first.public_key(), &[0; KEY_LEN]);
        assert_eq!(first.device_id(), db.device_id());

        let phone = NewPeer {
            device_id: "phone-1".into(),
            name: "Móvil de prueba".into(),
            platform: "android".into(),
            tag: "M".into(),
            static_pubkey: [7; KEY_LEN],
        };
        save_peer(db.conn(), &phone, &[9; KEY_LEN]).unwrap();
        let keys = peer_keys(db.conn(), "phone-1").unwrap().unwrap();
        assert_eq!(
            (keys.static_pubkey, *keys.psk),
            ([7; KEY_LEN], [9; KEY_LEN])
        );
        record_seen(db.conn(), "phone-1", Some("192.168.1.20:47615")).unwrap();
        let listed = peers(db.conn()).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].last_addrs, vec!["192.168.1.20:47615"]);

        assert!(revoke(db.conn(), "phone-1").unwrap());
        assert!(peer_keys(db.conn(), "phone-1").unwrap().is_none());
        let secrets: i64 = db
            .conn()
            .query_row(
                "SELECT count(*) FROM secrets WHERE name LIKE 'psk:%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(secrets, 0, "the session key must be erased");
        assert!(peer(db.conn(), "phone-1")
            .unwrap()
            .unwrap()
            .revoked_at
            .is_some());

        // Pairing again (new QR) trusts the device again.
        save_peer(db.conn(), &phone, &[3; KEY_LEN]).unwrap();
        assert!(peer(db.conn(), "phone-1")
            .unwrap()
            .unwrap()
            .revoked_at
            .is_none());
        assert!(peer_keys(db.conn(), "phone-1").unwrap().is_some());
    }
}
