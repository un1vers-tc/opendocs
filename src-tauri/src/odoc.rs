//! Files of «Word y Excel»: `.odoc` documents of the editor and `.ohoja`
//! spreadsheets. Open, save, recent list and local backups work the same for
//! both. The files are JSON written by the UI (src/features/editor/odoc.ts,
//! src/features/hoja/ohoja.ts); here we only check that they are sane before
//! they touch the disk, and that a file's extension matches what it holds.
//!
//! The web view never names a path to write: it may only save to a path that
//! is in the recent list, and paths enter that list only through the system
//! file dialog, by being created in the output folder, or by being opened
//! from the output folder. Phones have no file dialog for `.odoc` files, so
//! they list every document of the output folder («Todos mis documentos»).

use crate::commands::{open_db, AppState, CommandError};
use crate::files::output_dir;
use opendocx_core::settings;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};

/// Local (per-device) setting with the recent documents.
const RECENT_KEY: &str = "odoc_recent";
const MAX_RECENT: usize = 10;
/// Documents listed from the output folder on phones (newest first).
const MAX_LISTED: usize = 300;
/// Backups kept per document.
const MAX_BACKUPS: usize = 10;
/// Largest document accepted (images are embedded in it).
const MAX_BYTES: u64 = 50 * 1024 * 1024;
/// A new backup is written at most this often while the user keeps typing.
const BACKUP_EVERY_MS: u64 = 5 * 60 * 1000;
/// The backups of a document are deleted this long after the newest one
/// (the document was deleted, forgotten or not changed since).
const BACKUP_KEEP_MS: u64 = 90 * 24 * 60 * 60 * 1000;
/// Local setting with the name written in the header of a class paper.
const AUTHOR_KEY: &str = "author_name";

fn failed(code: &str) -> CommandError {
    CommandError::code(code)
}

/// What a file of «Word y Excel» holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A document of the editor (`.odoc`).
    Doc,
    /// A spreadsheet (`.ohoja`).
    Sheet,
}

impl Kind {
    const ALL: [Kind; 2] = [Kind::Doc, Kind::Sheet];

    fn extension(self) -> &'static str {
        match self {
            Kind::Doc => "odoc",
            Kind::Sheet => "ohoja",
        }
    }

    /// Value of the `format` field of the JSON.
    fn format(self) -> &'static str {
        match self {
            Kind::Doc => "opendocx-odoc",
            Kind::Sheet => "opendocx-ohoja",
        }
    }

    /// Highest `version` this build can read.
    fn max_version(self) -> u64 {
        1
    }

    /// File name used when the title is empty.
    fn untitled(self) -> &'static str {
        match self {
            Kind::Doc => "Documento",
            Kind::Sheet => "Hoja",
        }
    }

    /// Name of the file type in the save dialog (phones have none).
    #[cfg(desktop)]
    fn label(self) -> &'static str {
        match self {
            Kind::Doc => "Documento de opendocx",
            Kind::Sheet => "Hoja de cálculo de opendocx",
        }
    }

    fn of_format(format: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.format() == format)
    }

    fn of_path(path: &Path) -> Option<Kind> {
        let ext = path.extension()?;
        Kind::ALL
            .into_iter()
            .find(|k| ext.eq_ignore_ascii_case(k.extension()))
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// An entry of the recent list.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RecentDoc {
    pub path: String,
    pub title: String,
    pub opened_ms: u64,
}

/// A document read from disk: its path and its JSON text.
#[derive(Debug, Serialize)]
pub struct OdocFile {
    pub path: String,
    pub content: String,
}

/// What the commands need to know about a file's JSON.
struct Header {
    kind: Kind,
    id: String,
    title: String,
}

/// Checks that `content` is the JSON of a document or a sheet (object,
/// known format and version, safe id).
fn check(content: &str) -> Result<Header, CommandError> {
    if content.len() as u64 > MAX_BYTES {
        return Err(failed("odoc_too_big"));
    }
    let value: serde_json::Value =
        serde_json::from_str(content).map_err(|_| failed("odoc_invalid"))?;
    let kind = value
        .get("format")
        .and_then(|v| v.as_str())
        .and_then(Kind::of_format)
        .ok_or_else(|| failed("odoc_invalid"))?;
    let version = value
        .get("version")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| failed("odoc_invalid"))?;
    if version > kind.max_version() {
        return Err(failed("odoc_too_new"));
    }
    let id = value
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|id| is_safe_id(id))
        .ok_or_else(|| failed("odoc_invalid"))?;
    let title = value
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .chars()
        .take(200)
        .collect();
    Ok(Header {
        kind,
        id: id.to_owned(),
        title,
    })
}

