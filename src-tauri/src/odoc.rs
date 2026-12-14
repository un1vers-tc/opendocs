//! `.odoc` documents of the editor ("Word y Excel"): open, save, recent list
//! and local backups. The file is JSON written by the UI (src/features/editor/odoc.ts);
//! here we only check that it is sane before it touches the disk.
//!
//! The web view never names a path to write: it may only save to a path that
//! is in the recent list, and paths enter that list only through the system
//! file dialog or by being created in the output folder.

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
/// Backups kept per document.
const MAX_BACKUPS: usize = 10;
/// Largest document accepted (images are embedded in it).
const MAX_BYTES: u64 = 50 * 1024 * 1024;
const EXTENSION: &str = "odoc";
/// Highest `version` this build can read.
const MAX_VERSION: u64 = 1;
/// Value of the `format` field of every `.odoc` file.
const FORMAT: &str = "opendocx-odoc";
/// A new backup is written at most this often while the user keeps typing.
const BACKUP_EVERY_MS: u64 = 5 * 60 * 1000;
/// Local setting with the name written in the header of a class paper.
const AUTHOR_KEY: &str = "author_name";

fn failed(code: &str) -> CommandError {
    CommandError::code(code)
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

/// What the commands need to know about a document's JSON.
struct Header {
    id: String,
    title: String,
}

/// Checks that `content` is a `.odoc` JSON (object, known version, safe id).
fn check(content: &str) -> Result<Header, CommandError> {
    if content.len() as u64 > MAX_BYTES {
        return Err(failed("odoc_too_big"));
    }
    let value: serde_json::Value =
        serde_json::from_str(content).map_err(|_| failed("odoc_invalid"))?;
    if value.get("format").and_then(|v| v.as_str()) != Some(FORMAT) {
        return Err(failed("odoc_invalid"));
    }
    let version = value
        .get("version")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| failed("odoc_invalid"))?;
    if version > MAX_VERSION {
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
        id: id.to_owned(),
        title,
    })
}

/// Ids become folder names: letters, digits and hyphens only.
fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// A file name from a title: no path separators or reserved characters.
fn file_stem(title: &str) -> String {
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
        "Documento".to_owned()
    } else {
        cleaned
    }
}

fn has_extension(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// Writes through a temporary file so a crash never leaves half a document.
fn write_atomic(path: &Path, content: &str) -> Result<(), CommandError> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, content).map_err(|e| {
        eprintln!("opendocx: cannot write {}: {e}", tmp.display());
        failed("io")
    })?;
    std::fs::rename(&tmp, path).map_err(|e| {
        eprintln!("opendocx: cannot replace {}: {e}", path.display());
        let _ = std::fs::remove_file(&tmp);
        failed("io")
    })
}

fn read_file(path: &Path) -> Result<String, CommandError> {
    if !has_extension(path) {
        return Err(failed("odoc_invalid"));
    }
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
    check(&content)?;
    Ok(content)
}

