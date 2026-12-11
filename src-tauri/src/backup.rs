//! «Copia de seguridad»: encrypted copy files (`crates/sync/src/backup.rs`).
//! The file dialogs run here, in Rust; the web view only sends the password
//! (never stored) and gets the outcome.

use crate::commands::{open_db, AppState, CommandError};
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

fn check_password(password: &str) -> Result<(), CommandError> {
    if password.chars().count() < backup::MIN_PASSWORD_CHARS {
        return Err(BackupError::PasswordTooShort.into());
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
    check_password(&password)?;
    drop(open_db(&state)?); // refused while the app is locked
    let Some(dest) = pick_destination(&app)? else {
        return Ok(None);
    };
    let db = open_db(&state)?;
    backup::export(&db, &state.blobs_dir, &password, &dest)?;
    Ok(Some(SavedBackup {
        google_drive: is_google_drive(&dest),
        path: dest.to_string_lossy().into_owned(),
    }))
}

#[cfg(desktop)]
fn pick_destination(app: &AppHandle) -> Result<Option<PathBuf>, CommandError> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;
    let name = format!(
        "Copia de opendocx {}.{}",
        opendocx_core::dates::today_local(),
        opendocx_sync::BACKUP_EXTENSION
    );
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Guardar la copia de seguridad")
        .set_file_name(name)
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

#[cfg(mobile)]
fn pick_destination(_app: &AppHandle) -> Result<Option<PathBuf>, CommandError> {
    Err(CommandError::code("not_supported")) // «Compartir» comes with task 3.13
}

/// «Elegir copia»: the file picker; returns the file name, `None` if closed.
#[tauri::command(async)]
pub fn choose_backup_file(
    app: AppHandle,
    state: State<'_, AppState>,
    picked: State<'_, BackupState>,
) -> Result<Option<String>, CommandError> {
    drop(open_db(&state)?);
    let Some(path) = pick_source(&app)? else {
        return Ok(None);
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    *picked
        .file
        .lock()
        .map_err(|_| CommandError::code("internal"))? = Some(path);
    Ok(Some(name))
}

#[cfg(desktop)]
fn pick_source(app: &AppHandle) -> Result<Option<PathBuf>, CommandError> {
    use tauri_plugin_dialog::DialogExt;
    match app
        .dialog()
        .file()
        .set_title("Elegir una copia de seguridad")
        .add_filter("Copia de opendocx", &[opendocx_sync::BACKUP_EXTENSION])
        .blocking_pick_file()
    {
        None => Ok(None),
        Some(picked) => Ok(Some(
            picked.into_path().map_err(|_| CommandError::code("io"))?,
        )),
    }
}

#[cfg(mobile)]
fn pick_source(_app: &AppHandle) -> Result<Option<PathBuf>, CommandError> {
    Err(CommandError::code("not_supported"))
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
    Ok(backup::merge(&mut db, &state.blobs_dir, &file, &password)?)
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
    Ok(backup::restore(
        &mut db,
        &state.blobs_dir,
        &file,
        &password,
        None,
    )?)
}
