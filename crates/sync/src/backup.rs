//! Encrypted backup file `.opendocx-backup` ("Exportar copia" / "Importar
//! copia", docs/PLAN.md §6).
//!
//! The file is one **age** passphrase file (scrypt + ChaCha20-Poly1305, work
//! factor 2^16) holding a ZIP with `manifest.json`, a consistent copy of the
//! database (`VACUUM INTO`) and `blobs/<sha256>`. The copy leaves out what
//! never leaves this device: device keys, pairings, PIN and preferences.
//!
//! Import refuses work factors above 2^18 and plaintext above 64 MiB, checks
//! the database and its schema, and then either restores it (replace, with a
//! pre-restore snapshot and a new device identity) or merges it with the sync
//! rules (only within the same installation). Neither grants the talonario.
//! The password is never logged or stored.

use age::secrecy::SecretString;
use opendocx_core::db::{new_id, now_ms, Db, WriteTx, SCHEMA_VERSION};
use opendocx_core::error::{Error as CoreError, Result as CoreResult};
use opendocx_core::{audit, blobs, privacy, settings};
use rusqlite::types::Value;
use rusqlite::{Connection, ErrorCode, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fmt;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

/// Format of the ZIP inside the encrypted file.
pub const FORMAT: u32 = 1;
/// scrypt work factor written (2^16 ≈ 64 MiB, safe on a phone).
pub const WORK_FACTOR: u8 = 16;
/// Highest scrypt work factor accepted on import (2^18 ≈ 256 MiB).
pub const MAX_WORK_FACTOR: u8 = 18;
/// Largest plaintext written or accepted.
pub const MAX_PLAINTEXT: u64 = 64 * 1024 * 1024;
/// Shortest password accepted when making a copy.
pub const MIN_PASSWORD_CHARS: usize = 10;
/// Device setting with the time (ms) of the last copy made here (30-day reminder).
pub const LAST_BACKUP_KEY: &str = "last_backup_at";

/// Total bytes the ZIP may unpack to (a ZIP of 64 MiB must not become gigabytes).
const MAX_UNPACKED: u64 = 4 * MAX_PLAINTEXT;
const MAX_ENTRIES: usize = 10_000;
/// Largest copy file accepted: age adds a short header and 16 bytes per
/// 64 KiB chunk.
pub const MAX_FILE: u64 = MAX_PLAINTEXT + 64 * 1024;

const MANIFEST: &str = "manifest.json";
const DATABASE: &str = "opendocx.sqlite3";
const BLOBS: &str = "blobs/";
/// Name of the backup database while it is attached for a merge.
const INCOMING: &str = "incoming";

/// Tables that never leave this device.
const LOCAL_TABLES: [&str; 7] = [
    "local_meta",
    "device_settings",
    "devices",
    "secrets",
    "sync_state",
    "sync_quarantine",
    "recent_docs",
];
/// Synced tables and whether they carry an `hlc` column.
const SYNCED_TABLES: [(&str, bool); 9] = [
    ("settings", true),
    ("clients", true),
    ("catalogue_items", true),
    ("documents", true),
    ("series_counters", true),
    ("lease", true),
    ("templates", true),
    ("blobs", false),
    ("audit_log", false),
];
/// Issued facturas and rectificativas (never edited or deleted).
const FISCAL_ISSUED: &str = "status = 'emitida' AND kind IN ('factura', 'rectificativa')";

/// [`FISCAL_ISSUED`] for the table alias `alias`.
fn fiscal(alias: &str) -> String {
    format!("({alias}.status = 'emitida' AND {alias}.kind IN ('factura', 'rectificativa'))")
}

#[derive(Debug)]
pub enum BackupError {
    /// The new password has fewer than [`MIN_PASSWORD_CHARS`] characters.
    PasswordTooShort,
    /// "Contraseña incorrecta o archivo dañado": wrong password, truncated or
    /// altered file, or not a copy made by opendocx.
    WrongPasswordOrDamaged,
    /// The file asks for more scrypt work than [`MAX_WORK_FACTOR`] (refused
    /// before any work is done).
    WorkFactorTooHigh,
    /// The copy is larger than [`MAX_PLAINTEXT`].
    TooLarge,
    /// The copy was made by a newer version of opendocx.
    NewerVersion,
    /// "Fusionar" between two different installations is refused.
    DifferentInstallation,
    /// "Restaurar" needs the database to be a file.
    NeedsFile,
    Core(CoreError),
}

pub type Result<T> = std::result::Result<T, BackupError>;

impl BackupError {
    /// Stable identifier used by the UI to pick a message.
    pub fn code(&self) -> &'static str {
        match self {
            BackupError::PasswordTooShort => "backup_password_too_short",
            BackupError::WrongPasswordOrDamaged => "backup_wrong_password_or_damaged",
            BackupError::WorkFactorTooHigh => "backup_work_factor_too_high",
            BackupError::TooLarge => "backup_too_large",
            BackupError::NewerVersion => "backup_newer_version",
            BackupError::DifferentInstallation => "backup_different_installation",
            BackupError::NeedsFile => "backup_needs_file",
            BackupError::Core(e) => e.code(),
        }
    }
}

impl fmt::Display for BackupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BackupError::Core(e) => e.fmt(f),
            other => f.write_str(other.code()),
        }
    }
}

impl std::error::Error for BackupError {}

impl From<CoreError> for BackupError {
    fn from(error: CoreError) -> Self {
        BackupError::Core(error)
    }
}

impl From<rusqlite::Error> for BackupError {
    fn from(error: rusqlite::Error) -> Self {
        BackupError::Core(error.into())
    }
}

impl From<std::io::Error> for BackupError {
    fn from(error: std::io::Error) -> Self {
        BackupError::Core(error.into())
    }
}

impl From<serde_json::Error> for BackupError {
    fn from(error: serde_json::Error) -> Self {
        BackupError::Core(error.into())
    }
}

