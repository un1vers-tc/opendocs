//! «Abrir» and «Enviar» for the files opendocx has just saved.
//!
//! The web view never opens or shares an arbitrary path: every exporter
//! records the file it wrote ([`AppState::saved`]) and these commands accept
//! only those paths, while the app is unlocked.
//!
//! On Android the output folder is private to the app (Android/data/…), so
//! other apps can only read a file through the system share or «open with»
//! screen (SharePlugin.kt, FileProvider).

use crate::commands::{open_db, AppState, CommandError};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};

/// Files kept in the list: far more than a screen can still be showing.
const MAX_SAVED: usize = 100;

fn failed(code: &str) -> CommandError {
    CommandError::code(code)
}

/// The files written since the app started, oldest first.
#[derive(Debug, Default)]
pub struct SavedFiles(VecDeque<PathBuf>);

impl SavedFiles {
    fn add(&mut self, path: PathBuf) {
        self.0.retain(|known| *known != path);
        if self.0.len() == MAX_SAVED {
            self.0.pop_front();
        }
        self.0.push_back(path);
    }

    fn contains(&self, path: &Path) -> bool {
        self.0.iter().any(|known| known == path)
    }
}

/// Records a file opendocx has just written and returns its path as text, the
/// way every export command answers the UI.
pub fn remember(state: &AppState, path: &Path) -> String {
    if let Ok(mut saved) = state.saved.lock() {
        saved.add(path.to_owned());
    }
    path.to_string_lossy().into_owned()
}

/// `path` as a file that can be opened or sent, or why not.
fn known_file(state: &AppState, path: &str) -> Result<PathBuf, CommandError> {
    drop(open_db(state)?); // refused while the app is locked
    let path = PathBuf::from(path);
    if !state
        .saved
        .lock()
        .map_err(|_| failed("internal"))?
        .contains(&path)
    {
        return Err(failed("not_supported"));
    }
    if !path.is_file() {
        return Err(failed("file_gone"));
    }
    Ok(path)
}

/// MIME type of the files opendocx writes; Android offers the apps that take it.
#[cfg(any(mobile, test))]
fn mime(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "pdf" => "application/pdf",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "dotx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.template",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "csv" => "text/csv",
        "html" => "text/html",
        "json" => "application/json",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}

/// Opens a saved file with the program the system uses for it.
#[tauri::command]
pub fn open_saved_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<(), CommandError> {
    let path = known_file(&state, &path)?;
    #[cfg(desktop)]
    {
        use tauri_plugin_opener::OpenerExt;
        app.opener()
            .open_path(path.to_string_lossy(), None::<&str>)
            .map_err(|e| {
                eprintln!("opendocx: cannot open {}: {e}", path.display());
                failed("io")
            })
    }
    #[cfg(mobile)]
    phone::run(&app, "view", &path, "")
}

/// Sends a saved file through the phone's share screen (WhatsApp, e-mail…),
/// with a text for the programs that take one.
#[tauri::command]
pub fn share_saved_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    text: Option<String>,
) -> Result<(), CommandError> {
    let path = known_file(&state, &path)?;
    #[cfg(desktop)]
    {
        let _ = (app, path, text);
        Err(failed("not_supported"))
    }
    #[cfg(mobile)]
    phone::run(&app, "share", &path, text.as_deref().unwrap_or_default())
}

/// Computers: shows a saved file in its folder, to drag it into a message.
#[tauri::command]
pub fn show_saved_file(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<(), CommandError> {
    let path = known_file(&state, &path)?;
    #[cfg(desktop)]
    {
        use tauri_plugin_opener::OpenerExt;
        // Not every Linux file manager can point at a file: open its folder then.
        app.opener()
            .reveal_item_in_dir(&path)
            .or_else(|_| {
                let folder = path.parent().unwrap_or(&path);
                app.opener()
                    .open_path(folder.to_string_lossy(), None::<&str>)
            })
            .map_err(|e| {
                eprintln!("opendocx: cannot show {}: {e}", path.display());
                failed("io")
            })
    }
    #[cfg(mobile)]
    {
        let _ = (app, path);
        Err(failed("not_supported"))
    }
}

/// Puts everything inside `dir` in the archive `target` (a phone can only send
/// one file, not a folder).
#[cfg(any(mobile, test))]
pub fn zip_folder(dir: &Path, target: &Path) -> std::io::Result<()> {
    use std::io::{Error, Seek, Write};
    use zip::write::{SimpleFileOptions, ZipWriter};

    fn add<W: Write + Seek>(
        zip: &mut ZipWriter<W>,
        root: &Path,
        dir: &Path,
    ) -> std::io::Result<()> {
        let mut entries = std::fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            if path.is_dir() {
                add(zip, root, &path)?;
                continue;
            }
            let name: Vec<String> = path
                .strip_prefix(root)
                .map_err(Error::other)?
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect();
            zip.start_file(name.join("/"), SimpleFileOptions::default())
                .map_err(Error::other)?;
            std::io::copy(&mut std::fs::File::open(&path)?, zip)?;
        }
        Ok(())
    }

    let mut zip = ZipWriter::new(std::fs::File::create_new(target)?);
    add(&mut zip, dir, dir)?;
    zip.finish().map_err(Error::other)?.sync_all()
}

