//! `.opendocx.json` files (task 5.12; rules in `opendocx_core::portable`) and
//! the exact PDF of an imported template through LibreOffice (task 5.13;
//! `opendocx_export::office`). Files go to the output folder and never
//! replace an existing file; their names come from the stored data.

use crate::commands::{open_db, AppState, CommandError};
use crate::files::output_dir;
use crate::saved;
use opendocx_core::portable::{self, DocumentImport, TEMPLATE_FORMAT};
use opendocx_core::{documents, templates};
use opendocx_export::office;
use tauri::{AppHandle, Manager, State};

/// Largest template file accepted from the UI (base64 of a 20 MiB template).
const MAX_TEMPLATE_FILE_BYTES: usize = 30 * 1024 * 1024;
/// Largest filled .docx sent for the exact PDF.
const MAX_DOCX_BYTES: usize = 20 * 1024 * 1024;

/// Saves `bytes` as a new file of the output folder (never replaces one) and
/// returns its path.
fn write_new(
    app: &AppHandle,
    state: &AppState,
    name: &str,
    bytes: &[u8],
) -> Result<String, CommandError> {
    let dir = output_dir(app, state)?;
    let path = templates::write_new_file(&dir, name, bytes).map_err(|e| {
        eprintln!("opendocx: cannot write {name} in {}: {e}", dir.display());
        CommandError::code("io")
    })?;
    Ok(saved::remember(state, &path))
}

/// Saves document `id` as «Factura 2026-001 - Cliente.opendocx.json».
#[tauri::command]
pub fn export_document_file(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<String, CommandError> {
    let (doc, bytes) = {
        let db = open_db(&state)?;
        (
            documents::get(db.conn(), &id)?,
            portable::export_document(db.conn(), &id)?,
        )
    };
    let name = opendocx_export::file_name(&doc, "opendocx.json");
    write_new(&app, &state, &name, &bytes)
}

/// Imports a document file picked by the user (never overwrites or renumbers).
#[tauri::command]
pub fn import_document_file(
    state: State<'_, AppState>,
    bytes: Vec<u8>,
) -> Result<DocumentImport, CommandError> {
    let mut db = open_db(&state)?;
    Ok(db.write(|tx| portable::import_document(tx, &bytes))?)
}

/// Saves a template file built by the UI (src/lib/export/opendocxFile.ts) for
/// imported template `id` as «<name>.opendocx.json».
#[tauri::command]
pub fn save_template_file(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    bytes: Vec<u8>,
) -> Result<String, CommandError> {
    let is_template_file = bytes.len() <= MAX_TEMPLATE_FILE_BYTES
        && serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()
            .is_some_and(|v| v.get("format").and_then(|f| f.as_str()) == Some(TEMPLATE_FORMAT));
    if !is_template_file {
        return Err(CommandError::code("export_failed"));
    }
    let template = templates::get(open_db(&state)?.conn(), &id)?;
    let name = templates::dotx_file_name(Some(&template)).replace(".dotx", ".opendocx.json");
    write_new(&app, &state, &name, &bytes)
}

/// True on a computer with LibreOffice installed (never on phones).
#[tauri::command]
pub fn exact_pdf_available() -> bool {
    office::find_soffice().is_some()
}

/// Converts the filled template of document `id` (a .docx built by the UI,
/// fonts already renamed to Liberation) to PDF with LibreOffice and saves it
/// as «… (mi plantilla).pdf». Runs off the main thread: it takes seconds.
#[tauri::command(async)]
pub fn export_exact_pdf(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    bytes: Vec<u8>,
) -> Result<String, CommandError> {
    if bytes.len() > MAX_DOCX_BYTES || !bytes.starts_with(b"PK\x03\x04") {
        return Err(CommandError::code("export_failed"));
    }
    let doc = documents::get(open_db(&state)?.conn(), &id)?;
    let soffice = office::find_soffice().ok_or_else(|| CommandError::code("soffice_missing"))?;
    // A private folder of the app; the converter removes it when it ends.
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(|_| CommandError::code("io"))?;
    let work = cache.join(format!(
        "{}{}",
        office::WORK_DIR_PREFIX,
        opendocx_core::db::new_id()
    ));
    let pdf = office::docx_to_pdf(&soffice, &bytes, &work, office::TIMEOUT).map_err(|e| {
        eprintln!("opendocx: exact PDF: {e:?}");
        CommandError::code(e.code())
    })?;
    let name = opendocx_export::file_name(&doc, "pdf");
    let name = format!("{} (mi plantilla).pdf", name.trim_end_matches(".pdf"));
    write_new(&app, &state, &name, &pdf)
}
