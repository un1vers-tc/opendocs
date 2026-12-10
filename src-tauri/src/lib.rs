//! Thin Tauri layer: every command delegates to the `opendocx-*` crates.

use opendocx_core::AppInfo;

/// Name, version and licence of the running build (shown in Ajustes).
#[tauri::command]
fn app_info() -> AppInfo {
    opendocx_core::app_info()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("error while running opendocx");
}
