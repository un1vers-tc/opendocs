//! SQLite storage. The database is opened only from Rust; every local write
//! goes through [`Db::write`], which runs one transaction and hands out the
//! sync stamp (`hlc`, `local_seq`) for the rows it touches.

use crate::error::{Error, Result};
use crate::hlc;
use rusqlite::{Connection, OptionalExtension, Transaction};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// One SQL script per schema version; index 0 creates version 1.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/001_init.sql"),
    include_str!("migrations/002_footer.sql"),
    include_str!("migrations/003_template_tags.sql"),
];

/// How many pre-migration snapshots are kept next to the database.
const SNAPSHOTS_KEPT: usize = 3;

/// Current schema version (also sent in the sync HELLO message).
pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

pub struct Db {
    conn: Connection,
    device_id: String,
    /// Database file; `None` in memory.
    path: Option<PathBuf>,
}

/// Sync stamp for a row written inside a [`Db::write`] transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub hlc: String,
    pub seq: i64,
}

/// A write transaction. Dereferences to [`rusqlite::Transaction`].
pub struct WriteTx<'a> {
    tx: Transaction<'a>,
    device_id: &'a str,
}

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// New row id (UUIDv7: time-ordered, unique across devices).
pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

impl Db {
    /// Opens (and creates or migrates) the database file.
    pub fn open(path: &Path) -> Result<Self> {
        let existed = path.exists();
        let conn = Connection::open(path)?;
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        let mut db = Self::init(conn, existed.then_some(path))?;
        db.path = Some(path.to_path_buf());
        Ok(db)
    }

    /// In-memory database for tests.
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?, None)
    }

    fn init(mut conn: Connection, existing_file: Option<&Path>) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        // Erased personal data is overwritten, not left in free pages (GDPR).
        conn.pragma_update(None, "secure_delete", "ON")?;
        // Without this, INSERT OR REPLACE deletes conflicting rows without
        // firing the DELETE triggers that keep issued documents immutable.
        conn.pragma_update(None, "recursive_triggers", "ON")?;
        conn.busy_timeout(Duration::from_secs(5))?;

        let version: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let version = version as usize;
        if version > MIGRATIONS.len() {
            return Err(Error::SchemaTooNew);
        }
        if version < MIGRATIONS.len() {
            if let (Some(path), true) = (existing_file, version > 0) {
                snapshot(&conn, path, version)?;
            }
            for (index, sql) in MIGRATIONS.iter().enumerate().skip(version) {
                let tx = conn.transaction()?;
                tx.execute_batch(sql)?;
                tx.pragma_update(None, "user_version", (index + 1) as u32)?;
                tx.commit()?;
            }
        }

        let device_id = match conn
            .query_row(
                "SELECT value FROM local_meta WHERE key = 'device_id'",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?
        {
            Some(id) => id,
            None => {
                let id = uuid::Uuid::new_v4().to_string();
                conn.execute(
                    "INSERT INTO local_meta (key, value) VALUES ('device_id', ?1), ('seq', 0), ('hlc', ?2)",
                    (&id, hlc::ZERO),
                )?;
                id
            }
        };
        Ok(Db {
            conn,
            device_id,
            path: None,
        })
    }

    /// Moves the write-ahead log into the database file and empties it, so
    /// overwritten data does not linger in the log.
    pub fn checkpoint(&self) -> Result<()> {
        self.conn
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
        Ok(())
    }

    /// The copies taken before each migration (see [`SNAPSHOTS_KEPT`]).
    pub fn snapshots(&self) -> Result<Vec<PathBuf>> {
        let Some(path) = &self.path else {
            return Ok(Vec::new());
        };
        snapshot_files(path)
    }

    /// Database file; `None` in memory.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Identifier of this installation of the app on this device.
    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    /// Connection for reads.
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Runs `f` inside one transaction. It commits when `f` returns `Ok` and
    /// rolls back otherwise, so a multi-step operation is all or nothing.
    pub fn write<T>(&mut self, f: impl FnOnce(&WriteTx<'_>) -> Result<T>) -> Result<T> {
        let tx = self.conn.transaction()?;
        let write = WriteTx {
            tx,
            device_id: &self.device_id,
        };
        let value = f(&write)?;
        write.tx.commit()?;
        Ok(value)
    }
}

