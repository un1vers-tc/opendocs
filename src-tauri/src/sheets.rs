//! Spreadsheet files (`.ohoja`, plain JSON). The user picks the file with the
//! system dialogs; the content is checked and interpreted by the UI.

use crate::commands::CommandError;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

const EXTENSION: &str = "ohoja";
const MAX_SHEET_BYTES: u64 = 10 * 1024 * 1024;

fn failed(code: &str) -> CommandError {
    CommandError::code(code)
}

/// A sheet read from disk.
#[derive(Debug, Serialize)]
pub struct OpenedSheet {
    name: String,
    content: String,
}

/// Keeps only a plain file name and makes sure it ends in `.ohoja`.
fn sheet_file_name(suggested: &str) -> String {
    let stem: String = Path::new(suggested)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .filter(|c| {
            !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()
        })
        .collect();
    let stem = stem.trim();
    format!(
        "{}.{EXTENSION}",
        if stem.is_empty() { "hoja" } else { stem }
    )
}

fn read_sheet(path: &Path) -> Result<OpenedSheet, CommandError> {
    let io = |e: std::io::Error| {
        eprintln!("opendocx: cannot read {}: {e}", path.display());
        failed("io")
    };
    if std::fs::metadata(path).map_err(io)?.len() > MAX_SHEET_BYTES {
        return Err(failed("io"));
    }
    let content = std::fs::read_to_string(path).map_err(io)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(OpenedSheet { name, content })
}

fn write_sheet(path: PathBuf, content: &str) -> Result<String, CommandError> {
    let path = if path.extension().is_some_and(|e| e == EXTENSION) {
        path
    } else {
        let mut name = path.into_os_string();
        name.push(format!(".{EXTENSION}"));
        PathBuf::from(name)
    };
    std::fs::write(&path, content).map_err(|e| {
        eprintln!("opendocx: cannot write {}: {e}", path.display());
        failed("io")
    })?;
    Ok(path.to_string_lossy().into_owned())
}

/// Asks for a `.ohoja` file and returns its text; `None` if the user closes the dialog.
#[tauri::command(async)]
pub fn open_sheet(app: AppHandle) -> Result<Option<OpenedSheet>, CommandError> {
    #[cfg(desktop)]
    {
        use tauri_plugin_dialog::DialogExt;
        let Some(picked) = app
            .dialog()
            .file()
            .set_title("Abrir hoja de cálculo")
            .add_filter("Hoja de opendocx", &[EXTENSION])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = picked.into_path().map_err(|_| failed("io"))?;
        read_sheet(&path).map(Some)
    }
    #[cfg(mobile)]
    {
        let _ = app;
        Err(failed("not_supported"))
    }
}

/// Asks where to save and writes the text; returns the path, or `None` if the user closes the dialog.
#[tauri::command(async)]
pub fn save_sheet(
    app: AppHandle,
    content: String,
    suggested_name: String,
) -> Result<Option<String>, CommandError> {
    if content.len() as u64 > MAX_SHEET_BYTES {
        return Err(failed("io"));
    }
    #[cfg(desktop)]
    {
        use tauri_plugin_dialog::DialogExt;
        let Some(picked) = app
            .dialog()
            .file()
            .set_title("Guardar hoja de cálculo")
            .set_file_name(sheet_file_name(&suggested_name))
            .add_filter("Hoja de opendocx", &[EXTENSION])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = picked.into_path().map_err(|_| failed("io"))?;
        write_sheet(path, &content).map(Some)
    }
    #[cfg(mobile)]
    {
        let _ = (app, content, suggested_name);
        Err(failed("not_supported"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_plain_and_end_in_ohoja() {
        assert_eq!(sheet_file_name("Gastos 2026"), "Gastos 2026.ohoja");
        assert_eq!(sheet_file_name("../../etc/passwd"), "passwd.ohoja");
        assert_eq!(sheet_file_name("a:b*c.ohoja"), "abc.ohoja");
        assert_eq!(sheet_file_name("  "), "hoja.ohoja");
    }

    #[test]
    fn writes_and_reads_back() {
        let dir = std::env::temp_dir().join(format!("opendocx-sheet-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let written = write_sheet(dir.join("prueba"), "{\"a\":1}").unwrap();
        assert!(written.ends_with("prueba.ohoja"));
        let opened = read_sheet(Path::new(&written)).unwrap();
        assert_eq!(opened.name, "prueba.ohoja");
        assert_eq!(opened.content, "{\"a\":1}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