/// Ids become folder names: letters, digits and hyphens only.
fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A file name from a title: no path separators or reserved characters.
fn file_stem(title: &str, kind: Kind) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned: String = cleaned
        .trim()
        .trim_matches('.')
        .trim()
        .chars()
        .take(80)
        .collect();
    if cleaned.is_empty() {
        kind.untitled().to_owned()
    } else {
        not_a_device(cleaned)
    }
}

/// Windows names that are devices, not files, whatever the extension.
const DEVICES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// `stem` with `_` after its first part if Windows would take it for a
/// device (`CON`, `nul.tema`, `COM1`…): writing there would not make a file.
pub(crate) fn not_a_device(stem: String) -> String {
    let first = stem.split('.').next().unwrap_or_default();
    let name = first.trim_end().to_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|prefix| {
        name.strip_prefix(prefix).is_some_and(|n| {
            let mut digits = n.chars();
            digits
                .next()
                .is_some_and(|d| d.is_ascii_digit() || matches!(d, '¹' | '²' | '³'))
                && digits.next().is_none()
        })
    });
    if DEVICES.contains(&name.as_str()) || numbered {
        let at = first.trim_end().len();
        format!("{}_{}", &stem[..at], &stem[at..])
    } else {
        stem
    }
}

fn has_extension(path: &Path) -> bool {
    Kind::of_path(path).is_some()
}

/// `path` with the extension of `kind` added if it has not got it.
#[cfg(any(desktop, test))]
fn with_extension(path: PathBuf, kind: Kind) -> PathBuf {
    if Kind::of_path(&path) == Some(kind) {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(format!(".{}", kind.extension()));
    PathBuf::from(name)
}

/// Writes through a temporary file, flushed to the disk before it replaces
/// the document, so a crash or power cut never leaves half a document.
fn write_atomic(path: &Path, content: &str) -> Result<(), CommandError> {
    use std::io::Write;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::File::create(&tmp)
        .and_then(|mut file| {
            file.write_all(content.as_bytes())?;
            file.sync_all()
        })
        .map_err(|e| {
            eprintln!("opendocx: cannot write {}: {e}", tmp.display());
            let _ = std::fs::remove_file(&tmp);
            failed("io")
        })?;
    std::fs::rename(&tmp, path).map_err(|e| {
        eprintln!("opendocx: cannot replace {}: {e}", path.display());
        let _ = std::fs::remove_file(&tmp);
        failed("io")
    })
}

/// Reads a document or a sheet; its content must match its extension.
fn read_file(path: &Path) -> Result<String, CommandError> {
    let Some(kind) = Kind::of_path(path) else {
        return Err(failed("odoc_invalid"));
    };
    let meta = std::fs::metadata(path).map_err(|e| {
        eprintln!("opendocx: cannot read {}: {e}", path.display());
        failed("io")
    })?;
    if meta.len() > MAX_BYTES {
        return Err(failed("odoc_too_big"));
    }
    let content = std::fs::read_to_string(path).map_err(|e| {
        eprintln!("opendocx: cannot read {}: {e}", path.display());
        failed("odoc_invalid")
    })?;
    if check(&content)?.kind != kind {
        return Err(failed("odoc_invalid"));
    }
    Ok(content)
}

/// Creates a new file `<dir>/<title>.odoc` (or `.ohoja`; adding " (2)",
/// " (3)"… if it exists) without overwriting anything.
fn create_unique(
    dir: &Path,
    title: &str,
    kind: Kind,
    content: &str,
) -> Result<PathBuf, CommandError> {
    use std::io::Write;
    let stem = file_stem(title, kind);
    let ext = kind.extension();
    for n in 1..1000 {
        let name = if n == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} ({n}).{ext}")
        };
        let path = dir.join(name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                file.write_all(content.as_bytes()).map_err(|e| {
                    eprintln!("opendocx: cannot write {}: {e}", path.display());
                    failed("io")
                })?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                eprintln!("opendocx: cannot create {}: {e}", path.display());
                return Err(failed("io"));
            }
        }
    }
    Err(failed("io"))
}