impl<'a> WriteTx<'a> {
    pub fn device_id(&self) -> &str {
        self.device_id
    }

    /// Stamp for a row changed by a local write: a new clock value and the
    /// next local sequence number.
    pub fn stamp(&self) -> Result<Stamp> {
        let seq = self.next_seq()?;
        let last: String = self.tx.query_row(
            "SELECT value FROM local_meta WHERE key = 'hlc'",
            [],
            |row| row.get(0),
        )?;
        let hlc = hlc::next(&last, now_ms(), &self.device_id[..8]);
        self.tx
            .execute("UPDATE local_meta SET value = ?1 WHERE key = 'hlc'", [&hlc])?;
        Ok(Stamp { hlc, seq })
    }

    /// Sequence number for a row applied from a peer (it keeps the remote clock).
    pub fn next_seq(&self) -> Result<i64> {
        Ok(self.tx.query_row(
            "UPDATE local_meta SET value = value + 1 WHERE key = 'seq' RETURNING value",
            [],
            |row| row.get(0),
        )?)
    }

    /// Moves the local clock past a clock value received from a peer.
    pub fn observe_hlc(&self, remote: &str) -> Result<()> {
        self.tx.execute(
            "UPDATE local_meta SET value = ?1 WHERE key = 'hlc' AND value < ?1",
            [remote],
        )?;
        Ok(())
    }
}

impl<'a> std::ops::Deref for WriteTx<'a> {
    type Target = Transaction<'a>;

    fn deref(&self) -> &Self::Target {
        &self.tx
    }
}

/// Copies the database next to itself before a migration and keeps the last
/// [`SNAPSHOTS_KEPT`] copies, so a failed migration never loses invoices.
fn snapshot(conn: &Connection, path: &Path, from_version: usize) -> Result<()> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = format!("{file_name}.snapshot-");
    let target = path.with_file_name(format!("{prefix}{:013}-v{from_version}", now_ms()));
    conn.execute("VACUUM INTO ?1", [target.to_string_lossy().as_ref()])?;

    let snapshots = snapshot_files(path)?;
    let excess = snapshots.len().saturating_sub(SNAPSHOTS_KEPT);
    for old in snapshots.into_iter().take(excess) {
        std::fs::remove_file(old)?;
    }
    Ok(())
}

/// Snapshot files of the database at `path`, oldest first.
fn snapshot_files(path: &Path) -> Result<Vec<PathBuf>> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = format!("{file_name}.snapshot-");
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut snapshots: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(&prefix))
        })
        .collect();
    snapshots.sort();
    Ok(snapshots)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_the_schema_and_a_stable_device_id() {
        let dir = std::env::temp_dir().join(format!("opendocx-test-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("opendocx.sqlite3");

        let first = Db::open(&path).unwrap();
        let device = first.device_id().to_owned();
        let version: u32 = first
            .conn()
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        drop(first);

        let second = Db::open(&path).unwrap();
        assert_eq!(second.device_id(), device);
        drop(second);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn stamps_increase_and_failed_writes_roll_back() {
        let mut db = Db::open_in_memory().unwrap();
        let (a, b) = db.write(|tx| Ok((tx.stamp()?, tx.stamp()?))).unwrap();
        assert_eq!((a.seq, b.seq), (1, 2));
        assert!(a.hlc < b.hlc);
        assert!(a.hlc.ends_with(&db.device_id()[..8]));

        let failed: Result<()> = db.write(|tx| {
            tx.stamp()?;
            Err(Error::Rule("test"))
        });
        assert!(failed.is_err());
        let c = db.write(|tx| tx.stamp()).unwrap();
        assert_eq!(
            c.seq, 3,
            "the failed transaction must not consume a sequence number"
        );
    }

    #[test]
    fn refuses_a_database_from_a_newer_version() {
        let dir = std::env::temp_dir().join(format!("opendocx-test-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("opendocx.sqlite3");
        drop(Db::open(&path).unwrap());
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .unwrap();
        drop(conn);
        assert!(matches!(Db::open(&path), Err(Error::SchemaTooNew)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
