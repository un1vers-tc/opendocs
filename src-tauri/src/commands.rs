//! Commands of the "Facturas y albaranes" part. Each one opens a transaction
//! (or reads), calls `opendocx_core` and returns its result. No rules here.

use opendocx_core::db::Db;
use opendocx_core::documents::{self, Problem};
use opendocx_core::error::Error;
use opendocx_core::model::{
    CatalogueInput, CatalogueItem, Client, ClientInput, DocKind, Document, DocumentFilter,
    DocumentInput, DocumentStyle, DocumentSummary, InvoiceSettings, Issuer, PaymentStatus,
    TaxSettings,
};
use opendocx_core::{clients, dates, numbering, privacy, settings};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use tauri::State;

pub struct AppState {
    pub db: Mutex<Db>,
    /// The app is locked with the PIN: only the lock commands work.
    pub locked: AtomicBool,
    /// `<app data>/blobs`: the logo and other stored files.
    pub blobs_dir: PathBuf,
    /// Folder the user picked for «Exportar todos mis datos».
    pub export_dir: Mutex<Option<PathBuf>>,
    /// Files opendocx has written: the only ones it opens or sends.
    pub saved: Mutex<crate::saved::SavedFiles>,
}

/// Error sent to the UI. `code` picks the Spanish message (src/lib/api/errors.ts);
/// `field` and `reason` say which form field failed and why.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct CommandError {
    code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    holder: Option<String>,
}

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        let mut out = CommandError {
            code: error.code().to_owned(),
            field: None,
            reason: None,
            holder: None,
        };
        match error {
            Error::Invalid { field, code } => {
                out.field = Some(field);
                out.reason = Some(code);
            }
            Error::LeaseNotHeld { holder } => out.holder = Some(holder),
            Error::Db(_) | Error::Io(_) | Error::Json(_) => {
                // Details stay in the log on this device; the UI shows a plain message.
                eprintln!("opendocx: {error}");
            }
            _ => {}
        }
        out
    }
}

impl CommandError {
    /// An error with only a code (see `es.errors.codes`).
    pub fn code(code: &str) -> Self {
        CommandError {
            code: code.to_owned(),
            field: None,
            reason: None,
            holder: None,
        }
    }

    /// A code plus a detail for diagnostics (the message comes from `code`).
    pub fn with_reason(code: &str, reason: &'static str) -> Self {
        CommandError {
            reason: Some(reason),
            ..CommandError::code(code)
        }
    }
}

pub type CommandResult<T> = Result<T, CommandError>;

/// The database, unless the app is locked with the PIN.
pub fn open_db(state: &AppState) -> CommandResult<MutexGuard<'_, Db>> {
    if state.locked.load(Ordering::SeqCst) {
        return Err(CommandError::code("locked"));
    }
    state.db.lock().map_err(|_| CommandError::code("internal"))
}

fn with_db<T>(
    state: &State<'_, AppState>,
    f: impl FnOnce(&mut Db) -> opendocx_core::error::Result<T>,
) -> CommandResult<T> {
    let mut db = open_db(state)?;
    Ok(f(&mut db)?)
}

/// What the first screen needs to know.
#[derive(Debug, Serialize)]
pub struct SetupStatus {
    /// The first-run wizard was completed on this or another device.
    installed: bool,
    has_issuer: bool,
    /// This device can issue invoices (holds the numbering).
    holds_numbering: bool,
    device_id: String,
}

#[tauri::command]
pub fn setup_status(state: State<'_, AppState>) -> CommandResult<SetupStatus> {
    with_db(&state, |db| {
        let conn = db.conn();
        Ok(SetupStatus {
            installed: settings::installation_id(conn)?.is_some(),
            has_issuer: settings::issuer(conn)?.is_some(),
            holds_numbering: numbering::lease(conn)?
                .is_some_and(|lease| lease.holder_device == db.device_id()),
            device_id: db.device_id().to_owned(),
        })
    })
}

/// First-run wizard: saves the issuer and the default IRPF and creates the
/// installation, all in one transaction.
#[tauri::command]
pub fn complete_setup(
    state: State<'_, AppState>,
    issuer: Issuer,
    irpf_default_bp: u32,
    device_name: String,
) -> CommandResult<Issuer> {
    with_db(&state, |db| {
        db.write(|tx| {
            let saved = settings::set_issuer(tx, &issuer)?;
            let mut tax = settings::tax(tx)?;
            tax.irpf_default_bp = irpf_default_bp;
            settings::set_tax(tx, &tax)?;
            settings::initialize_installation(tx, &device_name)?;
            Ok(saved)
        })
    })
}