/// The Android share screen: src-tauri/gen/android/…/SharePlugin.kt.
#[cfg(mobile)]
pub mod phone {
    use super::{failed, mime, CommandError};
    use serde::Serialize;
    use std::path::Path;
    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::{AppHandle, Manager, Wry};

    struct Share(PluginHandle<Wry>);

    #[derive(Serialize)]
    struct Args<'a> {
        path: &'a str,
        mime: &'a str,
        title: &'a str,
        text: &'a str,
    }

    /// Registered in `run()`. No command of its own: the web view cannot call it.
    pub fn init() -> TauriPlugin<Wry> {
        Builder::new("opendocx-share")
            .setup(|app, api| {
                #[cfg(target_os = "android")]
                app.manage(Share(
                    api.register_android_plugin("es.opendocx.app", "SharePlugin")?,
                ));
                #[cfg(not(target_os = "android"))]
                let _ = (app, api);
                Ok(())
            })
            .build()
    }

    pub(super) fn run(
        app: &AppHandle,
        action: &str,
        path: &Path,
        text: &str,
    ) -> Result<(), CommandError> {
        let share = app
            .try_state::<Share>()
            .ok_or_else(|| failed("not_supported"))?;
        let title = path
            .file_stem()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        share
            .0
            .run_mobile_plugin::<()>(
                action,
                Args {
                    path: &path.to_string_lossy(),
                    mime: mime(path),
                    title: &title,
                    text,
                },
            )
            .map_err(|e| {
                eprintln!("opendocx: cannot {action} a file: {e}");
                failed("io")
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_files_just_saved_are_known_and_the_list_is_bounded() {
        let mut saved = SavedFiles::default();
        for n in 0..=MAX_SAVED {
            saved.add(PathBuf::from(format!("/x/{n}.pdf")));
        }
        saved.add(PathBuf::from("/x/5.pdf")); // saved again: once in the list
        assert_eq!(saved.0.len(), MAX_SAVED);
        assert!(!saved.contains(Path::new("/x/0.pdf")));
        assert!(saved.contains(Path::new("/x/5.pdf")));
        assert!(!saved.contains(Path::new("/etc/passwd")));
        assert!(!saved.contains(Path::new("/x/../etc/passwd")));
    }

    #[test]
    fn names_the_type_of_every_exported_file() {
        assert_eq!(
            mime(Path::new("/x/Factura 2026-001.PDF")),
            "application/pdf"
        );
        assert_eq!(mime(Path::new("/x/a.opendocx.json")), "application/json");
        assert_eq!(
            mime(Path::new("/x/sin-extension")),
            "application/octet-stream"
        );
    }

    #[test]
    fn zips_a_folder_with_its_subfolders_and_never_replaces_a_file() {
        let base = std::env::temp_dir().join(format!("opendocx-zip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("datos");
        std::fs::create_dir_all(dir.join("logo")).unwrap();
        std::fs::write(dir.join("clientes.json"), b"[]").unwrap();
        std::fs::write(dir.join("logo/logo.png"), b"png").unwrap();
        let target = base.join("datos.zip");
        zip_folder(&dir, &target).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&target).unwrap()).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().unwrap().into_owned())
            .collect();
        assert_eq!(names, ["clientes.json", "logo/logo.png"]);
        assert!(zip_folder(&dir, &target).is_err());
        std::fs::remove_dir_all(&base).unwrap();
    }
}
