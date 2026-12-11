//! opendocx sync: QR pairing, Noise-encrypted LAN channel, merge rules and the
//! password-encrypted backup file (docs/PLAN.md §6).
//!
//! Only standard, published cryptography is used: the Noise protocol through
//! the `snow` crate and HKDF-SHA256 from RustCrypto. Nothing here talks to
//! the Internet; peers must be on the local network.

pub mod channel;
pub mod error;
pub mod identity;

pub use error::{Error, Result};

/// Default TCP port of the desktop sync server (configurable).
pub const DEFAULT_SYNC_PORT: u16 = 47615;

/// File extension of the encrypted backup ("Exportar copia").
pub const BACKUP_EXTENSION: &str = "opendocx-backup";

// The sync port must not need administrator rights.
const _: () = assert!(DEFAULT_SYNC_PORT > 1024);