#[tauri::command]
pub fn get_issuer(state: State<'_, AppState>) -> CommandResult<Option<Issuer>> {
    with_db(&state, |db| settings::issuer(db.conn()))
}

#[tauri::command]
pub fn save_issuer(state: State<'_, AppState>, issuer: Issuer) -> CommandResult<Issuer> {
    with_db(&state, |db| {
        db.write(|tx| settings::set_issuer(tx, &issuer))
    })
}

#[tauri::command]
pub fn get_tax_settings(state: State<'_, AppState>) -> CommandResult<TaxSettings> {
    with_db(&state, |db| settings::tax(db.conn()))
}

#[tauri::command]
pub fn save_tax_settings(
    state: State<'_, AppState>,
    tax: TaxSettings,
) -> CommandResult<TaxSettings> {
    with_db(&state, |db| db.write(|tx| settings::set_tax(tx, &tax)))
}

/// Invoice and corrective-invoice series of `year` (empty when this device
/// does not hold the numbering).
#[tauri::command]
pub fn series_starts(
    state: State<'_, AppState>,
    year: i32,
) -> CommandResult<Vec<numbering::SeriesStart>> {
    with_db(&state, |db| {
        numbering::series_starts(db.conn(), db.device_id(), year)
    })
}

/// Continues a series already started outside opendocx.
#[tauri::command]
pub fn set_series_start(
    state: State<'_, AppState>,
    kind: DocKind,
    last_number: i64,
    last_issue_date: String,
) -> CommandResult<numbering::SeriesStart> {
    with_db(&state, |db| {
        db.write(|tx| {
            numbering::set_series_start(
                tx,
                kind,
                last_number,
                &last_issue_date,
                &dates::today_local(),
            )
        })
    })
}

#[tauri::command]
pub fn get_invoice_settings(state: State<'_, AppState>) -> CommandResult<InvoiceSettings> {
    with_db(&state, |db| settings::invoice(db.conn()))
}

#[tauri::command]
pub fn save_invoice_settings(
    state: State<'_, AppState>,
    invoice: InvoiceSettings,
) -> CommandResult<InvoiceSettings> {
    with_db(&state, |db| {
        db.write(|tx| settings::set_invoice(tx, &invoice))
    })
}

#[tauri::command]
pub fn get_style(state: State<'_, AppState>) -> CommandResult<DocumentStyle> {
    with_db(&state, |db| settings::style(db.conn()))
}

#[tauri::command]
pub fn save_style(
    state: State<'_, AppState>,
    style: DocumentStyle,
) -> CommandResult<DocumentStyle> {
    with_db(&state, |db| db.write(|tx| settings::set_style(tx, &style)))
}

#[tauri::command]
pub fn list_clients(state: State<'_, AppState>) -> CommandResult<Vec<Client>> {
    with_db(&state, |db| clients::list_clients(db.conn()))
}

#[tauri::command]
pub fn save_client(
    state: State<'_, AppState>,
    id: Option<String>,
    input: ClientInput,
) -> CommandResult<Client> {
    with_db(&state, |db| {
        db.write(|tx| clients::save_client(tx, id.as_deref(), &input))
    })
}

/// Deletes a client and erases their personal data (GDPR art. 17); issued
/// invoices keep theirs.
#[tauri::command]
pub fn delete_client(
    state: State<'_, AppState>,
    id: String,
) -> CommandResult<privacy::ErasureReport> {
    with_db(&state, |db| {
        let report = db.write(|tx| clients::delete_client(tx, &id))?;
        privacy::erase_from_disk(db, &id)?;
        // Work copies a crashed backup left behind still hold the client's data.
        opendocx_sync::backup::remove_work_dirs(db)?;
        Ok(report)
    })
}

#[tauri::command]
pub fn list_catalogue(state: State<'_, AppState>) -> CommandResult<Vec<CatalogueItem>> {
    with_db(&state, |db| clients::list_catalogue(db.conn()))
}

#[tauri::command]
pub fn save_catalogue_item(
    state: State<'_, AppState>,
    id: Option<String>,
    input: CatalogueInput,
) -> CommandResult<CatalogueItem> {
    with_db(&state, |db| {
        db.write(|tx| clients::save_catalogue_item(tx, id.as_deref(), &input))
    })
}

