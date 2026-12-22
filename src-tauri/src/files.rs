//! Files written for the user: exported PDF, .docx and the quarterly .xlsx. They go to the
//! output folder chosen in Ajustes, or to "Documentos/opendocx" by default.

use crate::commands::{open_db, AppState, CommandError};
use crate::saved;
use opendocx_core::error::Error as CoreError;
use opendocx_core::model::{DocStatus, Document, DocumentFilter};
use opendocx_core::{blobs, documents, privacy, settings, templates};
use opendocx_export::document_xlsx::document_xlsx;
use opendocx_export::pdf::{document_pdf, PdfExtras};
use opendocx_export::xlsx;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

/// Local (per-device) setting with the output folder.
pub const OUTPUT_DIR_KEY: &str = "output_dir";
/// Folder names used by Google Drive for desktop and Backup and Sync.
const DRIVE_NAMES: [&str; 4] = ["Mi unidad", "My Drive", "Google Drive", "GoogleDrive"];

fn failed(code: &str) -> CommandError {
    CommandError::code(code)
}

/// Where Google Drive for desktop may keep "Mi unidad", most likely first.
fn drive_candidates(home: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if cfg!(windows) {
        for letter in 'D'..='Z' {
            for name in &DRIVE_NAMES[..2] {
                out.push(PathBuf::from(format!("{letter}:\\{name}")));
            }
        }
    }
    if let Some(home) = home {
        for sub in [
            "Google Drive/Mi unidad",
            "Google Drive/My Drive",
            "Google Drive",
            "GoogleDrive",
        ] {
            out.push(home.join(sub));
        }
    }
    out
}

/// True when the folder is inside a Google Drive folder (so Google keeps a copy).
pub fn is_google_drive(path: &Path) -> bool {
    path.components().any(|part| {
        let part = part.as_os_str().to_string_lossy();
        DRIVE_NAMES
            .iter()
            .any(|name| part.eq_ignore_ascii_case(name))
    })
}

/// The proposed folder: "opendocx" inside Google Drive if it is on this
/// computer (docs/SPEC.md "Saving"), else "Documentos/opendocx".
fn proposed_dir(app: &AppHandle) -> Result<PathBuf, CommandError> {
    let home = app.path().home_dir().ok();
    if let Some(drive) = drive_candidates(home.as_deref())
        .into_iter()
        .find(|dir| dir.is_dir())
    {
        return Ok(drive.join("opendocx"));
    }
    if let Ok(documents) = app.path().document_dir() {
        return Ok(documents.join("opendocx"));
    }
    // Linux without XDG user folders configured: no "Documents" is known.
    home.as_deref()
        .map(documents_fallback)
        .ok_or_else(|| failed("io"))
}

/// "Documentos" or "Documents" in the home folder if one exists, else the
/// home folder itself; always with an `opendocx` folder inside.
fn documents_fallback(home: &Path) -> PathBuf {
    ["Documentos", "Documents"]
        .iter()
        .map(|name| home.join(name))
        .find(|dir| dir.is_dir())
        .unwrap_or_else(|| home.to_path_buf())
        .join("opendocx")
}

/// The output folder and whether the user chose it.
fn current_dir(app: &AppHandle, state: &AppState) -> Result<(PathBuf, bool), CommandError> {
    let chosen: Option<String> = settings::get_local(open_db(state)?.conn(), OUTPUT_DIR_KEY)?;
    match chosen.filter(|d| !d.trim().is_empty()) {
        Some(dir) => Ok((PathBuf::from(dir), true)),
        None => Ok((proposed_dir(app)?, false)),
    }
}

/// The folder where exported files are saved (created if missing).
pub fn output_dir(app: &AppHandle, state: &AppState) -> Result<PathBuf, CommandError> {
    let (dir, _) = current_dir(app, state)?;
    std::fs::create_dir_all(&dir).map_err(|e| {
        eprintln!("opendocx: cannot create {}: {e}", dir.display());
        failed("io")
    })?;
    Ok(dir)
}

/// What Ajustes shows about the output folder.
#[derive(Debug, Serialize)]
pub struct OutputFolder {
    path: String,
    /// The user chose it (otherwise it is the proposed one).
    chosen: bool,
    google_drive: bool,
}

fn describe(app: &AppHandle, state: &AppState) -> Result<OutputFolder, CommandError> {
    let (dir, chosen) = current_dir(app, state)?;
    Ok(OutputFolder {
        google_drive: is_google_drive(&dir),
        path: dir.to_string_lossy().into_owned(),
        chosen,
    })
}

