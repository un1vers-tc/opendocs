//! Files of the editor that are not `.odoc`: saving what the editor exports
//! (.docx, .dotx and .html built by the UI; the PDF is built here by
//! `opendocx_export::editor`). Files to import are read by the web view
//! itself, from an `<input type="file">` (src/features/editor/io/import.ts).
//!
//! The web view never names a path: on computers the system dialog asks
//! where, on phones files go to the output folder without replacing any.

use crate::commands::{open_db, AppState, CommandError};
use crate::files::output_dir;
use crate::odoc::not_a_device;
use opendocx_export::editor::{editor_pdf, MAX_DOCUMENT_BYTES};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};

/// Largest file exported (images are embedded).
const MAX_BYTES: usize = MAX_DOCUMENT_BYTES;

fn failed(code: &str) -> CommandError {
    CommandError::code(code)
}

/// What each exported format is called in the dialog.
fn format_label(extension: &str) -> Option<&'static str> {
    match extension {
        "docx" => Some("Documento de Word"),
        "dotx" => Some("Plantilla de Word"),
        "html" => Some("Página web"),
        "pdf" => Some("Documento PDF"),
        _ => None,
    }
}

/// Checks that the bytes the UI built are of the kind they claim to be.
fn check_export(extension: &str, bytes: &[u8]) -> Result<(), CommandError> {
    let ok = bytes.len() <= MAX_BYTES
        && match extension {
            "docx" | "dotx" => bytes.starts_with(b"PK\x03\x04"),
            "html" => std::str::from_utf8(bytes).is_ok_and(|s| {
                s.trim_start()
                    .get(..15)
                    .is_some_and(|start| start.eq_ignore_ascii_case("<!doctype html>"))
            }),
            "pdf" => bytes.starts_with(b"%PDF-"),
            _ => false,
        };
    if ok {
        Ok(())
    } else {
        Err(failed("export_failed"))
    }
}

/// A file name from a document title: no path separators or reserved characters.
fn file_name(title: &str, extension: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')' | ',') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let stem: String = cleaned
        .trim()
        .trim_matches('.')
        .trim()
        .chars()
        .take(80)
        .collect();
    let stem = if stem.is_empty() {
        "Documento".to_owned()
    } else {
        not_a_device(stem)
    };
    format!("{stem}.{extension}")
}

#[cfg(desktop)]
fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), CommandError> {
    std::fs::write(path, bytes).map_err(|e| {
        eprintln!("opendocx: cannot write {}: {e}", path.display());
        failed("io")
    })
}

/// Saves `bytes` as `<title>.<extension>`; `None` if the user closes the dialog.
fn save(
    app: &AppHandle,
    state: &AppState,
    extension: &str,
    title: &str,
    bytes: &[u8],
) -> Result<Option<String>, CommandError> {
    let label = format_label(extension).ok_or_else(|| failed("export_failed"))?;
    let name = file_name(title, extension);
    let dir = output_dir(app, state)?;
    #[cfg(desktop)]
    let path = {
        use tauri_plugin_dialog::DialogExt;
        let Some(picked) = app
            .dialog()
            .file()
            .set_title(format!("Guardar como {}", label.to_lowercase()))
            .set_directory(&dir)
            .set_file_name(&name)
            .add_filter(label, &[extension])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let mut path = picked.into_path().map_err(|_| failed("io"))?;
        if !has_extension(&path, extension) {
            let mut with = path.clone().into_os_string();
            with.push(format!(".{extension}"));
            path = PathBuf::from(with);
        }
        path
    };
    #[cfg(mobile)]
    let path = {
        let _ = label;
        opendocx_core::templates::free_file_name(&dir, &name)
            .ok_or_else(|| failed("export_failed"))?
    };
    write(&path, bytes)?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

/// Saves a .docx, .dotx or .html built by the UI. `format` is the extension;
/// `title` names the file. Returns the path, or `None` if cancelled.
#[tauri::command(async)]
pub fn editor_save_export(
    app: AppHandle,
    state: State<'_, AppState>,
    format: String,
    title: String,
    bytes: Vec<u8>,
) -> Result<Option<String>, CommandError> {
    drop(open_db(&state)?); // refuses while the app is locked
    if format == "pdf" {
        return Err(failed("export_failed")); // the PDF is built here, see below
    }
    check_export(&format, &bytes)?;
    save(&app, &state, &format, &title, &bytes)
}

/// Builds the tagged PDF of a `.odoc` document (its JSON text) and saves it.
/// Returns the path, or `None` if cancelled.
#[tauri::command(async)]
pub fn editor_export_pdf(
    app: AppHandle,
    state: State<'_, AppState>,
    content: String,
) -> Result<Option<String>, CommandError> {
    drop(open_db(&state)?);
    if content.len() > MAX_BYTES {
        return Err(failed("export_failed"));
    }
    let title = serde_json::from_str::<serde_json::Value>(&content)
        .ok()
        .and_then(|v| v.get("title").and_then(|t| t.as_str()).map(str::to_owned))
        .unwrap_or_default();
    let bytes = editor_pdf(&content).map_err(|e| {
        eprintln!("opendocx: {e}");
        failed("export_failed")
    })?;
    check_export("pdf", &bytes)?;
    save(&app, &state, "pdf", &title, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_checks_exports() {
        assert_eq!(file_name("../Tema 1: redes", "pdf"), "_Tema 1_ redes.pdf");
        assert_eq!(file_name("  ", "docx"), "Documento.docx");
        assert_eq!(file_name("prn", "pdf"), "prn_.pdf");
        assert!(check_export("docx", b"PK\x03\x04rest").is_ok());
        assert!(check_export("docx", b"<html>").is_err());
        assert!(check_export("html", b"<!DOCTYPE html><html lang=\"es\">").is_ok());
        assert!(check_export("html", b"<script>").is_err());
        assert!(check_export("exe", b"MZ").is_err());
    }
}
