//! Thin Tauri layer: every command delegates to the `opendocx-*` crates.

mod ai;
mod backup;
mod commands;
mod editor_files;
mod files;
mod lock;
mod odoc;
mod portable;
mod saved;
mod spell;
mod sync;
mod templates;
mod tools;

use commands::AppState;
use opendocx_core::db::Db;
use opendocx_core::AppInfo;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use tauri::Manager;

/// Name, version and licence of the running build (shown in Ajustes).
#[tauri::command]
fn app_info() -> AppInfo {
    opendocx_core::app_info()
}

/// File name of the database inside the operating system's app-data folder
/// (never inside the repository).
const DATABASE_FILE: &str = "opendocx.sqlite3";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        // Used only from Rust commands; the web view gets no permission for them.
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init());
    // Phone: opens the `content://` documents of the system file screens
    // (backup copies); also used only from Rust.
    #[cfg(mobile)]
    let builder = builder
        .plugin(tauri_plugin_fs::init())
        // «Enviar» and «Abrir» for the saved files (SharePlugin.kt).
        .plugin(saved::phone::init());
    builder
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db = Db::open(&dir.join(DATABASE_FILE))?;
            // A crash during a backup can leave a plaintext work copy behind.
            let _ = opendocx_sync::backup::remove_work_dirs(&db);
            // …and a stuck LibreOffice, the folder of an exact PDF (a filled invoice).
            if let Ok(cache) = app.path().app_cache_dir() {
                opendocx_export::office::remove_stale_work_dirs(
                    &cache,
                    opendocx_export::office::TIMEOUT * 2,
                );
            }
            // With a PIN set, the app starts locked.
            let locked = opendocx_core::lock::status(db.conn(), lock::now_ms())?.enabled;
            app.manage(AppState {
                db: Mutex::new(db),
                locked: AtomicBool::new(locked),
                blobs_dir: dir.join("blobs"),
                export_dir: Mutex::new(None),
                saved: Mutex::default(),
            });
            app.manage(backup::BackupState::default());
            sync::setup(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            commands::setup_status,
            commands::complete_setup,
            commands::get_issuer,
            commands::save_issuer,
            commands::get_tax_settings,
            commands::save_tax_settings,
            commands::series_starts,
            commands::set_series_start,
            commands::get_invoice_settings,
            commands::get_style,
            commands::save_style,
            commands::save_invoice_settings,
            commands::list_clients,
            commands::save_client,
            commands::delete_client,
            files::choose_export_folder,
            files::export_all_data,
            commands::list_catalogue,
            commands::save_catalogue_item,
            commands::delete_catalogue_item,
            commands::list_documents,
            commands::get_document,
            commands::create_document,
            commands::save_document,
            commands::delete_document,
            commands::issue_problems,
            commands::preview_number,
            commands::issue_document,
            commands::set_payment,
            commands::set_archived,
            commands::duplicate_document,
            commands::rectify_document,
            files::export_pdf,
            files::export_docx,
            files::export_xlsx,
            files::export_quarter,
            files::output_folder,
            files::choose_output_folder,
            files::reset_output_folder,
            files::open_output_folder,
            saved::open_saved_file,
            saved::share_saved_file,
            saved::show_saved_file,
            tools::money_summary,
            tools::pending_notes,
            tools::invoice_notes,
            tools::document_message,
            tools::open_message,
            tools::document_from_list,
            tools::sheet_add_line,
            tools::sheet_remove_line,
            tools::sheet_add_up,
            files::store_logo,
            files::read_blob,
            editor_files::editor_save_export,
            editor_files::editor_export_pdf,
            editor_files::sheet_export_xlsx,
            templates::list_templates,
            templates::import_template,
            templates::set_default_template,
            templates::delete_template,
            templates::export_dotx,
            portable::export_document_file,
            portable::import_document_file,
            portable::save_template_file,
            portable::exact_pdf_available,
            portable::export_exact_pdf,
            odoc::odoc_recent,
            odoc::odoc_forget,
            odoc::odoc_folder,
            odoc::odoc_create,
            odoc::odoc_open,
            odoc::odoc_open_recent,
            odoc::odoc_save,
            odoc::odoc_save_as,
            odoc::odoc_backup,
            odoc::odoc_backups,
            odoc::odoc_read_backup,
            odoc::odoc_author,
            odoc::odoc_set_author,
            spell::spell_check,
            spell::spell_suggest,
            spell::spell_personal,
            spell::spell_add_word,
            spell::spell_remove_word,
            lock::lock_status,
            lock::unlock,
            lock::recover_pin,
            lock::lock_now,
            lock::set_pin,
            lock::remove_pin,
            lock::set_auto_lock,
            backup::last_backup,
            backup::export_backup,
            backup::choose_backup_file,
            backup::inspect_backup,
            backup::merge_backup,
            backup::restore_backup,
            sync::sync_start_pairing,
            sync::sync_pairing_status,
            sync::sync_answer_pairing,
            sync::sync_stop_pairing,
            sync::sync_pair_with_code,
            sync::sync_devices,
            sync::sync_unlink_device,
            sync::sync_now,
            sync::sync_status,
            sync::sync_talonario,
            sync::sync_bring_talonario,
            sync::sync_cancel_talonario_request,
            sync::sync_recover_talonario,
            sync::sync_recovery_preview,
            sync::sync_alerts,
            sync::sync_mark_alert_read,
            ai::ai_status,
            ai::ai_save,
            ai::ai_consent,
            ai::ai_revoke,
            ai::ai_run,
        ])
        .run(tauri::generate_context!())
        .expect("error while running opendocx");
}
