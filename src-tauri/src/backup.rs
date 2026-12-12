//! «Copia de seguridad»: encrypted copy files (`crates/sync/src/backup.rs`).
//! The file dialogs run here, in Rust; the web view only sends the password
//! (never stored) and gets the outcome.

use crate::commands::{open_db, AppState, CommandError};
#[cfg(desktop)]
use crate::files::is_google_drive;
use opendocx_core::settings;
use opendocx_sync::backup::{self, BackupError, BackupInfo, MergeReport, RestoreReport};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, State};

/// The copy file picked with «Elegir copia».
#[derive(Default)]
pub struct BackupState {
    file: Mutex<Option<PathBuf>>,
}

impl From<BackupError> for CommandError {
    fn from(error: BackupError) -> Self {
        match error {
            BackupError::Core(error) => error.into(),
            other => CommandError::code(other.code()),
        }
    }
}

/// Where the copy was saved.
#[derive(Debug, Serialize)]
pub struct SavedBackup {
    path: String,
    /// Inside Google Drive: Google keeps the (encrypted) file.
    google_drive: bool,
}

/// When the last copy was made, in milliseconds (None: never).
#[tauri::command]
pub fn last_backup(state: State<'_, AppState>) -> Result<Option<i64>, CommandError> {
    let db = open_db(&state)?;
    Ok(settings::get_local(db.conn(), backup::LAST_BACKUP_KEY)?)
}

/// Refuses short or easy-to-guess copy passwords (REVIEW-phase3 M5), including
/// ones built from the contractor's own details.
fn check_password(state: &State<'_, AppState>, password: &str) -> Result<(), CommandError> {
    if password.chars().count() < backup::MIN_PASSWORD_CHARS {
        return Err(BackupError::PasswordTooShort.into());
    }
    let db = open_db(state)?; // refused while the app is locked
    let issuer = settings::issuer(db.conn())?.unwrap_or_default();
    let personal = [
        issuer.legal_name.as_str(),
        issuer.nif.as_str(),
        issuer.phone.as_str(),
        issuer.email.as_str(),
        issuer.city.as_str(),
    ];
    if opendocx_core::password::is_weak(password, &personal) {
        return Err(CommandError::code("backup_password_weak"));
    }
    Ok(())
}

/// «Exportar copia»: asks where to save it, then writes the encrypted file.
/// `None` if the user closes the dialog.
#[tauri::command(async)]
pub fn export_backup(
    app: AppHandle,
    state: State<'_, AppState>,
    password: String,
) -> Result<Option<SavedBackup>, CommandError> {
    check_password(&state, &password)?;
    save_backup(&app, &state, &password)
}

/// The name proposed in the save dialog.
fn backup_file_name() -> String {
    format!(
        "Copia de opendocx {}.{}",
        opendocx_core::dates::today_local(),
        opendocx_sync::BACKUP_EXTENSION
    )
}

#[cfg(desktop)]
fn save_backup(
    app: &AppHandle,
    state: &AppState,
    password: &str,
) -> Result<Option<SavedBackup>, CommandError> {
    let Some(dest) = pick_destination(app)? else {
        return Ok(None);
    };
    let db = open_db(state)?;
    backup::export(&db, &state.blobs_dir, password, &dest)?;
    Ok(Some(SavedBackup {
        google_drive: is_google_drive(&dest),
        path: dest.to_string_lossy().into_owned(),
    }))
}

#[cfg(desktop)]
fn pick_destination(app: &AppHandle) -> Result<Option<PathBuf>, CommandError> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Guardar la copia de seguridad")
        .set_file_name(backup_file_name())
        .add_filter("Copia de opendocx", &[opendocx_sync::BACKUP_EXTENSION]);
    if let Ok(documents) = app.path().document_dir() {
        dialog = dialog.set_directory(documents);
    }
    match dialog.blocking_save_file() {
        None => Ok(None),
        Some(picked) => {
            let mut path = picked.into_path().map_err(|_| CommandError::code("io"))?;
            if path.extension().and_then(|e| e.to_str()) != Some(opendocx_sync::BACKUP_EXTENSION) {
                let mut name = path.file_name().unwrap_or_default().to_os_string();
                name.push(format!(".{}", opendocx_sync::BACKUP_EXTENSION));
                path.set_file_name(name);
            }
            Ok(Some(path))
        }
    }
}