/// Creates a new file `<dir>/<title>.odoc` (adding " (2)", " (3)"… if it
/// exists) without overwriting anything.
fn create_unique(dir: &Path, title: &str, content: &str) -> Result<PathBuf, CommandError> {
    use std::io::Write;
    let stem = file_stem(title);
    for n in 1..1000 {
        let name = if n == 1 {
            format!("{stem}.{EXTENSION}")
        } else {
            format!("{stem} ({n}).{EXTENSION}")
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

/// A path the UI may open or save: it must be in the recent list.
fn known_path(state: &AppState, path: &str) -> Result<PathBuf, CommandError> {
    if load_recent(state)?.iter().any(|r| r.path == path) {
        Ok(PathBuf::from(path))
    } else {
        Err(failed("not_found"))
    }
}

/// Recent documents that still exist, newest first.
#[tauri::command]
pub fn odoc_recent(state: State<'_, AppState>) -> Result<Vec<RecentDoc>, CommandError> {
    let mut list = load_recent(&state)?;
    list.retain(|r| Path::new(&r.path).is_file());
    Ok(list)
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
    let path = create_unique(&dir, &header.title, &content)?;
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
            .set_title("Abrir documento")
            .set_directory(start)
            .add_filter("Documento de opendocx", &[EXTENSION])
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

/// Opens a document of the recent list.
#[tauri::command]
pub fn odoc_open_recent(
    state: State<'_, AppState>,
    path: String,
) -> Result<OdocFile, CommandError> {
    let path = known_path(&state, &path)?;
    let content = read_file(&path)?;
    let header = check(&content)?;
    remember(&state, &path, &header.title)?;
    Ok(OdocFile {
        path: path.to_string_lossy().into_owned(),
        content,
    })
}

/// Saves a document over its own file.
#[tauri::command]
pub fn odoc_save(
    state: State<'_, AppState>,
    path: String,
    content: String,
) -> Result<(), CommandError> {
    let header = check(&content)?;
    let path = known_path(&state, &path)?;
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

/// Asks for a new file name and saves a copy there; `None` if the user cancels.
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
        let start = output_dir(&app, &state)?;
        let Some(picked) = app
            .dialog()
            .file()
            .set_title("Guardar documento como")
            .set_directory(start)
            .set_file_name(format!("{}.{EXTENSION}", file_stem(&header.title)))
            .add_filter("Documento de opendocx", &[EXTENSION])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let mut path = picked.into_path().map_err(|_| failed("io"))?;
        if !has_extension(&path) {
            let mut name = path.clone().into_os_string();
            name.push(format!(".{EXTENSION}"));
            path = PathBuf::from(name);
        }
        write_atomic(&path, &content)?;
        Ok(Some(remember(&state, &path, &header.title)?))
    }
    #[cfg(mobile)]
    {
        let _ = (app, state, content);
        Err(failed("not_supported"))
    }
}

/// `<app data>/odoc-backups/<document id>`
fn backup_dir(app: &AppHandle, id: &str) -> Result<PathBuf, CommandError> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|_| failed("io"))?
        .join("odoc-backups")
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

/// The time in the name of a backup file `<ms>.odoc`.
fn backup_time(path: &Path) -> Option<u64> {
    let stem = path.file_stem()?.to_str()?;
    if stem.len() == 13 && stem.bytes().all(|b| b.is_ascii_digit()) {
        stem.parse().ok()
    } else {
        None
    }
}

/// Writes `<ms>.odoc` in `dir` unless the newest backup is younger than
/// `every_ms`, then deletes the oldest ones beyond `keep`. True if written.
fn write_backup(
    dir: &Path,
    content: &str,
    at_ms: u64,
    every_ms: u64,
    keep: usize,
) -> Result<bool, CommandError> {
    let newest = list_backups(dir).last().and_then(|p| backup_time(p));
    if newest.is_some_and(|t| at_ms.saturating_sub(t) < every_ms) {
        return Ok(false);
    }
    write_atomic(&dir.join(format!("{at_ms:013}.{EXTENSION}")), content)?;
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
    let path = backup_dir(&app, &id)?.join(format!("{at_ms:013}.{EXTENSION}"));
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
        assert_eq!(file_stem("../../etc/passwd"), "_.._etc_passwd");
        assert_eq!(file_stem("  "), "Documento");
        let dir = temp("create");
        let one = create_unique(&dir, "Apuntes: tema 1", &sample("a")).unwrap();
        let two = create_unique(&dir, "Apuntes: tema 1", &sample("b")).unwrap();
        assert_eq!(one.file_name().unwrap(), "Apuntes_ tema 1.odoc");
        assert_eq!(two.file_name().unwrap(), "Apuntes_ tema 1 (2).odoc");
        assert!(std::fs::read_to_string(&one).unwrap().contains("\"a\""));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn saves_and_reads_back() {
        let dir = temp("save");
        let path = create_unique(&dir, "Trabajo", &sample("Trabajo")).unwrap();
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
    fn keeps_only_the_last_backups() {
        let dir = temp("backup");
        // A copy every minute for 14 minutes, but at most one every 5.
        for minute in 0..14u64 {
            write_backup(&dir, &sample("x"), minute * 60_000, BACKUP_EVERY_MS, 2).unwrap();
        }
        assert_eq!(list_backups(&dir).len(), 2); // minutes 5 and 10
        for n in 1..=14u64 {
            assert!(write_backup(&dir, &sample("x"), 10_000_000 + n, 0, MAX_BACKUPS).unwrap());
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
