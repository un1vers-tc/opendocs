//! Commands for imported Word templates (rules in `opendocx_core::templates`).
//! The UI checks and fills the .docx (src/lib/export/template.ts); these
//! commands store it, list it and save the .dotx files.

use crate::commands::{open_db, AppState, CommandError};
use crate::files::output_dir;
use crate::saved;
use opendocx_core::templates::{self, Imported, Template, TemplateStyle, MAX_TEMPLATE_BYTES};
use tauri::{AppHandle, State};

#[tauri::command]
pub fn list_templates(state: State<'_, AppState>) -> Result<Vec<Template>, CommandError> {
    Ok(templates::list(open_db(&state)?.conn())?)
}

/// Stores a pre-tagged .docx; `tags` are the tag paths and `style` the
/// colour and font the UI found in it.
#[tauri::command]
pub fn import_template(
    state: State<'_, AppState>,
    name: String,
    bytes: Vec<u8>,
    tags: Vec<String>,
    style: Option<TemplateStyle>,
) -> Result<Imported, CommandError> {
    let mut db = open_db(&state)?;
    let style = style.unwrap_or_default();
    Ok(db.write(|tx| templates::import_docx(tx, &state.blobs_dir, &name, &bytes, &tags, &style))?)
}

#[tauri::command]
pub fn set_default_template(
    state: State<'_, AppState>,
    id: String,
) -> Result<Template, CommandError> {
    let mut db = open_db(&state)?;
    Ok(db.write(|tx| templates::set_default(tx, &id))?)
}

#[tauri::command]
pub fn delete_template(state: State<'_, AppState>, id: String) -> Result<(), CommandError> {
    let mut db = open_db(&state)?;
    Ok(db.write(|tx| templates::delete(tx, &id))?)
}

/// Saves a .dotx built by the UI in the output folder and returns its path.
/// `id` is the imported template it comes from (`None`: the example
/// template); the file name comes from the stored template, never from the UI.
#[tauri::command]
pub fn export_dotx(
    app: AppHandle,
    state: State<'_, AppState>,
    id: Option<String>,
    bytes: Vec<u8>,
) -> Result<String, CommandError> {
    if bytes.len() > MAX_TEMPLATE_BYTES || !bytes.starts_with(b"PK\x03\x04") {
        return Err(CommandError::code("export_failed"));
    }
    let template = match id {
        Some(id) => Some(templates::get(open_db(&state)?.conn(), &id)?),
        None => None,
    };
    let path = templates::free_file_name(
        &output_dir(&app, &state)?,
        &templates::dotx_file_name(template.as_ref()),
    )
    .ok_or_else(|| CommandError::code("export_failed"))?;
    std::fs::write(&path, bytes).map_err(|e| {
        eprintln!("opendocx: cannot write {}: {e}", path.display());
        CommandError::code("io")
    })?;
    Ok(saved::remember(&state, &path))
}