/// Puts `entry` first in the list, without repeating its path.
fn push_recent(list: &mut Vec<RecentDoc>, entry: RecentDoc) {
    list.retain(|r| r.path != entry.path);
    list.insert(0, entry);
    list.truncate(MAX_RECENT);
}

fn load_recent(state: &AppState) -> Result<Vec<RecentDoc>, CommandError> {
    Ok(settings::get_local(open_db(state)?.conn(), RECENT_KEY)?.unwrap_or_default())
}

fn store_recent(state: &AppState, list: &[RecentDoc]) -> Result<(), CommandError> {
    Ok(settings::set_local(
        open_db(state)?.conn(),
        RECENT_KEY,
        &list,
    )?)
}

fn remember(state: &AppState, path: &Path, title: &str) -> Result<RecentDoc, CommandError> {
    let mut list = load_recent(state)?;
    let entry = RecentDoc {
        path: path.to_string_lossy().into_owned(),
        title: title.to_owned(),
        opened_ms: now_ms(),
    };
    push_recent(&mut list, entry.clone());
    store_recent(state, &list)?;
    Ok(entry)
}

/// `path` if it is one of the entries of `list`.
fn in_list(list: &[RecentDoc], path: &str) -> Result<PathBuf, CommandError> {
    if list.iter().any(|r| r.path == path) {
        Ok(PathBuf::from(path))
    } else {
        Err(failed("not_found"))
    }
}

/// A path the UI may save to: it must be in the recent list.
fn known_path(state: &AppState, path: &str) -> Result<PathBuf, CommandError> {
    in_list(&load_recent(state)?, path)
}

/// True if `path` is a `.odoc` or `.ohoja` file directly inside `dir` (links resolved).
fn in_folder(dir: &Path, path: &Path) -> bool {
    let (Ok(dir), Ok(file)) = (dir.canonicalize(), path.canonicalize()) else {
        return false;
    };
    has_extension(&file) && file.is_file() && file.parent() == Some(dir.as_path())
}

/// Modification time of a file in ms since 1970 (0 if unknown).
fn modified_ms(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

/// The `.odoc` and `.ohoja` files directly in `dir`, last changed first, at most `max`.
/// The file name stands for the title, so no document has to be read.
fn folder_documents(dir: &Path, max: usize) -> Vec<RecentDoc> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut docs: Vec<RecentDoc> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let meta = entry.metadata().ok()?;
            if !meta.is_file() || !has_extension(&path) {
                return None;
            }
            Some(RecentDoc {
                title: path.file_stem()?.to_string_lossy().into_owned(),
                path: path.to_string_lossy().into_owned(),
                opened_ms: modified_ms(&meta),
            })
        })
        .collect();
    docs.sort_by(|a, b| b.opened_ms.cmp(&a.opened_ms).then(a.title.cmp(&b.title)));
    docs.truncate(max);
    docs
}

/// How «Abrir documento…» works on this device.
#[derive(Debug, Serialize)]
pub struct DocFolder {
    /// Computers: the system file dialog opens documents from anywhere.
    pub picker: bool,
    /// Phones: every document of the output folder, last changed first
    /// (`opened_ms` is the time of the last change).
    pub docs: Vec<RecentDoc>,
}