#[tauri::command]
pub fn output_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<OutputFolder, CommandError> {
    describe(&app, &state)
}

/// Opens the system folder picker; `None` if the user closes it.
#[tauri::command(async)]
pub fn choose_output_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<OutputFolder>, CommandError> {
    #[cfg(desktop)]
    {
        use tauri_plugin_dialog::DialogExt;
        let (start, _) = current_dir(&app, &state)?;
        let mut dialog = app.dialog().file().set_title("Carpeta de los documentos");
        if let Some(existing) = start.ancestors().find(|dir| dir.is_dir()) {
            dialog = dialog.set_directory(existing);
        }
        let Some(picked) = dialog.blocking_pick_folder() else {
            return Ok(None);
        };
        let dir = picked.into_path().map_err(|_| failed("io"))?;
        settings::set_local(
            open_db(&state)?.conn(),
            OUTPUT_DIR_KEY,
            &dir.to_string_lossy().into_owned(),
        )?;
        Ok(Some(describe(&app, &state)?))
    }
    #[cfg(mobile)]
    {
        let _ = (app, state);
        Err(failed("not_supported"))
    }
}

/// Goes back to the proposed folder.
#[tauri::command]
pub fn reset_output_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<OutputFolder, CommandError> {
    settings::set_local(open_db(&state)?.conn(), OUTPUT_DIR_KEY, &String::new())?;
    describe(&app, &state)
}

/// Shows the output folder in the system file manager.
#[tauri::command]
pub fn open_output_folder(app: AppHandle, state: State<'_, AppState>) -> Result<(), CommandError> {
    let dir = output_dir(&app, &state)?;
    app.opener()
        .open_path(dir.to_string_lossy(), None::<&str>)
        .map_err(|e| {
            eprintln!("opendocx: cannot open {}: {e}", dir.display());
            failed("io")
        })
}

/// A document and what goes with it on paper: footer, logo and style. With
/// `with_template`, the colour and font of the user's Word template.
fn printable(
    state: &AppState,
    id: &str,
    with_template: bool,
) -> Result<(Document, PdfExtras), CommandError> {
    let (doc, footer, style) = {
        let db = open_db(state)?;
        let mut doc = documents::get(db.conn(), id)?;
        // Drafts have no frozen issuer yet: show the current details.
        if doc.issuer.is_none() {
            doc.issuer = settings::issuer(db.conn())?;
        }
        // Issued documents print the footer frozen with them.
        let footer = match doc.footer_text.clone() {
            Some(frozen) => frozen,
            None => settings::invoice(db.conn())?.footer_note,
        };
        let mut style = settings::style(db.conn())?;
        if with_template {
            let template =
                templates::default_docx(db.conn())?.ok_or(CoreError::NotFound("template"))?;
            style = template.style.over(&style);
        }
        (doc, footer, style)
    };
    let logo = doc
        .issuer
        .as_ref()
        .and_then(|issuer| issuer.logo_blob.as_deref())
        .and_then(|hash| match blobs::read(&state.blobs_dir, hash) {
            Ok(bytes) => Some(bytes),
            Err(e) => {
                eprintln!("opendocx: logo {hash} not readable: {e}");
                None
            }
        });
    let extras = PdfExtras {
        footer,
        logo,
        style,
    };
    Ok((doc, extras))
}

