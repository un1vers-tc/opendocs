//! opendocx sync: QR pairing, Noise-encrypted LAN channel, merge rules and the
//! password-encrypted backup file (docs/PLAN.md §6).
//!
//! Only standard, published cryptography is used: the Noise protocol through
//! the `snow` crate and HKDF-SHA256 from RustCrypto. Nothing here talks to
//! the Internet; peers must be on the local network.

pub mod backup;
pub mod channel;
pub mod error;
pub mod identity;
pub mod lease;
pub mod merge;
pub mod pairing;
pub mod protocol;
pub mod rows;
pub mod server;
pub mod session;
#[cfg(test)]
pub(crate) mod testutil;

pub use error::{Error, Result};

use opendocx_core::db::{Db, WriteTx};

/// Default TCP port of the desktop sync server (configurable).
pub const DEFAULT_SYNC_PORT: u16 = 47615;

/// File extension of the encrypted backup ("Exportar copia").
pub const BACKUP_EXTENSION: &str = "opendocx-backup";

// The sync port must not need administrator rights.
const _: () = assert!(DEFAULT_SYNC_PORT > 1024);

/// [`Db::write`] for code that fails with this crate's errors: one
/// transaction, committed only if `f` succeeds.
pub(crate) fn write<T>(db: &mut Db, f: impl FnOnce(&WriteTx<'_>) -> Result<T>) -> Result<T> {
    let mut failure = None;
    let outcome = db.write(|tx| match f(tx) {
        Ok(value) => Ok(Some(value)),
        Err(error) => {
            failure = Some(error);
            Err(opendocx_core::error::Error::Rule("rolled_back"))
        }
    });
    match (outcome, failure) {
        (_, Some(error)) => Err(error),
        (Ok(Some(value)), None) => Ok(value),
        (Err(error), None) => Err(error.into()),
        (Ok(None), None) => Err(Error::Protocol("unreachable")),
    }
}