/// Recent documents that still exist, newest first. Also deletes the
/// automatic copies nobody has touched for 90 days.
#[tauri::command]
pub fn odoc_recent(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<RecentDoc>, CommandError> {
    let mut list = load_recent(&state)?;
    list.retain(|r| Path::new(&r.path).is_file());
    if let Ok(data) = app.path().app_data_dir() {
        prune_backups(&data.join(BACKUPS), now_ms(), BACKUP_KEEP_MS);
    }
    Ok(list)
}

/// «Todos mis documentos»: on phones, the documents of the output folder.
#[tauri::command]
pub fn odoc_folder(app: AppHandle, state: State<'_, AppState>) -> Result<DocFolder, CommandError> {
    drop(open_db(&state)?); // refuses while the app is locked
    if cfg!(mobile) {
        Ok(DocFolder {
            picker: false,
            docs: folder_documents(&output_dir(&app, &state)?, MAX_LISTED),
        })
    } else {
        Ok(DocFolder {
            picker: true,
            docs: Vec::new(),
        })
    }
}

/// Removes a document from the recent list (the file is not touched).
#[tauri::command]
pub fn odoc_forget(state: State<'_, AppState>, path: String) -> Result<(), CommandError> {
    let mut list = load_recent(&state)?;
    list.retain(|r| r.path != path);
    store_recent(&state, &list)
}

/// Creates a document file in the output folder, so autosave works from the
/// first keystroke. Returns its recent-list entry (with the path).
#[tauri::command]
pub fn odoc_create(
    app: AppHandle,
    state: State<'_, AppState>,
    content: String,
) -> Result<RecentDoc, CommandError> {
    let header = check(&content)?;
    let dir = output_dir(&app, &state)?;
    let path = create_unique(&dir, &header.title, header.kind, &content)?;
    remember(&state, &path, &header.title)
}

/// Opens the system file picker; `None` if the user closes it.
#[tauri::command(async)]
pub fn odoc_open(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<OdocFile>, CommandError> {
    #[cfg(desktop)]
    {
        use tauri_plugin_dialog::DialogExt;
        let start = output_dir(&app, &state)?;
        let Some(picked) = app
            .dialog()
            .file()
            .set_title("Abrir documento u hoja de cálculo")
            .set_directory(start)
            .add_filter(
                "Documento u hoja de opendocx",
                &Kind::ALL.map(Kind::extension),
            )
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = picked.into_path().map_err(|_| failed("io"))?;
        let content = read_file(&path)?;
        let header = check(&content)?;
        remember(&state, &path, &header.title)?;
        Ok(Some(OdocFile {
            path: path.to_string_lossy().into_owned(),
            content,
        }))
    }
    #[cfg(mobile)]
    {
        let _ = (app, state);
        Err(failed("not_supported"))
    }
}

/// Opens a document of the recent list or of the output folder (the list of
/// «Todos mis documentos»); it then joins the recent list.
#[tauri::command]
pub fn odoc_open_recent(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<OdocFile, CommandError> {
    let path = match known_path(&state, &path) {
        Ok(known) => known,
        Err(_) if in_folder(&output_dir(&app, &state)?, Path::new(&path)) => PathBuf::from(&path),
        Err(e) => return Err(e),
    };
    let content = read_file(&path)?;
    let header = check(&content)?;
    remember(&state, &path, &header.title)?;
    Ok(OdocFile {
        path: path.to_string_lossy().into_owned(),
        content,
    })
}

/// Saves a document or a sheet over its own file (a sheet is never written
/// into a `.odoc` file, nor a document into a `.ohoja` one).
#[tauri::command]
pub fn odoc_save(
    state: State<'_, AppState>,
    path: String,
    content: String,
) -> Result<(), CommandError> {
    let header = check(&content)?;
    let path = known_path(&state, &path)?;
    if Kind::of_path(&path) != Some(header.kind) {
        return Err(failed("odoc_invalid"));
    }
    write_atomic(&path, &content)?;
    // Keeps the title of the recent list in step with the document.
    let mut list = load_recent(&state)?;
    if let Some(entry) = list.iter_mut().find(|r| Path::new(&r.path) == path) {
        if entry.title != header.title {
            entry.title = header.title;
            store_recent(&state, &list)?;
        }
    }
    Ok(())
}

/// Computers: asks for a new file name and saves a copy there; `None` if the
/// user cancels. Phones (no file dialog): saves a copy named after the title
/// in the output folder, next to the other documents.
#[tauri::command(async)]
pub fn odoc_save_as(
    app: AppHandle,
    state: State<'_, AppState>,
    content: String,
) -> Result<Option<RecentDoc>, CommandError> {
    #[cfg(desktop)]
    {
        use tauri_plugin_dialog::DialogExt;
        let header = check(&content)?;
        let kind = header.kind;
        let start = output_dir(&app, &state)?;
        let Some(picked) = app
            .dialog()
            .file()
            .set_title(match kind {
                Kind::Doc => "Guardar documento como",
                Kind::Sheet => "Guardar hoja de cálculo como",
            })
            .set_directory(start)
            .set_file_name(format!(
                "{}.{}",
                file_stem(&header.title, kind),
                kind.extension()
            ))
            .add_filter(kind.label(), &[kind.extension()])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = with_extension(picked.into_path().map_err(|_| failed("io"))?, kind);
        write_atomic(&path, &content)?;
        Ok(Some(remember(&state, &path, &header.title)?))
    }
    #[cfg(mobile)]
    {
        let header = check(&content)?;
        let dir = output_dir(&app, &state)?;
        let path = create_unique(&dir, &header.title, header.kind, &content)?;
        Ok(Some(remember(&state, &path, &header.title)?))
    }
}

/// Folder of the automatic copies, in the app-data folder.
const BACKUPS: &str = "odoc-backups";

/// `<app data>/odoc-backups/<document id>`
fn backup_dir(app: &AppHandle, id: &str) -> Result<PathBuf, CommandError> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|_| failed("io"))?
        .join(BACKUPS)
        .join(id);
    std::fs::create_dir_all(&dir).map_err(|e| {
        eprintln!("opendocx: cannot create {}: {e}", dir.display());
        failed("io")
    })?;
    Ok(dir)
}

/// The backups of a folder, oldest first (zero-padded milliseconds sort like numbers).
fn list_backups(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| has_extension(p) && backup_time(p).is_some())
        .collect();
    files.sort();
    files
}