/// Saves the document as an Excel file with its formulas («Factura 2026-001 -
/// Cliente.xlsx») in the output folder and returns the file path.
#[tauri::command]
pub fn export_xlsx(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<String, CommandError> {
    let (doc, extras) = printable(&state, &id, false)?;
    let bytes = document_xlsx(&doc, &extras).map_err(|e| {
        eprintln!("opendocx: {e}");
        failed("export_failed")
    })?;
    let path = output_dir(&app, &state)?.join(opendocx_export::file_name(&doc, "xlsx"));
    std::fs::write(&path, bytes).map_err(|e| {
        eprintln!("opendocx: cannot write {}: {e}", path.display());
        failed("io")
    })?;
    Ok(saved::remember(&state, &path))
}

/// Saves the document as PDF in the output folder and returns the file path.
/// With `with_template`, the layout takes the colour and font of the user's
/// Word template («… (mi plantilla).pdf»); the exact Word layout is the .docx.
#[tauri::command]
pub fn export_pdf(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    with_template: Option<bool>,
) -> Result<String, CommandError> {
    let with_template = with_template == Some(true);
    let (doc, extras) = printable(&state, &id, with_template)?;
    let bytes = document_pdf(&doc, &extras).map_err(|e| {
        eprintln!("opendocx: {e}");
        failed("export_failed")
    })?;
    let mut name = opendocx_export::file_name(&doc, "pdf");
    if with_template {
        // Kept apart from «Guardar PDF», so neither file replaces the other.
        name = format!("{} (mi plantilla).pdf", name.trim_end_matches(".pdf"));
    }
    let path = output_dir(&app, &state)?.join(name);
    std::fs::write(&path, bytes).map_err(|e| {
        eprintln!("opendocx: cannot write {}: {e}", path.display());
        failed("io")
    })?;
    Ok(saved::remember(&state, &path))
}

/// Saves the quarterly report of issued invoices («Facturas T1 2026.xlsx»)
/// in the output folder and returns the file path. Archived invoices count:
/// archiving only hides them from the list.
#[tauri::command]
pub fn export_quarter(
    app: AppHandle,
    state: State<'_, AppState>,
    year: i32,
    quarter: u8,
) -> Result<String, CommandError> {
    if !(1..=4).contains(&quarter) || !(2000..=2999).contains(&year) {
        return Err(failed("invalid"));
    }
    let docs = {
        let db = open_db(&state)?;
        let filter = DocumentFilter {
            status: Some(DocStatus::Emitida),
            include_archived: true,
            ..DocumentFilter::default()
        };
        documents::list(db.conn(), &filter)?
            .into_iter()
            .filter(|row| row.kind.is_fiscal())
            .filter(|row| {
                row.issue_date
                    .as_deref()
                    .is_some_and(|date| xlsx::in_quarter(date, year, quarter))
            })
            .map(|row| documents::get(db.conn(), &row.id))
            .collect::<Result<Vec<_>, _>>()?
    };
    let bytes = xlsx::quarter_report(&docs, year, quarter).map_err(|e| {
        eprintln!("opendocx: {e}");
        failed("export_failed")
    })?;
    let path = output_dir(&app, &state)?.join(xlsx::quarter_file_name(year, quarter));
    std::fs::write(&path, bytes).map_err(|e| {
        eprintln!("opendocx: cannot write {}: {e}", path.display());
        failed("io")
    })?;
    Ok(saved::remember(&state, &path))
}

/// Largest .docx accepted from the UI (a document with a logo is far smaller).
const MAX_DOCX_BYTES: usize = 20 * 1024 * 1024;

/// Saves a .docx built by the UI (src/lib/export/docx.ts) for document `id`
/// in the output folder and returns the file path. The file name comes from
/// the stored document, never from the UI.
#[tauri::command]
pub fn export_docx(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    bytes: Vec<u8>,
    with_template: Option<bool>,
) -> Result<String, CommandError> {
    if bytes.len() > MAX_DOCX_BYTES || !bytes.starts_with(b"PK\x03\x04") {
        return Err(failed("export_failed"));
    }
    let doc = {
        let db = open_db(&state)?;
        documents::get(db.conn(), &id)?
    };
    let mut name = opendocx_export::file_name(&doc, "docx");
    if with_template == Some(true) {
        // Kept apart from «Guardar Word», so neither file replaces the other.
        name = format!("{} (mi plantilla).docx", name.trim_end_matches(".docx"));
    }
    let path = output_dir(&app, &state)?.join(name);
    std::fs::write(&path, bytes).map_err(|e| {
        eprintln!("opendocx: cannot write {}: {e}", path.display());
        failed("io")
    })?;
    Ok(saved::remember(&state, &path))
}

/// Folder picked for the full data export.
#[derive(Debug, Serialize)]
pub struct ExportFolder {
    path: String,
    /// Google Drive keeps a copy of it: the UI asks first.
    google_drive: bool,
}

/// Asks where «Exportar todos mis datos» goes, starting in Documents (never in
/// Google Drive); `None` if the user closes the picker. On phones the output
/// folder is used.
#[tauri::command(async)]
pub fn choose_export_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ExportFolder>, CommandError> {
    drop(open_db(&state)?); // refused while the app is locked
    #[cfg(desktop)]
    let dir = {
        use tauri_plugin_dialog::DialogExt;
        let start = app.path().document_dir().ok().or_else(|| {
            app.path()
                .home_dir()
                .ok()
                .and_then(|home| documents_fallback(&home).parent().map(Path::to_path_buf))
        });
        let mut dialog = app
            .dialog()
            .file()
            .set_title("Dónde guardar todos tus datos");
        if let Some(start) = start.filter(|dir| dir.is_dir()) {
            dialog = dialog.set_directory(start);
        }
        let Some(picked) = dialog.blocking_pick_folder() else {
            return Ok(None);
        };
        picked.into_path().map_err(|_| failed("io"))?
    };
    #[cfg(mobile)]
    let dir = output_dir(&app, &state)?;
    let folder = ExportFolder {
        path: dir.to_string_lossy().into_owned(),
        google_drive: is_google_drive(&dir),
    };
    *state.export_dir.lock().map_err(|_| failed("internal"))? = Some(dir);
    Ok(Some(folder))
}

/// Saves all the data as JSON plus the logo in a new folder inside the folder
/// picked with [`choose_export_folder`] and returns its path. On phones it is
/// one .zip instead, so that it can be sent or copied out of the app's private
/// folder. Nothing is encrypted: the UI warns about it first.
#[tauri::command]
pub fn export_all_data(app: AppHandle, state: State<'_, AppState>) -> Result<String, CommandError> {
    let base = state
        .export_dir
        .lock()
        .map_err(|_| failed("internal"))?
        .take()
        .ok_or_else(|| failed("io"))?;
    let name = format!("opendocx-datos-{}", opendocx_core::dates::today_local());
    let extension = if cfg!(mobile) { ".zip" } else { "" };
    let target = std::iter::once(base.join(format!("{name}{extension}")))
        .chain((2..100).map(|n| base.join(format!("{name}-{n}{extension}"))))
        .find(|path| !path.exists())
        .ok_or_else(|| failed("io"))?;
    let db = open_db(&state)?;
    #[cfg(desktop)]
    {
        let _ = app;
        privacy::export_all(db.conn(), &state.blobs_dir, &target)?;
        Ok(target.to_string_lossy().into_owned())
    }
    #[cfg(mobile)]
    {
        let work = app
            .path()
            .app_cache_dir()
            .map_err(|_| failed("io"))?
            .join(format!("export-{}", opendocx_core::db::new_id()));
        let done = privacy::export_all(db.conn(), &state.blobs_dir, &work)
            .map_err(CommandError::from)
            .and_then(|_| {
                saved::zip_folder(&work, &target).map_err(|e| {
                    eprintln!("opendocx: cannot write {}: {e}", target.display());
                    failed("io")
                })
            });
        // The work copy is plain text: never leave it behind.
        let _ = std::fs::remove_dir_all(&work);
        if done.is_err() {
            let _ = std::fs::remove_file(&target);
        }
        done.map(|()| saved::remember(&state, &target))
    }
}

/// Stores the logo (a PNG already resized by the UI) and returns its hash,
/// which the issuer form then saves in `logo_blob`.
#[tauri::command]
pub fn store_logo(state: State<'_, AppState>, bytes: Vec<u8>) -> Result<String, CommandError> {
    let mut db = open_db(&state)?;
    Ok(db.write(|tx| blobs::put_logo(tx, &state.blobs_dir, &bytes))?)
}

/// The bytes of a stored file (the logo), sent as raw binary.
#[tauri::command]
pub fn read_blob(
    state: State<'_, AppState>,
    hash: String,
) -> Result<tauri::ipc::Response, CommandError> {
    drop(open_db(&state)?);
    Ok(tauri::ipc::Response::new(blobs::read(
        &state.blobs_dir,
        &hash,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_known_documents_folder_a_home_folder_is_used() {
        let home = std::env::temp_dir().join(format!("opendocx-home-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        assert_eq!(documents_fallback(&home), home.join("opendocx"));
        std::fs::create_dir_all(home.join("Documents")).unwrap();
        assert_eq!(documents_fallback(&home), home.join("Documents/opendocx"));
        std::fs::create_dir_all(home.join("Documentos")).unwrap();
        assert_eq!(documents_fallback(&home), home.join("Documentos/opendocx"));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn finds_google_drive_folders() {
        let home = std::env::temp_dir().join(format!("opendocx-drive-{}", std::process::id()));
        let drive = home.join("Google Drive").join("Mi unidad");
        std::fs::create_dir_all(&drive).unwrap();
        let found = drive_candidates(Some(&home))
            .into_iter()
            .find(|d| d.is_dir());
        assert_eq!(found.as_deref(), Some(drive.as_path()));
        std::fs::remove_dir_all(&home).unwrap();

        assert!(is_google_drive(Path::new(
            "/home/ana/Google Drive/opendocx"
        )));
        assert!(is_google_drive(
            &PathBuf::from("G:").join("Mi unidad").join("opendocx")
        ));
        assert!(!is_google_drive(Path::new("/home/ana/Documentos/opendocx")));
    }
}
