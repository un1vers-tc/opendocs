//! Commands for the everyday helpers: money on the home screen, several
//! delivery notes in one invoice, messages for the client, and the easy
//! actions of the spreadsheet. The rules are in `opendocx_core`.

use crate::commands::{open_db, AppState, CommandError};
use opendocx_core::billing::{self, ClientNotes, MoneySummary};
use opendocx_core::dates::today_local;
use opendocx_core::lists::{self, FromList, ListCell};
use opendocx_core::messages::{self, Channel, Message, Purpose};
use opendocx_core::model::{DocKind, Document};
use opendocx_core::sheet::{self, Edit, Sheet};
use tauri::{AppHandle, State};

type CommandResult<T> = Result<T, CommandError>;

#[tauri::command]
pub fn money_summary(state: State<'_, AppState>) -> CommandResult<MoneySummary> {
    Ok(billing::money_summary(
        open_db(&state)?.conn(),
        &today_local(),
    )?)
}

/// Finished delivery notes that no invoice includes yet, by client.
#[tauri::command]
pub fn pending_notes(state: State<'_, AppState>) -> CommandResult<Vec<ClientNotes>> {
    Ok(billing::pending_notes(open_db(&state)?.conn())?)
}

/// One draft invoice with the lines of these delivery notes.
#[tauri::command]
pub fn invoice_notes(state: State<'_, AppState>, ids: Vec<String>) -> CommandResult<Document> {
    let mut db = open_db(&state)?;
    Ok(db.write(|tx| billing::invoice_notes(tx, &ids))?)
}

/// The text proposed to send a document or to claim an unpaid invoice.
#[tauri::command]
pub fn document_message(
    state: State<'_, AppState>,
    id: String,
    purpose: Purpose,
) -> CommandResult<Message> {
    Ok(messages::message(
        open_db(&state)?.conn(),
        &id,
        purpose,
        &today_local(),
    )?)
}

/// Opens the e-mail program or WhatsApp with the text. opendocx sends nothing:
/// the user presses send there. Only `mailto:` and `wa.me` addresses, built here.
#[tauri::command]
pub fn open_message(
    app: AppHandle,
    state: State<'_, AppState>,
    channel: Channel,
    to: String,
    subject: String,
    body: String,
) -> CommandResult<()> {
    use tauri_plugin_opener::OpenerExt;
    drop(open_db(&state)?); // refused while the app is locked
    let link = messages::link(channel, &to, &subject, &body)?;
    if cfg!(windows) && link.len() > messages::MAX_WINDOWS_LINK {
        return Err(CommandError::code("message_link_too_long"));
    }
    app.opener().open_url(link, None::<&str>).map_err(|e| {
        eprintln!("opendocx: cannot open the message program: {e}");
        CommandError::code("no_message_program")
    })
}

/// A draft with the lines of a list of the spreadsheet.
#[tauri::command]
pub fn document_from_list(
    state: State<'_, AppState>,
    kind: DocKind,
    rows: Vec<Vec<ListCell>>,
) -> CommandResult<FromList> {
    let mut db = open_db(&state)?;
    Ok(db.write(|tx| lists::document(tx, kind, &rows))?)
}

/// The next empty line of the list `row` is in.
#[tauri::command]
pub fn sheet_add_line(state: State<'_, AppState>, sheet: Sheet, row: u32) -> CommandResult<Edit> {
    drop(open_db(&state)?);
    Ok(sheet::add_line(&sheet, row)?)
}

#[tauri::command]
pub fn sheet_remove_line(
    state: State<'_, AppState>,
    sheet: Sheet,
    row: u32,
    col: u32,
) -> CommandResult<Edit> {
    drop(open_db(&state)?);
    Ok(sheet::remove_line(&sheet, row, col)?)
}

/// Adds up the numbers of the selected block (`top`…`right`, both included).
#[tauri::command]
pub fn sheet_add_up(
    state: State<'_, AppState>,
    sheet: Sheet,
    top: u32,
    left: u32,
    bottom: u32,
    right: u32,
) -> CommandResult<Edit> {
    drop(open_db(&state)?);
    Ok(sheet::add_up(&sheet, top, left, bottom, right)?)
}
