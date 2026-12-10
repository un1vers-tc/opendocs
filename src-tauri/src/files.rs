//! Files written for the user: exported PDF and .docx. They go to the
//! output folder chosen in Ajustes, or to "Documentos/opendocx" by default.

use crate::commands::{AppState, CommandError};
use opendocx_core::{documents, settings};
use opendocx_export::pdf::{document_pdf, PdfExtras};
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State};

/// Local (per-device) setting with the output folder.
pub const OUTPUT_DIR_KEY: &str = "output_dir";

fn failed(code: &str) -> CommandError {
    CommandError::code(code)
}

/// The folder where exported files are saved (created if missing).
pub fn output_dir(app: &AppHandle, state: &State<'_, AppState>) -> Result<PathBuf, CommandError> {
    let chosen: Option<String> = {
        let db = state.db.lock().map_err(|_| failed("internal"))?;
        settings::get_local(db.conn(), OUTPUT_DIR_KEY)?
    };
    let dir = match chosen.filter(|d| !d.trim().is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => app
            .path()
            .document_dir()
            .map_err(|_| failed("io"))?
            .join("opendocx"),
    };
    std::fs::create_dir_all(&dir).map_err(|e| {
        eprintln!("opendocx: cannot create {}: {e}", dir.display());
        failed("io")
    })?;
    Ok(dir)
}

/// Saves the document as PDF in the output folder and returns the file path.
#[tauri::command]
pub fn export_pdf(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<String, CommandError> {
    let (doc, footer) = {
        let db = state.db.lock().map_err(|_| failed("internal"))?;
        let doc = documents::get(db.conn(), &id)?;
        let footer = settings::invoice(db.conn())?.footer_note;
        (doc, footer)
    };
    let bytes = document_pdf(&doc, &PdfExtras { footer }).map_err(|e| {
        eprintln!("opendocx: {e}");
        failed("export_failed")
    })?;
    let path = output_dir(&app, &state)?.join(opendocx_export::file_name(&doc, "pdf"));
    std::fs::write(&path, bytes).map_err(|e| {
        eprintln!("opendocx: cannot write {}: {e}", path.display());
        failed("io")
    })?;
    Ok(path.to_string_lossy().into_owned())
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
) -> Result<String, CommandError> {
    if bytes.len() > MAX_DOCX_BYTES || !bytes.starts_with(b"PK\x03\x04") {
        return Err(failed("export_failed"));
    }
    let doc = {
        let db = state.db.lock().map_err(|_| failed("internal"))?;
        documents::get(db.conn(), &id)?
    };
    let path = output_dir(&app, &state)?.join(opendocx_export::file_name(&doc, "docx"));
    std::fs::write(&path, bytes).map_err(|e| {
        eprintln!("opendocx: cannot write {}: {e}", path.display());
        failed("io")
    })?;
    Ok(path.to_string_lossy().into_owned())
}