/// The time in the name of a backup file `<ms>.odoc` (or `<ms>.ohoja`).
fn backup_time(path: &Path) -> Option<u64> {
    let stem = path.file_stem()?.to_str()?;
    if stem.len() == 13 && stem.bytes().all(|b| b.is_ascii_digit()) {
        stem.parse().ok()
    } else {
        None
    }
}

/// Deletes the backups of every document whose newest backup is older than
/// `max_age_ms` (and folders left empty). Only backup files are deleted.
/// Returns how many folders were emptied.
fn prune_backups(root: &Path, at_ms: u64, max_age_ms: u64) -> usize {
    let Ok(entries) = std::fs::read_dir(root) else {
        return 0;
    };
    let mut pruned = 0;
    for entry in entries.filter_map(Result::ok) {
        // Real folders only: a link is never followed.
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let dir = entry.path();
        let backups = list_backups(&dir);
        let newest = backups.last().and_then(|p| backup_time(p));
        if newest.is_some_and(|t| at_ms.saturating_sub(t) <= max_age_ms) {
            continue;
        }
        for old in backups {
            let _ = std::fs::remove_file(old);
        }
        if std::fs::remove_dir(&dir).is_ok() || newest.is_some() {
            pruned += 1;
        }
    }
    pruned
}

/// Writes `<ms>.odoc` (`<ms>.ohoja` for a sheet) in `dir` unless the newest
/// backup is younger than `every_ms`, then deletes the oldest ones beyond
/// `keep`. True if written.
fn write_backup(
    dir: &Path,
    kind: Kind,
    content: &str,
    at_ms: u64,
    every_ms: u64,
    keep: usize,
) -> Result<bool, CommandError> {
    let newest = list_backups(dir).last().and_then(|p| backup_time(p));
    if newest.is_some_and(|t| at_ms.saturating_sub(t) < every_ms) {
        return Ok(false);
    }
    write_atomic(
        &dir.join(format!("{at_ms:013}.{}", kind.extension())),
        content,
    )?;
    let files = list_backups(dir);
    let extra = files.len().saturating_sub(keep);
    for old in files.into_iter().take(extra) {
        let _ = std::fs::remove_file(old);
    }
    Ok(true)
}