/// Phone: Android's own «Guardar en» screen (dialog plugin, Storage Access
/// Framework) lets the user pick Descargas, Google Drive, a memory card… It
/// returns a `content://` document, so the copy is written to the app's
/// private cache first and then copied into that document.
#[cfg(mobile)]
fn save_backup(
    app: &AppHandle,
    state: &AppState,
    password: &str,
) -> Result<Option<SavedBackup>, CommandError> {
    use tauri_plugin_dialog::DialogExt;
    use tauri_plugin_fs::{FsExt, OpenOptions};
    let name = backup_file_name();
    let Some(target) = app
        .dialog()
        .file()
        .set_title("Guardar la copia de seguridad")
        .set_file_name(&name)
        .add_filter("Copia de opendocx", &[phone::DOCUMENT_MIME])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let temp = phone::scratch_file(app, "copia-saliente")?;
    let written = (|| -> Result<(), CommandError> {
        let db = open_db(state)?;
        let before: Option<i64> = settings::get_local(db.conn(), backup::LAST_BACKUP_KEY)?;
        backup::export(&db, &state.blobs_dir, password, &temp)?;
        let copied = (|| -> std::io::Result<()> {
            let mut options = OpenOptions::new();
            options.write(true); // "w": the document was just created empty
            let mut out = app.fs().open(target.clone(), options)?;
            std::io::copy(&mut std::fs::File::open(&temp)?, &mut out)?;
            out.sync_all()
        })();
        if copied.is_err() {
            // The copy did not reach the chosen place: keep the reminder.
            settings::set_local(db.conn(), backup::LAST_BACKUP_KEY, &before)?;
            return Err(CommandError::code("io"));
        }
        Ok(())
    })();
    let _ = std::fs::remove_file(&temp);
    written?;
    let (path, google_drive) = phone::document_label(&target.to_string(), &name);
    Ok(Some(SavedBackup { path, google_drive }))
}

/// «Elegir copia»: the file picker; returns the file name (empty if the
/// phone does not tell it), `None` if closed.
#[tauri::command(async)]
pub fn choose_backup_file(
    app: AppHandle,
    state: State<'_, AppState>,
    picked: State<'_, BackupState>,
) -> Result<Option<String>, CommandError> {
    drop(open_db(&state)?);
    let Some((path, name)) = pick_source(&app)? else {
        return Ok(None);
    };
    *picked
        .file
        .lock()
        .map_err(|_| CommandError::code("internal"))? = Some(path);
    Ok(Some(name))
}

#[cfg(desktop)]
fn pick_source(app: &AppHandle) -> Result<Option<(PathBuf, String)>, CommandError> {
    use tauri_plugin_dialog::DialogExt;
    match app
        .dialog()
        .file()
        .set_title("Elegir una copia de seguridad")
        .add_filter("Copia de opendocx", &[opendocx_sync::BACKUP_EXTENSION])
        .blocking_pick_file()
    {
        None => Ok(None),
        Some(picked) => {
            let path = picked.into_path().map_err(|_| CommandError::code("io"))?;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            Ok(Some((path, name)))
        }
    }
}

/// Phone: the picked `content://` document is copied into the app's private
/// cache (size-limited), and the copy is opened from there.
#[cfg(mobile)]
fn pick_source(app: &AppHandle) -> Result<Option<(PathBuf, String)>, CommandError> {
    use tauri_plugin_dialog::DialogExt;
    use tauri_plugin_fs::{FsExt, OpenOptions};
    // No filter: Android knows no MIME type for our extension.
    let Some(picked) = app
        .dialog()
        .file()
        .set_title("Elegir una copia de seguridad")
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let mut options = OpenOptions::new();
    options.read(true);
    let source = app
        .fs()
        .open(picked.clone(), options)
        .map_err(|_| CommandError::code("io"))?;
    let temp = phone::scratch_file(app, "copia-elegida")?;
    phone::copy_limited(source, &temp, backup::MAX_FILE)?;
    let (name, _) = phone::document_label(&picked.to_string(), "");
    Ok(Some((temp, name)))
}

/// After «Fusionar» or «Restaurar»: the chosen copy is forgotten. On the
/// phone it is a copy in the app's cache, which is deleted.
fn forget_chosen(picked: &BackupState) {
    let taken = picked.file.lock().ok().and_then(|mut file| file.take());
    #[cfg(mobile)]
    if let Some(path) = taken {
        let _ = std::fs::remove_file(path);
    }
    #[cfg(not(mobile))]
    drop(taken);
}

fn chosen(picked: &BackupState) -> Result<PathBuf, CommandError> {
    picked
        .file
        .lock()
        .map_err(|_| CommandError::code("internal"))?
        .clone()
        .ok_or_else(|| CommandError::code("io"))
}

/// Opens the chosen copy with the password and shows its summary.
#[tauri::command(async)]
pub fn inspect_backup(
    state: State<'_, AppState>,
    picked: State<'_, BackupState>,
    password: String,
) -> Result<BackupInfo, CommandError> {
    let file = chosen(&picked)?;
    let db = open_db(&state)?;
    Ok(backup::inspect(&db, &file, &password)?)
}

/// «Fusionar»: adds what the copy has and this device does not.
#[tauri::command(async)]
pub fn merge_backup(
    state: State<'_, AppState>,
    picked: State<'_, BackupState>,
    sync: State<'_, crate::sync::SyncRuntime>,
    password: String,
) -> Result<MergeReport, CommandError> {
    let file = chosen(&picked)?;
    let _paused = sync.pause();
    let mut db = open_db(&state)?;
    let report = backup::merge(&mut db, &state.blobs_dir, &file, &password)?;
    forget_chosen(&picked);
    Ok(report)
}

