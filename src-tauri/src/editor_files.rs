//! Files of the editor and the spreadsheet that are not `.odoc`/`.ohoja`:
//! saving what they export (.docx, .dotx, .html and .csv built by the UI; the
//! PDF and the .xlsx are built here by `opendocx_export::{editor, sheet}`).
//! Files to import are read by the web view itself, from an
//! `<input type="file">` (src/features/editor/io/import.ts, src/features/hoja/io).
//!
//! The web view never names a path: on computers the system dialog asks
//! where, on phones files go to the output folder without replacing any.

use crate::commands::{open_db, AppState, CommandError};
use crate::files::output_dir;
use crate::odoc::not_a_device;
use opendocx_export::editor::{editor_pdf, MAX_DOCUMENT_BYTES};
use opendocx_export::sheet::sheet_xlsx;
use serde::Deserialize;
use std::borrow::Cow;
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
        "xlsx" => Some("Libro de Excel"),
        "csv" => Some("Texto CSV"),
        _ => None,
    }
}

/// Title of the save dialog, written out for each format (not lower-cased
/// from the label, which gave «documento de word»).
#[cfg(desktop)]
fn save_title(extension: &str) -> &'static str {
    match extension {
        "docx" => "Guardar como documento de Word",
        "dotx" => "Guardar como plantilla de Word",
        "html" => "Guardar como página web",
        "pdf" => "Guardar como PDF",
        "xlsx" => "Guardar como libro de Excel",
        "csv" => "Guardar como CSV",
        _ => "Guardar como",
    }
}

/// Checks that the bytes the UI built are of the kind they claim to be.
fn check_export(extension: &str, bytes: &[u8]) -> Result<(), CommandError> {
    let ok = bytes.len() <= MAX_BYTES
        && match extension {
            "docx" | "dotx" | "xlsx" => bytes.starts_with(b"PK\x03\x04"),
            "html" => std::str::from_utf8(bytes).is_ok_and(|s| {
                s.trim_start()
                    .get(..15)
                    .is_some_and(|start| start.eq_ignore_ascii_case("<!doctype html>"))
            }),
            "pdf" => bytes.starts_with(b"%PDF-"),
            "csv" => std::str::from_utf8(bytes).is_ok_and(|s| !s.contains('\0')),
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
            .set_title(save_title(extension))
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

/// What the UI says about the bytes it sends.
#[derive(Debug, Deserialize, PartialEq)]
struct ExportHead {
    /// The extension.
    format: String,
    /// Names the file.
    title: String,
}

/// Longest JSON head accepted (a title has at most a few hundred characters).
const MAX_HEAD: usize = 4096;

/// Splits the raw body of `editor_save_export`: the JSON head's length
/// (u32, little endian), the head, then the file (no JSON array of numbers,
/// which is about four times bigger).
fn unframe(body: &[u8]) -> Option<(ExportHead, &[u8])> {
    let length = u32::from_le_bytes(body.get(..4)?.try_into().ok()?) as usize;
    if length > MAX_HEAD {
        return None;
    }
    let head = serde_json::from_slice(body.get(4..4 + length)?).ok()?;
    Some((head, &body[4 + length..]))
}

/// The bytes of a request body: raw on computers; Android's web view cannot
/// send raw bodies, so Tauri turns them into a JSON array of numbers there.
fn body_bytes(body: &tauri::ipc::InvokeBody) -> Option<Cow<'_, [u8]>> {
    match body {
        tauri::ipc::InvokeBody::Raw(bytes) => Some(Cow::Borrowed(bytes)),
        tauri::ipc::InvokeBody::Json(value) => Vec::<u8>::deserialize(value).ok().map(Cow::Owned),
    }
}

/// Saves a .docx, .dotx or .html built by the UI, sent as a raw body (see
/// `unframe`). Returns the path, or `None` if cancelled.
#[tauri::command(async)]
pub fn editor_save_export(
    app: AppHandle,
    state: State<'_, AppState>,
    request: tauri::ipc::Request<'_>,
) -> Result<Option<String>, CommandError> {
    drop(open_db(&state)?); // refuses while the app is locked
    let body = body_bytes(request.body()).ok_or_else(|| failed("export_failed"))?;
    let (head, bytes) = unframe(&body).ok_or_else(|| failed("export_failed"))?;
    if matches!(head.format.as_str(), "pdf" | "xlsx") {
        return Err(failed("export_failed")); // built here, see below
    }
    check_export(&head.format, bytes)?;
    save(&app, &state, &head.format, &head.title, bytes)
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

/// Builds the .xlsx of a sheet from its JSON model (src/features/hoja/io/model.ts)
/// and saves it. Returns the path, or `None` if cancelled.
#[tauri::command(async)]
pub fn sheet_export_xlsx(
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
    let bytes = sheet_xlsx(&content).map_err(|e| {
        eprintln!("opendocx: {e}");
        failed("export_failed")
    })?;
    check_export("xlsx", &bytes)?;
    save(&app, &state, "xlsx", &title, &bytes)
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
        assert!(check_export("xlsx", b"PK\x03\x04rest").is_ok());
        assert!(check_export("csv", "\u{feff}Concepto;Importe\r\n".as_bytes()).is_ok());
        assert!(check_export("csv", b"a;\0b").is_err());
        assert!(check_export("csv", &[0xff, 0xfe]).is_err());
    }

    #[test]
    fn unframes_the_raw_export_body() {
        let head = br#"{"format":"docx","title":"Tema 1: redes"}"#;
        let mut body = (head.len() as u32).to_le_bytes().to_vec();
        body.extend_from_slice(head);
        body.extend_from_slice(b"PK\x03\x04");
        let (got, bytes) = unframe(&body).unwrap();
        assert_eq!(got.format, "docx");
        assert_eq!(got.title, "Tema 1: redes");
        assert_eq!(bytes, b"PK\x03\x04");
        // Short, oversized or broken heads are refused.
        assert!(unframe(&body[..3]).is_none());
        assert!(unframe(&body[..10]).is_none());
        assert!(unframe(&[255, 255, 255, 255, b'{']).is_none());
        let mut broken = 2u32.to_le_bytes().to_vec();
        broken.extend_from_slice(b"{}");
        assert!(unframe(&broken).is_none());
        // Android sends the same body as a JSON array of numbers.
        use tauri::ipc::InvokeBody;
        let raw = InvokeBody::Raw(body.clone());
        let json = InvokeBody::Json(serde_json::json!(body));
        assert_eq!(body_bytes(&raw).unwrap().as_ref(), body.as_slice());
        assert_eq!(body_bytes(&json).unwrap().as_ref(), body.as_slice());
        assert!(body_bytes(&InvokeBody::Json(serde_json::json!({ "bytes": [1] }))).is_none());
    }
}