/// Summary stored in the copy, shown before "Restaurar" (date, last invoice).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub app_version: String,
    pub schema_version: u32,
    /// Milliseconds since the Unix epoch.
    pub created_at: i64,
    pub installation_id: Option<String>,
    /// Device that made the copy.
    pub device_id: String,
    pub last_numbers: Vec<SeriesNumber>,
    pub last_invoice: Option<LastInvoice>,
    /// Issued facturas and rectificativas in the copy.
    pub issued_invoices: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeriesNumber {
    pub series_code: String,
    pub year: i64,
    pub last_number: i64,
    pub last_issue_date: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastInvoice {
    pub display_number: String,
    pub issue_date: String,
}

/// What "Restaurar" did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RestoreReport {
    pub manifest: Manifest,
    /// Copy of the database as it was just before the restore.
    pub snapshot: PathBuf,
    /// The new identity of this device.
    pub device_id: String,
    /// Its new series tag for quotes and delivery notes (never "" and never
    /// the tag of the device that made the copy, which may still be in use).
    pub device_tag: String,
}

/// What "Fusionar" did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct MergeReport {
    pub added: usize,
    pub updated: usize,
    /// Rows refused by the rules, kept in `sync_quarantine` with an alert.
    pub quarantined: usize,
}

/// Before "Restaurar": the copy's summary and how many issued invoices exist
/// only on this device (they would leave the live data; the snapshot keeps them).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BackupInfo {
    pub manifest: Manifest,
    pub invoices_only_here: i64,
}

/// Name start of the work folders (they hold a plaintext copy of the data).
const WORK_PREFIX: &str = ".opendocx-backup-";

/// Temporary folder next to the database (never in the user's export folder),
/// removed when dropped.
struct WorkDir(PathBuf);

impl WorkDir {
    fn new(db: &Db) -> Result<Self> {
        let parent = db
            .path()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .unwrap_or_else(std::env::temp_dir);
        let path = parent.join(format!("{WORK_PREFIX}{}", new_id()));
        std::fs::create_dir_all(&path)?;
        Ok(WorkDir(path))
    }
}

/// Removes the work folders a crash left next to the database file (each
/// holds a plaintext copy of the data). Call it while no copy is being made
/// or opened: at start-up and when a client's data is erased. Returns how
/// many were removed; does nothing for an in-memory database.
pub fn remove_work_dirs(db: &Db) -> CoreResult<usize> {
    let Some(parent) = db.path().and_then(Path::parent) else {
        return Ok(0);
    };
    let mut removed = 0;
    for entry in std::fs::read_dir(parent)? {
        let entry = entry?;
        let stale = entry.file_name().to_string_lossy().starts_with(WORK_PREFIX)
            && entry.file_type()?.is_dir();
        if stale {
            std::fs::remove_dir_all(entry.path())?;
            removed += 1;
        }
    }
    Ok(removed)
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn sql_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

// ------------------------------------------------------------------ export

/// "Exportar copia": writes the encrypted copy to `dest` (through `dest.part`,
/// so a failure never leaves half a file under the final name).
pub fn export(db: &Db, blobs_dir: &Path, password: &str, dest: &Path) -> Result<Manifest> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(BackupError::PasswordTooShort);
    }
    let work = WorkDir::new(db)?;
    let copy = work.0.join(DATABASE);
    db.conn().execute("VACUUM INTO ?1", [sql_path(&copy)])?;
    let (manifest, hashes) = {
        let conn = Connection::open(&copy)?;
        conn.query_row("PRAGMA journal_mode = DELETE", [], |_| Ok(()))?;
        conn.pragma_update(None, "secure_delete", "ON")?;
        for table in LOCAL_TABLES {
            conn.execute(&format!("DELETE FROM {table}"), [])?;
        }
        conn.execute_batch("VACUUM")?;
        let manifest = manifest(&conn, db.device_id())?;
        let hashes: Vec<String> = conn
            .prepare("SELECT hash FROM blobs ORDER BY hash")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        (manifest, hashes)
    };

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let zip_error = |e: zip::result::ZipError| CoreError::Io(std::io::Error::other(e));
    zip.start_file(MANIFEST, options).map_err(zip_error)?;
    zip.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
    zip.start_file(DATABASE, options).map_err(zip_error)?;
    zip.write_all(&std::fs::read(&copy)?)?;
    for hash in hashes {
        match blobs::read(blobs_dir, &hash) {
            Ok(bytes) => {
                zip.start_file(format!("{BLOBS}{hash}"), options)
                    .map_err(zip_error)?;
                zip.write_all(&bytes)?;
            }
            // A file missing on disk must not block the copy of the data.
            Err(CoreError::NotFound(_)) => {}
            Err(other) => return Err(other.into()),
        }
    }
    let plaintext = zip.finish().map_err(zip_error)?.into_inner();
    if plaintext.len() as u64 > MAX_PLAINTEXT {
        return Err(BackupError::TooLarge);
    }

    let mut recipient = age::scrypt::Recipient::new(SecretString::from(password));
    recipient.set_work_factor(WORK_FACTOR);
    let ciphertext = age::encrypt(&recipient, &plaintext)
        .map_err(|e| CoreError::Io(std::io::Error::other(e.to_string())))?;
    drop(plaintext);

    let mut partial = dest.as_os_str().to_owned();
    partial.push(".part");
    let partial = PathBuf::from(partial);
    let written = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&partial)?;
        file.write_all(&ciphertext)?;
        file.sync_all()?;
        std::fs::rename(&partial, dest)
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&partial);
        return Err(e.into());
    }
    settings::set_local(db.conn(), LAST_BACKUP_KEY, &manifest.created_at)?;
    Ok(manifest)
}