/// «Restaurar»: replaces this device's data with the copy (a snapshot of the
/// current data is kept). The device gets a new identity and no talonario.
#[tauri::command(async)]
pub fn restore_backup(
    state: State<'_, AppState>,
    picked: State<'_, BackupState>,
    sync: State<'_, crate::sync::SyncRuntime>,
    password: String,
) -> Result<RestoreReport, CommandError> {
    let file = chosen(&picked)?;
    // No sync session may touch the database while its file is replaced.
    let _paused = sync.pause();
    let mut db = open_db(&state)?;
    let report = backup::restore(&mut db, &state.blobs_dir, &file, &password, None)?;
    forget_chosen(&picked);
    Ok(report)
}

/// Phone helpers for `content://` documents. Pure parts are compiled for the
/// desktop tests too.
#[cfg(any(mobile, test))]
mod phone {
    use super::*;
    use std::io::Read;
    use std::path::Path;

    /// MIME type sent to Android's save screen: our extension has none, and
    /// with this type the file keeps exactly the proposed name.
    #[cfg_attr(test, allow(dead_code))]
    pub const DOCUMENT_MIME: &str = "application/octet-stream";

    /// A file in the app's private cache folder (never shared, never backed up).
    #[cfg(mobile)]
    pub fn scratch_file(app: &AppHandle, stem: &str) -> Result<PathBuf, CommandError> {
        use tauri::Manager;
        let dir = app
            .path()
            .app_cache_dir()
            .map_err(|_| CommandError::code("io"))?;
        std::fs::create_dir_all(&dir).map_err(|_| CommandError::code("io"))?;
        Ok(dir.join(format!("{stem}.{}", opendocx_sync::BACKUP_EXTENSION)))
    }

    /// Copies at most `limit` bytes into `dest`; a larger source is refused
    /// (and nothing is left behind) instead of filling the phone.
    pub fn copy_limited(source: impl Read, dest: &Path, limit: u64) -> Result<(), CommandError> {
        let copied = (|| -> std::io::Result<u64> {
            let mut out = std::fs::File::create(dest)?;
            let n = std::io::copy(&mut source.take(limit + 1), &mut out)?;
            out.sync_all()?;
            Ok(n)
        })();
        match copied {
            Ok(n) if n <= limit => Ok(()),
            Ok(_) => {
                let _ = std::fs::remove_file(dest);
                Err(BackupError::TooLarge.into())
            }
            Err(_) => {
                let _ = std::fs::remove_file(dest);
                Err(CommandError::code("io"))
            }
        }
    }

    /// What to show for a `content://` document: its folder and name when the
    /// URI carries them (phone storage: `primary:Download/…`), else
    /// `fallback`; and whether it lives in Google Drive.
    pub fn document_label(uri: &str, fallback: &str) -> (String, bool) {
        let rest = uri.strip_prefix("content://").unwrap_or_default();
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        let google_drive = authority.starts_with("com.google.android.apps.docs");
        let id = path.rsplit('/').next().unwrap_or_default();
        let id = percent_encoding::percent_decode_str(id).decode_utf8_lossy();
        let shown = id.split_once(':').map_or(id.as_ref(), |(_, rest)| rest);
        let ext = format!(".{}", opendocx_sync::BACKUP_EXTENSION);
        let label = if shown.len() > ext.len() && shown.ends_with(&ext) {
            shown.to_owned()
        } else {
            fallback.to_owned()
        };
        (label, google_drive)
    }
}

#[cfg(test)]
mod tests {
    use super::phone::{copy_limited, document_label};

    #[test]
    fn phone_storage_shows_folder_and_name() {
        let uri = "content://com.android.externalstorage.documents/document/\
                   primary%3ADownload%2FCopia%20de%20opendocx%202026-12-11.opendocx-backup";
        assert_eq!(
            document_label(uri, "x"),
            (
                "Download/Copia de opendocx 2026-12-11.opendocx-backup".to_owned(),
                false
            )
        );
    }

    #[test]
    fn opaque_documents_fall_back_and_drive_is_detected() {
        let drive = "content://com.google.android.apps.docs.storage/document/acc%3D1%3Bdoc%3Dencoded%3Dinventado";
        assert_eq!(
            document_label(drive, "Copia.opendocx-backup"),
            ("Copia.opendocx-backup".to_owned(), true)
        );
        let downloads = "content://com.android.providers.downloads.documents/document/msf%3A1234";
        assert_eq!(document_label(downloads, ""), (String::new(), false));
        assert_eq!(document_label("not a uri", "f"), ("f".to_owned(), false));
    }

    #[test]
    fn copies_small_files_and_refuses_large_ones() {
        let dir = std::env::temp_dir().join(format!("opendocx-copy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dest = dir.join("copia.opendocx-backup");
        copy_limited(&b"cifrado inventado"[..], &dest, 64).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"cifrado inventado");
        let error = copy_limited(&[0u8; 65][..], &dest, 64).unwrap_err();
        assert_eq!(
            serde_json::to_value(&error).unwrap()["code"],
            "backup_too_large"
        );
        assert!(!dest.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
