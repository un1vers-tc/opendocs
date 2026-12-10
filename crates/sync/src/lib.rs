//! opendocx sync: QR pairing, Noise-encrypted LAN channel, merge rules and the
//! password-encrypted backup file. Implemented in phase 3 (docs/PLAN.md §6).

/// Default TCP port of the desktop sync server (configurable).
pub const DEFAULT_SYNC_PORT: u16 = 47615;

/// File extension of the encrypted backup ("Exportar copia").
pub const BACKUP_EXTENSION: &str = "opendocx-backup";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_is_unprivileged() {
        assert!(DEFAULT_SYNC_PORT > 1024);
    }
}