/// Keeps a local copy of the document in the app-data folder: at most one
/// every 5 minutes, the last 10. True if a copy was written. `force` skips
/// the 5 minutes (before a copy is brought back, or when a save failed).
#[tauri::command]
pub fn odoc_backup(
    app: AppHandle,
    state: State<'_, AppState>,
    content: String,
    force: bool,
) -> Result<bool, CommandError> {
    drop(open_db(&state)?); // refuses while the app is locked
    let header = check(&content)?;
    write_backup(
        &backup_dir(&app, &header.id)?,
        header.kind,
        &content,
        now_ms(),
        if force { 0 } else { BACKUP_EVERY_MS },
        MAX_BACKUPS,
    )
}

/// The automatic copies of a document, newest first (times in ms).
#[tauri::command]
pub fn odoc_backups(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<u64>, CommandError> {
    drop(open_db(&state)?);
    if !is_safe_id(&id) {
        return Err(failed("odoc_invalid"));
    }
    let mut times: Vec<u64> = list_backups(&backup_dir(&app, &id)?)
        .iter()
        .filter_map(|p| backup_time(p))
        .collect();
    times.reverse();
    Ok(times)
}

/// The JSON text of one automatic copy.
#[tauri::command]
pub fn odoc_read_backup(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    at_ms: u64,
) -> Result<String, CommandError> {
    drop(open_db(&state)?);
    if !is_safe_id(&id) {
        return Err(failed("odoc_invalid"));
    }
    let dir = backup_dir(&app, &id)?;
    // Ids are unique, so the folder holds copies of one kind only.
    let path = Kind::ALL
        .map(|kind| dir.join(format!("{at_ms:013}.{}", kind.extension())))
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| failed("not_found"))?;
    read_file(&path)
}

/// The name written in the header of a class paper ("" if never set).
#[tauri::command]
pub fn odoc_author(state: State<'_, AppState>) -> Result<String, CommandError> {
    Ok(settings::get_local(open_db(&state)?.conn(), AUTHOR_KEY)?.unwrap_or_default())
}