fn manifest(conn: &Connection, device_id: &str) -> Result<Manifest> {
    let last_numbers = conn
        .prepare(
            "SELECT series_code, year, last_number, last_issue_date FROM series_counters
             ORDER BY year, series_code",
        )?
        .query_map([], |row| {
            Ok(SeriesNumber {
                series_code: row.get(0)?,
                year: row.get(1)?,
                last_number: row.get(2)?,
                last_issue_date: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let last_invoice = conn
        .query_row(
            &format!(
                "SELECT display_number, issue_date FROM documents WHERE {FISCAL_ISSUED}
                 ORDER BY issue_date DESC, issued_at DESC LIMIT 1"
            ),
            [],
            |row| {
                Ok(LastInvoice {
                    display_number: row.get(0)?,
                    issue_date: row.get(1)?,
                })
            },
        )
        .optional()?;
    Ok(Manifest {
        format: FORMAT,
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        schema_version: SCHEMA_VERSION,
        created_at: now_ms() as i64,
        installation_id: settings::installation_id(conn)?,
        device_id: device_id.to_owned(),
        last_numbers,
        last_invoice,
        issued_invoices: count_issued(conn, "main")?,
    })
}

fn count_issued(conn: &Connection, schema: &str) -> Result<i64> {
    Ok(conn.query_row(
        &format!("SELECT COUNT(*) FROM {schema}.documents WHERE {FISCAL_ISSUED}"),
        [],
        |row| row.get(0),
    )?)
}

// ------------------------------------------------------------------ import

/// A decrypted, checked copy unpacked in a work folder.
struct Unpacked {
    work: WorkDir,
    manifest: Manifest,
    blobs: Vec<String>,
}

impl Unpacked {
    fn database(&self) -> PathBuf {
        self.work.0.join(DATABASE)
    }

    fn blob(&self, hash: &str) -> PathBuf {
        self.work.0.join("blobs").join(hash)
    }
}

fn decrypt(src: &Path, password: &str) -> Result<Vec<u8>> {
    let file = std::fs::File::open(src)?;
    if file.metadata()?.len() > MAX_FILE {
        return Err(BackupError::TooLarge);
    }
    let mut ciphertext = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut ciphertext)?;
    if ciphertext.len() as u64 > MAX_FILE {
        return Err(BackupError::TooLarge);
    }
    let mut identity = age::scrypt::Identity::new(SecretString::from(password));
    identity.set_max_work_factor(MAX_WORK_FACTOR);
    let plaintext = age::decrypt(&identity, &ciphertext).map_err(|e| match e {
        age::DecryptError::ExcessiveWork { .. } => BackupError::WorkFactorTooHigh,
        _ => BackupError::WrongPasswordOrDamaged,
    })?;
    if plaintext.len() as u64 > MAX_PLAINTEXT {
        return Err(BackupError::TooLarge);
    }
    Ok(plaintext)
}

/// Largest manifest accepted (a short JSON summary).
const MAX_MANIFEST: u64 = 1024 * 1024;

/// Copies one ZIP entry into `out` through a small buffer, so a large
/// database never sits whole in memory (phones with 2–3 GB of RAM).
/// `unpacked` counts every byte against [`MAX_UNPACKED`]. Reading to the end
/// checks the CRC: a read error means a damaged copy; a write error is a
/// real disk error.
fn copy_entry(
    entry: &mut impl Read,
    out: &mut impl Write,
    mut hasher: Option<&mut Sha256>,
    unpacked: &mut u64,
) -> Result<()> {
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = match entry.read(&mut buf) {
            Ok(0) => return Ok(()),
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(BackupError::WrongPasswordOrDamaged),
        };
        *unpacked += n as u64;
        if *unpacked > MAX_UNPACKED {
            return Err(BackupError::TooLarge);
        }
        if let Some(hasher) = hasher.as_deref_mut() {
            hasher.update(&buf[..n]);
        }
        out.write_all(&buf[..n])?;
    }
}

fn unpack(db: &Db, src: &Path, password: &str) -> Result<Unpacked> {
    let plaintext = decrypt(src, password)?;
    fn damaged<E>(_: E) -> BackupError {
        BackupError::WrongPasswordOrDamaged
    }
    let mut archive = zip::ZipArchive::new(Cursor::new(&plaintext[..])).map_err(damaged)?;
    if archive.len() > MAX_ENTRIES {
        return Err(BackupError::WrongPasswordOrDamaged);
    }
    let work = WorkDir::new(db)?;
    std::fs::create_dir_all(work.0.join("blobs"))?;
    let mut manifest: Option<Manifest> = None;
    let mut has_database = false;
    let mut hashes = BTreeSet::new();
    let mut unpacked = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(damaged)?;
        let name = entry.name().map_err(damaged)?.into_owned();
        if name == MANIFEST && manifest.is_none() {
            let mut bytes = Vec::new();
            copy_entry(
                &mut (&mut entry).take(MAX_MANIFEST + 1),
                &mut bytes,
                None,
                &mut unpacked,
            )?;
            if bytes.len() as u64 > MAX_MANIFEST {
                return Err(BackupError::WrongPasswordOrDamaged);
            }
            manifest = Some(serde_json::from_slice(&bytes).map_err(damaged)?);
        } else if name == DATABASE && !has_database {
            let mut file = std::fs::File::create(work.0.join(DATABASE))?;
            copy_entry(&mut entry, &mut file, None, &mut unpacked)?;
            has_database = true;
        } else if let Some(hash) = name.strip_prefix(BLOBS) {
            if !blobs::is_hash(hash) || !hashes.insert(hash.to_owned()) {
                return Err(BackupError::WrongPasswordOrDamaged);
            }
            let path = work.0.join("blobs").join(hash);
            let mut hasher = Sha256::new();
            let mut file = std::fs::File::create(&path)?;
            copy_entry(&mut entry, &mut file, Some(&mut hasher), &mut unpacked)?;
            if hex(&hasher.finalize()) != hash {
                return Err(BackupError::WrongPasswordOrDamaged);
            }
        } else {
            return Err(BackupError::WrongPasswordOrDamaged);
        }
    }
    drop(plaintext);
    let manifest = manifest.ok_or(BackupError::WrongPasswordOrDamaged)?;
    if manifest.format > FORMAT || manifest.schema_version > SCHEMA_VERSION {
        return Err(BackupError::NewerVersion);
    }
    if manifest.format != FORMAT || !has_database {
        return Err(BackupError::WrongPasswordOrDamaged);
    }
    Ok(Unpacked {
        work,
        manifest,
        blobs: hashes.into_iter().collect(),
    })
}

/// Opens the unpacked database (migrating it to this version) after checking
/// its integrity, and refuses it unless its schema is exactly ours, so a copy
/// can never bring in a table or trigger the app does not create itself.
/// Opening it gives it a new device identity.
fn open_checked(unpacked: &Unpacked) -> Result<Db> {
    let path = unpacked.database();
    {
        let conn = Connection::open(&path)?;
        let check = |conn: &Connection| -> rusqlite::Result<(String, u32)> {
            let integrity = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
            let version = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
            Ok((integrity, version))
        };
        match check(&conn) {
            Ok((integrity, version))
                if integrity == "ok" && version == unpacked.manifest.schema_version => {}
            _ => return Err(BackupError::WrongPasswordOrDamaged),
        }
    }
    let db = Db::open(&path).map_err(|e| match e {
        CoreError::SchemaTooNew => BackupError::NewerVersion,
        _ => BackupError::WrongPasswordOrDamaged,
    })?;
    if schema(db.conn())? != schema(Db::open_in_memory()?.conn())? {
        return Err(BackupError::WrongPasswordOrDamaged);
    }
    Ok(db)
}

type SchemaRow = (String, String, String, Option<String>);

fn schema(conn: &Connection) -> Result<Vec<SchemaRow>> {
    Ok(conn
        .prepare("SELECT type, name, tbl_name, sql FROM sqlite_master ORDER BY type, name")?
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// Content-addressed files are only ever added.
fn copy_blobs(unpacked: &Unpacked, blobs_dir: &Path) -> Result<()> {
    if unpacked.blobs.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(blobs_dir)?;
    for hash in &unpacked.blobs {
        let target = blobs_dir.join(hash);
        if target.is_file() {
            continue;
        }
        let partial = blobs_dir.join(format!("{hash}.part"));
        std::fs::copy(unpacked.blob(hash), &partial)?;
        std::fs::rename(&partial, &target)?;
    }
    Ok(())
}

/// Decrypts and checks a copy without changing anything (for the
/// "Restaurar" confirmation: date, last invoice, invoices only here).
pub fn inspect(db: &Db, src: &Path, password: &str) -> Result<BackupInfo> {
    let unpacked = unpack(db, src, password)?;
    let checked = open_checked(&unpacked)?;
    checked.checkpoint()?;
    drop(checked);
    let invoices_only_here = with_attached(db, &unpacked.database(), |conn| {
        Ok(conn.query_row(
            &format!(
                "SELECT COUNT(*) FROM main.documents WHERE {FISCAL_ISSUED}
                 AND id NOT IN (SELECT id FROM {INCOMING}.documents WHERE {FISCAL_ISSUED})"
            ),
            [],
            |row| row.get(0),
        )?)
    })?;
    Ok(BackupInfo {
        manifest: unpacked.manifest,
        invoices_only_here,
    })
}

fn with_attached<T>(db: &Db, path: &Path, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    db.conn().execute(
        &format!("ATTACH DATABASE ?1 AS {INCOMING}"),
        [sql_path(path)],
    )?;
    let result = f(db.conn());
    let detached = db
        .conn()
        .execute(&format!("DETACH DATABASE {INCOMING}"), []);
    let value = result?;
    detached?;
    Ok(value)
}

// ----------------------------------------------------------------- restore

/// Tags a restore keeps free for devices paired after the copy was made: the
/// copy's device list does not know them, and a tag must never be given twice
/// (two recoveries would open the same invoice series).
pub const RESERVED_TAGS: usize = 8;

/// "Restaurar": replaces the data of this device with the copy. A snapshot of
/// the current database is taken first, this device gets a new identity (so
/// peers never confuse it with the device that made the copy) and the
/// talonario is not granted. The new identity is registered with a new series
/// tag, after [`RESERVED_TAGS`] tags kept for devices paired since the copy,
/// named `device_name` or, if `None`, after the device that made the copy
/// plus " (restaurado)"; its entry lists the identities it replaces. Clients
/// erased here stay erased (GDPR art. 17). Device keys, pairings and sync
/// state start empty; this device's preferences, PIN, recent files and unread
/// sync alerts stay.
pub fn restore(
    db: &mut Db,
    blobs_dir: &Path,
    src: &Path,
    password: &str,
    device_name: Option<&str>,
) -> Result<RestoreReport> {
    let path = db.path().ok_or(BackupError::NeedsFile)?.to_path_buf();
    let unpacked = unpack(db, src, password)?;
    let erased = erased_here(db.conn())?;
    let mut restored = open_checked(&unpacked)?;
    let device_id = restored.device_id().to_owned();
    let previous_device = db.device_id().to_owned();
    let created_at = unpacked.manifest.created_at;
    let source = &unpacked.manifest.device_id;
    let device_tag = restored.write(|tx| {
        continue_clock(tx)?;
        for erasure in &erased {
            erase_again(tx, erasure)?;
        }
        let name = match device_name {
            Some(name) if !name.trim().is_empty() => name.trim().to_owned(),
            _ => {
                let source = settings::device_registry(tx)?
                    .remove(source)
                    .map(|entry| entry.name)
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| "Dispositivo".to_owned());
                format!("{source} (restaurado)")
            }
        };
        settings::reserve_device_tags(tx, RESERVED_TAGS)?;
        let tag = settings::register_device(tx, tx.device_id(), &name)?;
        let mut registry = settings::device_registry(tx)?;
        if let Some(entry) = registry.get_mut(tx.device_id()) {
            for old in [previous_device.as_str(), source.as_str()] {
                if !old.is_empty()
                    && old != tx.device_id()
                    && !entry.replaces.iter().any(|r| r == old)
                {
                    entry.replaces.push(old.to_owned());
                }
            }
        }
        settings::set(tx, settings::KEY_DEVICES, &registry)?;
        audit::record(
            tx,
            "backup_restored",
            None,
            serde_json::json!({
                "backup_created_at": created_at,
                "previous_device": previous_device,
                "device_tag": tag,
            }),
        )?;
        Ok(tag)
    })?;
    // Rollback journal while it is attached below, so every write lands in
    // the file that is moved into place.
    restored.checkpoint()?;
    restored
        .conn()
        .query_row("PRAGMA journal_mode = DELETE", [], |_| Ok(()))?;
    drop(restored);

    let prepared = unpacked.database();
    with_attached(db, &prepared, |conn| {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(&format!(
            "INSERT INTO {INCOMING}.device_settings SELECT * FROM main.device_settings;
             INSERT INTO {INCOMING}.recent_docs SELECT * FROM main.recent_docs;
             INSERT INTO {INCOMING}.sync_quarantine SELECT * FROM main.sync_quarantine;
             INSERT INTO {INCOMING}.secrets SELECT * FROM main.secrets WHERE name = 'ai_api_key';"
        ))?;
        tx.commit()?;
        Ok(())
    })?;
    copy_blobs(&unpacked, blobs_dir)?;

    let snapshot = pre_restore_snapshot(db, &path)?;
    swap(db, &path, &prepared, &snapshot)?;
    Ok(RestoreReport {
        manifest: unpacked.manifest.clone(),
        snapshot,
        device_id,
        device_tag,
    })
}

/// The new identity's clock and sequence continue after the restored rows.
fn continue_clock(tx: &WriteTx<'_>) -> CoreResult<()> {
    let mut seq = 0i64;
    for (table, has_hlc) in SYNCED_TABLES {
        let max: Option<i64> =
            tx.query_row(&format!("SELECT MAX(local_seq) FROM {table}"), [], |row| {
                row.get(0)
            })?;
        seq = seq.max(max.unwrap_or(0));
        if has_hlc {
            let hlc: Option<String> =
                tx.query_row(&format!("SELECT MAX(hlc) FROM {table}"), [], |row| {
                    row.get(0)
                })?;
            if let Some(hlc) = hlc {
                tx.observe_hlc(&hlc)?;
            }
        }
    }
    tx.execute(
        "UPDATE local_meta SET value = ?1 WHERE key = 'seq' AND value < ?1",
        [seq],
    )?;
    Ok(())
}

/// A client erased on this device: id, first erasure time, deleted.
struct Erasure {
    client: String,
    at: i64,
    deleted: bool,
}

/// Clients erased on this device (by their row or by the audit log), so a
/// restored copy cannot bring their data back.
fn erased_here(conn: &Connection) -> Result<Vec<Erasure>> {
    Ok(conn
        .prepare(
            "SELECT e.id, MIN(e.at), COALESCE(MAX(c.deleted), 0) FROM (
               SELECT id, erased_at AS at FROM clients WHERE erased_at IS NOT NULL
               UNION ALL
               SELECT entity_id, at FROM audit_log
                WHERE action = 'client_erased' AND entity_id IS NOT NULL) e
             LEFT JOIN clients c ON c.id = e.id
             GROUP BY e.id ORDER BY e.id",
        )?
        .query_map([], |row| {
            Ok(Erasure {
                client: row.get(0)?,
                at: row.get(1)?,
                deleted: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// Erases a client of the restored copy again, as the user did here: the row
/// is anonymised and documents that may still change lose the data
/// ([`privacy::SCRUBBABLE_DOCS`]). A client the copy never had is skipped.
fn erase_again(tx: &WriteTx<'_>, erasure: &Erasure) -> CoreResult<()> {
    match privacy::erase_client_at(tx, &erasure.client, erasure.at) {
        Ok(_) => {}
        Err(CoreError::NotFound(_)) => return Ok(()),
        Err(other) => return Err(other),
    }
    if erasure.deleted {
        let stamp = tx.stamp()?;
        tx.execute(
            "UPDATE clients SET deleted = 1, hlc = ?2, local_seq = ?3
             WHERE id = ?1 AND deleted = 0",
            rusqlite::params![erasure.client, stamp.hlc, stamp.seq],
        )?;
    }
    Ok(())
}

/// Same name pattern as the pre-migration copies, so the GDPR erasure also
/// cleans it ([`Db::snapshots`]).
fn pre_restore_snapshot(db: &Db, path: &Path) -> Result<PathBuf> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let target = path.with_file_name(format!("{file_name}.snapshot-{:013}-restore", now_ms()));
    db.conn().execute("VACUUM INTO ?1", [sql_path(&target)])?;
    Ok(target)
}

/// Closes the live database, puts the prepared one in its place and reopens.
/// If anything fails after the old file is gone, the snapshot is put back.
fn swap(db: &mut Db, path: &Path, prepared: &Path, snapshot: &Path) -> Result<()> {
    db.checkpoint()?;
    drop(std::mem::replace(db, Db::open_in_memory()?));
    let mut sidecars = Vec::new();
    for suffix in ["-wal", "-shm"] {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        sidecars.push(PathBuf::from(name));
    }
    let remove_sidecars = || -> std::io::Result<()> {
        for sidecar in &sidecars {
            match std::fs::remove_file(sidecar) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(())
    };
    if let Err(e) = remove_sidecars().and_then(|()| std::fs::rename(prepared, path)) {
        *db = Db::open(path)?;
        return Err(e.into());
    }
    match Db::open(path) {
        Ok(reopened) => {
            *db = reopened;
            Ok(())
        }
        Err(e) => {
            remove_sidecars()?;
            std::fs::copy(snapshot, path)?;
            *db = Db::open(path)?;
            Err(e.into())
        }
    }
}

// ------------------------------------------------------------------- merge

/// "Fusionar": applies the copy with the sync merge rules (docs/PLAN.md §6).
/// Refused when the copy belongs to another installation. Rows the rules
/// refuse go to `sync_quarantine`. The talonario follows the lease rule
/// (higher epoch wins), so nothing is granted that sync would not grant.
pub fn merge(db: &mut Db, blobs_dir: &Path, src: &Path, password: &str) -> Result<MergeReport> {
    let unpacked = unpack(db, src, password)?;
    let incoming = open_checked(&unpacked)?;
    let theirs = settings::installation_id(incoming.conn())?;
    incoming.checkpoint()?;
    drop(incoming);
    let ours = settings::installation_id(db.conn())?;
    if let (Some(ours), Some(theirs)) = (&ours, &theirs) {
        if ours != theirs {
            return Err(BackupError::DifferentInstallation);
        }
    }
    copy_blobs(&unpacked, blobs_dir)?;
    let peer = format!("backup:{}", unpacked.manifest.device_id);
    let created_at = unpacked.manifest.created_at;
    db.conn().execute(
        &format!("ATTACH DATABASE ?1 AS {INCOMING}"),
        [sql_path(&unpacked.database())],
    )?;
    let result = db.write(|tx| {
        let mut merger = Merger {
            tx,
            peer: &peer,
            report: MergeReport::default(),
            max_hlc: String::new(),
        };
        merger.merge_all().map_err(|e| match e {
            BackupError::Core(core) => core,
            other => CoreError::Rule(other.code()),
        })?;
        if !merger.max_hlc.is_empty() {
            tx.observe_hlc(&merger.max_hlc)?;
        }
        let report = merger.report;
        audit::record(
            tx,
            "backup_merged",
            None,
            serde_json::json!({
                "backup_created_at": created_at,
                "added": report.added,
                "updated": report.updated,
                "quarantined": report.quarantined,
            }),
        )?;
        Ok(report)
    });
    let detached = db
        .conn()
        .execute(&format!("DETACH DATABASE {INCOMING}"), []);
    let report = result?;
    detached?;
    Ok(report)
}

struct Merger<'a, 'b> {
    tx: &'a WriteTx<'b>,
    peer: &'a str,
    report: MergeReport,
    max_hlc: String,
}

/// The quarantine reason for a document row the database refused, with the
/// same codes as sync (`merge.rs`), so the same alerts block issuing:
/// `number_collision` (an issued invoice whose number exists here),
/// `duplicate_number` (a quote or delivery note), `rejected` (a trigger or
/// other rule). `None`: not a refusal but a real database error.
fn refusal_reason(error: &rusqlite::Error, issued_fiscal: bool) -> Option<&'static str> {
    match error {
        rusqlite::Error::SqliteFailure(failure, _)
            if failure.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
        {
            Some(if issued_fiscal {
                "number_collision"
            } else {
                "duplicate_number"
            })
        }
        _ if error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) => Some("rejected"),
        _ => None,
    }
}

impl Merger<'_, '_> {
    fn merge_all(&mut self) -> Result<()> {
        self.settings()?;
        let erased_before = self.erased_clients()?;
        for table in ["clients", "catalogue_items", "templates"] {
            self.last_writer_wins(table)?;
        }
        self.keep_erasures(&erased_before)?;
        self.documents()?;
        self.clear_erased_snapshots()?;
        self.counters()?;
        self.lease()?;
        self.union("blobs", "hash")?;
        self.union("audit_log", "id")?;
        Ok(())
    }

    fn seen(&mut self, hlc: &str) {
        if hlc > self.max_hlc.as_str() {
            self.max_hlc = hlc.to_owned();
        }
    }

    fn columns(&self, table: &str) -> Result<Vec<String>> {
        Ok(self
            .tx
            .prepare(&format!(
                "SELECT name FROM pragma_table_info('{table}', 'main')"
            ))?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    fn copy_row(&self, table: &str, key: &str, id: &str) -> Result<()> {
        self.try_copy_row(table, key, id)??;
        Ok(())
    }

    /// Inserts or overwrites the local row with the incoming one (through the
    /// same triggers as local writes), with a new local sequence number. The
    /// inner result is the statement's, so a refused row can be quarantined.
    fn try_copy_row(&self, table: &str, key: &str, id: &str) -> Result<rusqlite::Result<usize>> {
        let columns = self.columns(table)?;
        let names = columns.join(", ");
        let values = columns
            .iter()
            .map(|c| if c == "local_seq" { "?2" } else { c.as_str() })
            .collect::<Vec<_>>()
            .join(", ");
        let updates = columns
            .iter()
            .filter(|c| c.as_str() != key)
            .map(|c| format!("{c} = excluded.{c}"))
            .collect::<Vec<_>>()
            .join(", ");
        let seq = self.tx.next_seq()?;
        Ok(self.tx.execute(
            &format!(
                "INSERT INTO main.{table} ({names}) SELECT {values} FROM {INCOMING}.{table}
                 WHERE {key} = ?1 ON CONFLICT ({key}) DO UPDATE SET {updates}"
            ),
            rusqlite::params![id, seq],
        ))
    }

    /// Keeps a refused incoming row for the user to read.
    fn quarantine(&mut self, table: &str, key: &str, id: &str, reason: &str) -> Result<()> {
        let row = self.tx.query_row(
            &format!("SELECT * FROM {INCOMING}.{table} WHERE {key} = ?1"),
            [id],
            |row| {
                let mut map = serde_json::Map::new();
                for (index, name) in row.as_ref().column_names().enumerate() {
                    let value = match row.get::<_, Value>(index)? {
                        Value::Null => serde_json::Value::Null,
                        Value::Integer(i) => i.into(),
                        Value::Real(r) => r.into(),
                        Value::Text(t) => t.into(),
                        Value::Blob(b) => sha256_hex(&b).into(),
                    };
                    map.insert(name.to_owned(), value);
                }
                Ok(serde_json::Value::Object(map))
            },
        )?;
        // Merging the same copy twice must not repeat the alert.
        self.tx.execute(
            "INSERT INTO sync_quarantine (at, peer, table_name, row_json, reason)
             SELECT ?1, ?2, ?3, ?4, ?5 WHERE NOT EXISTS (SELECT 1 FROM sync_quarantine
               WHERE table_name = ?3 AND row_json = ?4 AND reason = ?5)",
            rusqlite::params![now_ms() as i64, self.peer, table, row.to_string(), reason],
        )?;
        self.report.quarantined += 1;
        Ok(())
    }

    /// Ids, incoming clock and local clock (`None` when the row is new here).
    fn pairs(&self, table: &str, key: &str) -> Result<Vec<(String, String, Option<String>)>> {
        Ok(self
            .tx
            .prepare(&format!(
                "SELECT b.{key}, b.hlc, m.hlc FROM {INCOMING}.{table} b
                 LEFT JOIN main.{table} m ON m.{key} = b.{key} ORDER BY b.{key}"
            ))?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Settings: last writer wins per key; the installation id is never
    /// replaced; the device registry merges by union.
    fn settings(&mut self) -> Result<()> {
        for (key, theirs, ours) in self.pairs("settings", "key")? {
            if key == settings::KEY_DEVICES {
                self.device_registry(&theirs, ours.as_deref())?;
                continue;
            }
            let newer = match &ours {
                None => true,
                Some(_) if key == settings::KEY_INSTALLATION => false,
                Some(ours) => theirs > *ours,
            };
            if newer {
                self.copy_row("settings", "key", &key)?;
                self.seen(&theirs);
                self.count(ours.is_none());
            }
        }
        Ok(())
    }

    fn count(&mut self, added: bool) {
        if added {
            self.report.added += 1;
        } else {
            self.report.updated += 1;
        }
    }

    fn device_registry(&mut self, theirs_hlc: &str, ours_hlc: Option<&str>) -> Result<()> {
        let theirs: opendocx_core::model::DeviceRegistry =
            serde_json::from_str(&self.tx.query_row(
                &format!("SELECT value_json FROM {INCOMING}.settings WHERE key = ?1"),
                [settings::KEY_DEVICES],
                |row| row.get::<_, String>(0),
            )?)?;
        let ours = settings::device_registry(self.tx)?;
        let (mut merged, other) = if ours_hlc.is_some_and(|o| o >= theirs_hlc) {
            (ours.clone(), theirs)
        } else {
            (theirs, ours.clone())
        };
        for (device, entry) in other {
            merged.entry(device).or_insert(entry);
        }
        if merged != ours {
            settings::set(self.tx, settings::KEY_DEVICES, &merged)?;
            self.count(ours_hlc.is_none());
        }
        Ok(())
    }

    /// Clients, catalogue items and templates: last writer wins per row (a
    /// tombstone is a write like any other).
    fn last_writer_wins(&mut self, table: &str) -> Result<()> {
        for (id, theirs, ours) in self.pairs(table, "id")? {
            if ours.as_ref().is_none_or(|ours| theirs > *ours) {
                self.copy_row(table, "id", &id)?;
                self.seen(&theirs);
                self.count(ours.is_none());
            }
        }
        Ok(())
    }

    /// Clients erased on either side, with the earliest erasure time.
    fn erased_clients(&self) -> Result<Vec<(String, i64)>> {
        Ok(self
            .tx
            .prepare(&format!(
                "SELECT id, MIN(erased_at) FROM (
                   SELECT id, erased_at FROM main.clients WHERE erased_at IS NOT NULL
                   UNION ALL
                   SELECT id, erased_at FROM {INCOMING}.clients WHERE erased_at IS NOT NULL)
                 GROUP BY id"
            ))?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Erasure is sticky: a client erased on either side stays erased.
    fn keep_erasures(&mut self, erased: &[(String, i64)]) -> Result<()> {
        for (id, erased_at) in erased {
            let still_erased: Option<Option<i64>> = self
                .tx
                .query_row("SELECT erased_at FROM clients WHERE id = ?1", [id], |row| {
                    row.get(0)
                })
                .optional()?;
            if let Some(None) = still_erased {
                let stamp = self.tx.stamp()?;
                self.tx.execute(
                    privacy::ANONYMISE_CLIENT,
                    rusqlite::params![id, privacy::ERASED_NAME, erased_at],
                )?;
                self.tx.execute(
                    "UPDATE clients SET hlc = ?2, local_seq = ?3 WHERE id = ?1",
                    rusqlite::params![id, stamp.hlc, stamp.seq],
                )?;
            }
        }
        Ok(())
    }

    /// Documents that may still change lose the data of erased clients (a
    /// pending rectificativa keeps it, [`privacy::SCRUBBABLE_DOCS`]).
    fn clear_erased_snapshots(&mut self) -> Result<()> {
        let ids: Vec<String> = self
            .tx
            .prepare(&format!(
                "SELECT id FROM documents WHERE {} AND client_id IN
                 (SELECT id FROM clients WHERE erased_at IS NOT NULL)",
                privacy::SCRUBBABLE_DOCS
            ))?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for id in ids {
            let stamp = self.tx.stamp()?;
            self.tx.execute(
                "UPDATE documents SET client_snapshot_json = NULL, client_id = NULL, hlc = ?2,
                 local_seq = ?3 WHERE id = ?1",
                rusqlite::params![id, stamp.hlc, stamp.seq],
            )?;
        }
        Ok(())
    }

    /// Issued facturas and rectificativas are insert-only (later only payment,
    /// LWW, and archive, sticky); other documents are whole-row LWW. A
    /// different content for an issued invoice, or a number already used by
    /// another document, goes to quarantine.
    fn documents(&mut self) -> Result<()> {
        type Row = (String, String, bool, Option<String>, i64);
        let rows: Vec<(Row, Option<Row>)> = self
            .tx
            .prepare(&format!(
                "SELECT b.id, b.hlc, {}, b.content_hash, b.archived,
                        m.id, m.hlc, {}, m.content_hash, m.archived
                 FROM {INCOMING}.documents b LEFT JOIN main.documents m ON m.id = b.id
                 ORDER BY b.id",
                fiscal("b"),
                fiscal("m")
            ))?
            .query_map([], |row| {
                let theirs = (
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                );
                let ours = match row.get::<_, Option<String>>(5)? {
                    None => None,
                    Some(id) => Some((id, row.get(6)?, row.get(7)?, row.get(8)?, row.get(9)?)),
                };
                Ok((theirs, ours))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for ((id, theirs_hlc, theirs_issued, theirs_hash, theirs_archived), ours) in rows {
            let Some((_, ours_hlc, ours_issued, ours_hash, ours_archived)) = ours else {
                self.copy_document(&id, &theirs_hlc, theirs_issued, true)?;
                continue;
            };
            if ours_issued {
                if !theirs_issued {
                    continue;
                }
                if theirs_hash != ours_hash {
                    self.quarantine("documents", "id", &id, "content_hash_mismatch")?;
                    continue;
                }
                // Only the payment (last writer wins) and the archive flag
                // (sticky) may change; the triggers refuse anything else.
                let archived = theirs_archived.max(ours_archived);
                if theirs_hlc > ours_hlc {
                    let (status, paid_at): (String, Option<String>) = self.tx.query_row(
                        &format!(
                            "SELECT payment_status, paid_at FROM {INCOMING}.documents WHERE id = ?1"
                        ),
                        [&id],
                        |row| Ok((row.get(0)?, row.get(1)?)),
                    )?;
                    self.tx.execute(
                        "UPDATE documents SET payment_status = ?2, paid_at = ?3, archived = ?4,
                         hlc = ?5, local_seq = ?6 WHERE id = ?1",
                        rusqlite::params![
                            id,
                            status,
                            paid_at,
                            archived,
                            theirs_hlc,
                            self.tx.next_seq()?
                        ],
                    )?;
                    self.seen(&theirs_hlc);
                    self.report.updated += 1;
                } else if archived > ours_archived {
                    self.tx.execute(
                        "UPDATE documents SET archived = 1, local_seq = ?2 WHERE id = ?1",
                        rusqlite::params![id, self.tx.next_seq()?],
                    )?;
                    self.report.updated += 1;
                }
            } else if theirs_issued || theirs_hlc > ours_hlc {
                self.copy_document(&id, &theirs_hlc, theirs_issued, false)?;
            }
        }
        Ok(())
    }

    fn copy_document(
        &mut self,
        id: &str,
        hlc: &str,
        issued_fiscal: bool,
        added: bool,
    ) -> Result<()> {
        match self.try_copy_row("documents", "id", id)? {
            Ok(_) => {
                self.seen(hlc);
                self.count(added);
                Ok(())
            }
            Err(e) => match refusal_reason(&e, issued_fiscal) {
                Some(reason) => self.quarantine("documents", "id", id, reason),
                None => Err(e.into()),
            },
        }
    }

    /// Counters: the larger last number and last issue date.
    fn counters(&mut self) -> Result<()> {
        type Counter = (String, i64, Option<String>, String);
        let rows: Vec<(Counter, Option<Counter>)> = self
            .tx
            .prepare(&format!(
                "SELECT b.id, b.last_number, b.last_issue_date, b.hlc,
                        m.id, m.last_number, m.last_issue_date, m.hlc
                 FROM {INCOMING}.series_counters b
                 LEFT JOIN main.series_counters m ON m.id = b.id ORDER BY b.id"
            ))?
            .query_map([], |row| {
                let theirs = (row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?);
                let ours = match row.get::<_, Option<String>>(4)? {
                    None => None,
                    Some(id) => Some((id, row.get(5)?, row.get(6)?, row.get(7)?)),
                };
                Ok((theirs, ours))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for ((id, number, date, hlc), ours) in rows {
            let Some((_, our_number, our_date, our_hlc)) = ours else {
                self.copy_row("series_counters", "id", &id)?;
                self.seen(&hlc);
                self.report.added += 1;
                continue;
            };
            let last_number = number.max(our_number);
            let last_date = date.clone().max(our_date.clone());
            if last_number != our_number || last_date != our_date {
                let seq = self.tx.next_seq()?;
                let hlc = hlc.max(our_hlc);
                self.tx.execute(
                    "UPDATE main.series_counters SET last_number = ?2, last_issue_date = ?3,
                     hlc = ?4, local_seq = ?5 WHERE id = ?1",
                    rusqlite::params![id, last_number, last_date, hlc, seq],
                )?;
                self.seen(&hlc);
                self.report.updated += 1;
            }
        }
        Ok(())
    }

    /// Lease: the higher epoch wins the whole row; with equal epochs and
    /// different holders, the lower device id holds it.
    fn lease(&mut self) -> Result<()> {
        let read = |schema: &str| -> Result<Option<(String, i64, String)>> {
            Ok(self
                .tx
                .query_row(
                    &format!(
                        "SELECT holder_device, epoch, hlc FROM {schema}.lease WHERE id = 'fiscal'"
                    ),
                    [],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()?)
        };
        let Some((their_holder, their_epoch, hlc)) = read(INCOMING)? else {
            return Ok(());
        };
        let ours = read("main")?;
        let wins = match &ours {
            None => true,
            Some((our_holder, our_epoch, _)) => {
                their_epoch > *our_epoch
                    || (their_epoch == *our_epoch && their_holder < *our_holder)
            }
        };
        if wins {
            self.copy_row("lease", "id", "fiscal")?;
            self.seen(&hlc);
            self.count(ours.is_none());
        }
        Ok(())
    }

    /// Blobs and the audit log: union (rows are never changed).
    fn union(&mut self, table: &str, key: &str) -> Result<()> {
        let ids: Vec<String> = self
            .tx
            .prepare(&format!(
                "SELECT {key} FROM {INCOMING}.{table}
                 WHERE {key} NOT IN (SELECT {key} FROM main.{table}) ORDER BY {key}"
            ))?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for id in ids {
            self.copy_row(table, key, &id)?;
            self.report.added += 1;
        }
        Ok(())
    }
}