#[tauri::command]
pub fn delete_catalogue_item(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    with_db(&state, |db| {
        db.write(|tx| clients::delete_catalogue_item(tx, &id))
    })
}

#[tauri::command]
pub fn list_documents(
    state: State<'_, AppState>,
    filter: DocumentFilter,
) -> CommandResult<Vec<DocumentSummary>> {
    with_db(&state, |db| documents::list(db.conn(), &filter))
}

#[tauri::command]
pub fn get_document(state: State<'_, AppState>, id: String) -> CommandResult<Document> {
    with_db(&state, |db| documents::get(db.conn(), &id))
}

#[tauri::command]
pub fn create_document(state: State<'_, AppState>, kind: DocKind) -> CommandResult<Document> {
    with_db(&state, |db| db.write(|tx| documents::create(tx, kind)))
}

#[tauri::command]
pub fn save_document(
    state: State<'_, AppState>,
    id: String,
    input: DocumentInput,
) -> CommandResult<Document> {
    with_db(&state, |db| db.write(|tx| documents::save(tx, &id, &input)))
}

#[tauri::command]
pub fn delete_document(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    with_db(&state, |db| db.write(|tx| documents::delete(tx, &id)))
}

/// What is still missing before the document can be issued today.
#[tauri::command]
pub fn issue_problems(state: State<'_, AppState>, id: String) -> CommandResult<Vec<Problem>> {
    with_db(&state, |db| {
        documents::problems_now(db.conn(), &id, &dates::today_local())
    })
}

/// Number the document would get if it were issued now (`None`: this device
/// does not hold the invoice numbering).
#[tauri::command]
pub fn preview_number(state: State<'_, AppState>, id: String) -> CommandResult<Option<String>> {
    with_db(&state, |db| {
        let doc = documents::get(db.conn(), &id)?;
        documents::preview_number(db.conn(), &doc, &dates::today_local())
    })
}

#[tauri::command]
pub fn issue_document(state: State<'_, AppState>, id: String) -> CommandResult<Document> {
    with_db(&state, |db| {
        db.write(|tx| documents::issue(tx, &id, &dates::today_local()))
    })
}

#[tauri::command]
pub fn set_payment(
    state: State<'_, AppState>,
    id: String,
    status: PaymentStatus,
    paid_at: Option<String>,
) -> CommandResult<Document> {
    with_db(&state, |db| {
        db.write(|tx| documents::set_payment(tx, &id, status, paid_at.as_deref()))
    })
}

#[tauri::command]
pub fn set_archived(
    state: State<'_, AppState>,
    id: String,
    archived: bool,
) -> CommandResult<Document> {
    with_db(&state, |db| {
        db.write(|tx| documents::set_archived(tx, &id, archived))
    })
}

#[tauri::command]
pub fn duplicate_document(
    state: State<'_, AppState>,
    id: String,
    as_kind: Option<DocKind>,
) -> CommandResult<Document> {
    with_db(&state, |db| {
        db.write(|tx| documents::duplicate(tx, &id, as_kind))
    })
}

#[tauri::command]
pub fn rectify_document(
    state: State<'_, AppState>,
    id: String,
    reason: String,
) -> CommandResult<Document> {
    with_db(&state, |db| {
        db.write(|tx| documents::rectify(tx, &id, &reason))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_reach_the_ui_with_code_field_and_reason() {
        let invalid = CommandError::from(Error::Invalid {
            field: "client_nif",
            code: "required",
        });
        assert_eq!(
            serde_json::to_value(&invalid).unwrap(),
            serde_json::json!({ "code": "invalid", "field": "client_nif", "reason": "required" })
        );
        let lease = CommandError::from(Error::LeaseNotHeld {
            holder: "movil".into(),
        });
        assert_eq!(
            serde_json::to_value(&lease).unwrap(),
            serde_json::json!({ "code": "lease_not_held", "holder": "movil" })
        );
        let rule = CommandError::from(Error::Rule("already_issued"));
        assert_eq!(rule.code, "already_issued");
    }

    #[test]
    fn a_locked_app_refuses_the_database() {
        let state = AppState {
            db: Mutex::new(Db::open_in_memory().unwrap()),
            locked: AtomicBool::new(true),
            blobs_dir: PathBuf::new(),
            export_dir: Mutex::new(None),
            saved: Mutex::default(),
        };
        assert_eq!(open_db(&state).err().unwrap().code, "locked");
        state.locked.store(false, Ordering::SeqCst);
        assert!(open_db(&state).is_ok());
    }
}