/// Remembers the name for the next class paper.
#[tauri::command]
pub fn odoc_set_author(state: State<'_, AppState>, name: String) -> Result<(), CommandError> {
    let name: String = name.trim().chars().take(120).collect();
    Ok(settings::set_local(
        open_db(&state)?.conn(),
        AUTHOR_KEY,
        &name,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(title: &str) -> String {
        format!(r#"{{"format":"opendocx-odoc","version":1,"id":"abc-123","title":"{title}"}}"#)
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("opendocx-odoc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn checks_the_document_json() {
        assert_eq!(check(&sample("Apuntes")).unwrap().title, "Apuntes");
        assert_eq!(check("no json").err(), Some(failed("odoc_invalid")));
        assert_eq!(check("{}").err(), Some(failed("odoc_invalid")));
        // Another JSON file is not a document.
        assert_eq!(
            check(r#"{"version":1,"id":"a"}"#).err(),
            Some(failed("odoc_invalid"))
        );
        assert_eq!(
            check(r#"{"format":"opendocx-odoc","version":2,"id":"a"}"#).err(),
            Some(failed("odoc_too_new"))
        );
        // An id with path characters would escape the backup folder.
        assert_eq!(
            check(r#"{"format":"opendocx-odoc","version":1,"id":"../x"}"#).err(),
            Some(failed("odoc_invalid"))
        );
    }

    #[test]
    fn names_files_safely_and_never_overwrites() {
        let stem = |title: &str| file_stem(title, Kind::Doc);
        assert_eq!(stem("../../etc/passwd"), "_.._etc_passwd");
        assert_eq!(stem("  "), "Documento");
        assert_eq!(file_stem("  ", Kind::Sheet), "Hoja");
        // Windows device names never become file names.
        assert_eq!(stem("CON"), "CON_");
        assert_eq!(stem("nul.tema 1"), "nul_.tema 1");
        assert_eq!(stem("com1"), "com1_");
        assert_eq!(stem("LPT9 . x"), "LPT9_ . x");
        assert_eq!(stem("Aux "), "Aux_");
        assert_eq!(stem("Contacto"), "Contacto");
        assert_eq!(stem("COM10"), "COM10");
        let dir = temp("create");
        let one = create_unique(&dir, "Apuntes: tema 1", Kind::Doc, &sample("a")).unwrap();
        let two = create_unique(&dir, "Apuntes: tema 1", Kind::Doc, &sample("b")).unwrap();
        assert_eq!(one.file_name().unwrap(), "Apuntes_ tema 1.odoc");
        assert_eq!(two.file_name().unwrap(), "Apuntes_ tema 1 (2).odoc");
        assert!(std::fs::read_to_string(&one).unwrap().contains("\"a\""));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn saves_and_reads_back() {
        let dir = temp("save");
        let path = create_unique(&dir, "Trabajo", Kind::Doc, &sample("Trabajo")).unwrap();
        write_atomic(&path, &sample("Trabajo final")).unwrap();
        let back = read_file(&path).unwrap();
        assert_eq!(check(&back).unwrap().title, "Trabajo final");
        // No temporary file is left behind.
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        // Only `.odoc` files with a document inside are read.
        let other = dir.join("notas.txt");
        std::fs::write(&other, sample("x")).unwrap();
        assert_eq!(read_file(&other).err(), Some(failed("odoc_invalid")));
        let broken = dir.join("roto.odoc");
        std::fs::write(&broken, "{\"format\":\"opendocx-odoc\"").unwrap();
        assert_eq!(read_file(&broken).err(), Some(failed("odoc_invalid")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sheets_live_in_ohoja_files_only() {
        let sheet = r#"{"format":"opendocx-ohoja","version":1,"id":"hoja-1","title":"Gastos"}"#;
        let header = check(sheet).unwrap();
        assert_eq!(
            (header.kind, header.title.as_str()),
            (Kind::Sheet, "Gastos")
        );
        assert_eq!(
            check(r#"{"format":"opendocx-ohoja","version":2,"id":"a"}"#).err(),
            Some(failed("odoc_too_new"))
        );
        let dir = temp("sheet");
        let path = create_unique(&dir, "", Kind::Sheet, sheet).unwrap();
        assert_eq!(path.file_name().unwrap(), "Hoja.ohoja");
        assert_eq!(read_file(&path).unwrap(), sheet);
        // The extension must match what the file holds.
        let wrong = dir.join("Gastos.odoc");
        std::fs::write(&wrong, sheet).unwrap();
        assert_eq!(read_file(&wrong).err(), Some(failed("odoc_invalid")));
        let doc_in_sheet = dir.join("Apuntes.ohoja");
        std::fs::write(&doc_in_sheet, sample("Apuntes")).unwrap();
        assert_eq!(read_file(&doc_in_sheet).err(), Some(failed("odoc_invalid")));
        assert_eq!(
            with_extension(dir.join("Gastos"), Kind::Sheet),
            dir.join("Gastos.ohoja")
        );
        assert_eq!(
            with_extension(dir.join("Gastos.OHOJA"), Kind::Sheet),
            dir.join("Gastos.OHOJA")
        );
        // Phones list documents and sheets together.
        let titles: Vec<String> = folder_documents(&dir, 10)
            .into_iter()
            .map(|d| d.title)
            .collect();
        assert_eq!(titles.len(), 3);
        // Backups of a sheet keep its extension.
        let backups = dir.join("copias");
        std::fs::create_dir(&backups).unwrap();
        write_backup(&backups, Kind::Sheet, sheet, 1_000, 0, 10).unwrap();
        assert!(backups.join("0000000001000.ohoja").is_file());
        assert_eq!(list_backups(&backups).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn keeps_only_the_last_backups() {
        let dir = temp("backup");
        // A copy every minute for 14 minutes, but at most one every 5.
        for minute in 0..14u64 {
            write_backup(
                &dir,
                Kind::Doc,
                &sample("x"),
                minute * 60_000,
                BACKUP_EVERY_MS,
                2,
            )
            .unwrap();
        }
        assert_eq!(list_backups(&dir).len(), 2); // minutes 5 and 10
        for n in 1..=14u64 {
            assert!(write_backup(
                &dir,
                Kind::Doc,
                &sample("x"),
                10_000_000 + n,
                0,
                MAX_BACKUPS
            )
            .unwrap());
        }
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names.len(), 10);
        assert_eq!(names[0], "0000010000005.odoc");
        assert_eq!(
            backup_time(&dir.join("0000010000005.odoc")),
            Some(10_000_005)
        );
        assert_eq!(backup_time(&dir.join("notas.odoc")), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_listed_paths_are_saved_to() {
        let list = vec![RecentDoc {
            path: "/d/Apuntes.odoc".into(),
            title: "Apuntes".into(),
            opened_ms: 1,
        }];
        assert_eq!(
            in_list(&list, "/d/Apuntes.odoc").unwrap(),
            PathBuf::from("/d/Apuntes.odoc")
        );
        // Any other path, even a near one, is refused.
        for other in ["/d/Otro.odoc", "/d/../d/Apuntes.odoc", "/etc/passwd", ""] {
            assert_eq!(in_list(&list, other).err(), Some(failed("not_found")));
        }
    }

    #[test]
    fn lists_the_documents_of_the_folder() {
        let dir = temp("folder");
        let old = dir.join("Tema 1.odoc");
        std::fs::write(&old, sample("Tema 1")).unwrap();
        let file = std::fs::File::options().write(true).open(&old).unwrap();
        file.set_modified(SystemTime::now() - std::time::Duration::from_secs(3600))
            .unwrap();
        std::fs::write(dir.join("Tema 2.odoc"), sample("Tema 2")).unwrap();
        std::fs::write(dir.join("notas.txt"), "x").unwrap();
        std::fs::create_dir(dir.join("carpeta.odoc")).unwrap();
        let docs = folder_documents(&dir, 10);
        let titles: Vec<&str> = docs.iter().map(|d| d.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Tema 2", "Tema 1"],
            "newest first, .odoc files only"
        );
        assert_eq!(folder_documents(&dir, 1).len(), 1);
        // Files listed there may be opened; nothing outside the folder.
        assert!(in_folder(&dir, &old));
        assert!(!in_folder(&dir, &dir.join("notas.txt")));
        assert!(!in_folder(&dir, &dir.join("carpeta.odoc")));
        assert!(!in_folder(&dir, &dir.join("no-existe.odoc")));
        let inner = dir.join("dentro");
        std::fs::create_dir(&inner).unwrap();
        std::fs::write(inner.join("x.odoc"), sample("x")).unwrap();
        assert!(!in_folder(&dir, &inner.join("x.odoc")));
        assert!(in_folder(&dir, &inner.join("..").join("Tema 1.odoc")));
        assert!(!in_folder(&inner, &inner.join("..").join("Tema 1.odoc")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn deletes_backups_untouched_for_90_days() {
        let root = temp("prune");
        let day = 24 * 60 * 60 * 1000;
        let now = 200 * day;
        let fresh = root.join("fresco");
        let stale = root.join("viejo");
        let empty = root.join("vacio");
        for dir in [&fresh, &stale, &empty] {
            std::fs::create_dir(dir).unwrap();
        }
        write_backup(&fresh, Kind::Doc, &sample("a"), now - 100 * day, 0, 10).unwrap();
        write_backup(&fresh, Kind::Doc, &sample("a"), now - 89 * day, 0, 10).unwrap();
        write_backup(&stale, Kind::Doc, &sample("b"), now - 91 * day, 0, 10).unwrap();
        std::fs::write(stale.join("notas.txt"), "no es una copia").unwrap();
        assert_eq!(prune_backups(&root, now, BACKUP_KEEP_MS), 2);
        assert_eq!(list_backups(&fresh).len(), 2, "the newest copy is recent");
        assert!(list_backups(&stale).is_empty());
        assert!(
            stale.join("notas.txt").is_file(),
            "other files are never deleted"
        );
        assert!(!empty.exists());
        assert_eq!(
            prune_backups(&root.join("no-existe"), now, BACKUP_KEEP_MS),
            0
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn recent_list_is_unique_and_bounded() {
        let mut list = Vec::new();
        for n in 0..15 {
            let entry = RecentDoc {
                path: format!("/d/{}.odoc", n % 12),
                title: n.to_string(),
                opened_ms: n,
            };
            push_recent(&mut list, entry);
        }
        assert_eq!(list.len(), MAX_RECENT);
        assert_eq!(list[0].path, "/d/2.odoc");
        assert_eq!(list.iter().filter(|r| r.path == "/d/2.odoc").count(), 1);
    }
}
