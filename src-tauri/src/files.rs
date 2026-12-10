//! Files written for the user: exported PDF (and later .docx). They go to the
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
