//! `.opendocx.json` files for one document (PLAN §4, task 5.12).
//!
//! The file is `{ "format": "opendocx-document", "version": 1, "document": … }`
//! with the document exactly as stored: an issued invoice keeps its frozen
//! issuer and client data and its `content_hash`. Template files share the
//! envelope but are written and read by the UI (src/lib/export/opendocxFile.ts),
//! which checks the .docx inside.
//!
//! Import is checked first: a newer `version` is refused, amounts must add up
//! (a file edited by hand is refused) and an issued invoice must match its
//! `content_hash`. Then **nothing is ever overwritten or renumbered**:
//!
//! | In the file | Here | Result |
//! |---|---|---|
//! | any document | the same id with the same content | nothing is written (`already_present`) |
//! | an issued document (invoice, corrective invoice, numbered quote or delivery note) | — | a new **draft** with its client and lines, without number or dates (`copied_as_draft`); a local document with that id stays as it is; the same file opened again finds that draft |
//! | a draft | id free | the draft, same id (`added`) |
//! | a draft | id taken (other content, or deleted) | the draft with a new id (`added`) |
//! | a corrective invoice | its invoice is here and issued | a corrective draft of that invoice |
//! | a corrective invoice | its invoice is not here | refused (`rectified_invoice_missing`) |
//!
//! The client is linked by id, else by NIF, else added to the client book. A
//! client erased here (GDPR) is never brought back: the draft has no client.

use crate::db::WriteTx;
use crate::error::{Error, Result};
use crate::model::{ClientInput, DocKind, DocStatus, Document};
use crate::validate::validate_tax_id;
use crate::{clients, dates, documents, money, settings};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

pub const DOCUMENT_FORMAT: &str = "opendocx-document";
pub const TEMPLATE_FORMAT: &str = "opendocx-template";
pub const VERSION: u64 = 1;
/// Largest document file read (a document with hundreds of lines is far smaller).
pub const MAX_FILE_BYTES: usize = 5 * 1024 * 1024;
pub const MAX_LINES: usize = 500;
const MAX_TEXT_CHARS: usize = 10_000;

#[derive(Serialize, Deserialize)]
struct DocumentFile {
    format: String,
    version: u64,
    #[serde(default)]
    exported_at: String,
    #[serde(default)]
    app_version: String,
    document: Document,
}

/// What happened to an imported document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// A draft was added.
    Added,
    /// The file held an issued document: a new draft with its data was added.
    CopiedAsDraft,
    /// It was already here: nothing was written.
    AlreadyPresent,
}

/// How the client of the file was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientLink {
    /// The file has no client.
    None,
    /// The same client, or one with the same NIF, was already here.
    Linked,
    /// It was added to the client book.
    Added,
    /// Its data could not be saved (for example a wrong NIF): choose the client again.
    NotAdded,
    /// That client's data was erased here: it is not brought back.
    Erased,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DocumentImport {
    /// The local document to open.
    pub id: String,
    pub kind: DocKind,
    pub outcome: Outcome,
    /// Number of the document in the file, if it had one.
    pub number: Option<String>,
    pub client: ClientLink,
    /// The file's IRPF rate is not one of Ajustes: the draft has the default rate.
    pub irpf_changed: bool,
}

/// The `.opendocx.json` bytes of document `id`.
pub fn export_document(conn: &Connection, id: &str) -> Result<Vec<u8>> {
    let mut document = documents::get(conn, id)?;
    // Looked up when read, never stored.
    document.rectified_by = None;
    document.invoiced_in = None;
    let file = DocumentFile {
        format: DOCUMENT_FORMAT.to_owned(),
        version: VERSION,
        exported_at: chrono::Utc::now().to_rfc3339(),
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        document,
    };
    Ok(serde_json::to_vec_pretty(&file)?)
}

fn invalid() -> Error {
    Error::Rule("opendocx_file_invalid")
}

fn damaged() -> Error {
    Error::Rule("opendocx_file_damaged")
}

/// Reads and checks a document file (see the module documentation).
pub fn read_document_file(bytes: &[u8]) -> Result<Document> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(Error::Rule("opendocx_file_too_big"));
    }
    let value: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    match value.get("format").and_then(serde_json::Value::as_str) {
        Some(DOCUMENT_FORMAT) => {}
        Some(TEMPLATE_FORMAT) => return Err(Error::Rule("opendocx_file_is_template")),
        _ => return Err(invalid()),
    }
    match value.get("version").and_then(serde_json::Value::as_u64) {
        Some(version) if version > VERSION => return Err(Error::Rule("opendocx_file_too_new")),
        Some(1..) => {}
        _ => return Err(invalid()),
    }
    let file: DocumentFile = serde_json::from_value(value).map_err(|_| invalid())?;
    check(&file.document)?;
    Ok(file.document)
}

fn too_long(text: &str) -> bool {
    text.chars().count() > MAX_TEXT_CHARS
}

fn check(doc: &Document) -> Result<()> {
    let id_ok = !doc.id.trim().is_empty()
        && doc.id.len() <= 64
        && doc
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !id_ok
        || doc.lines.len() > MAX_LINES
        || too_long(&doc.notes)
        || too_long(&doc.legal_text)
        || doc.lines.iter().any(|line| too_long(&line.description))
    {
        return Err(invalid());
    }
    for date in [
        &doc.issue_date,
        &doc.operation_date,
        &doc.due_date,
        &doc.paid_at,
    ] {
        dates::clean("issue_date", date).map_err(|_| invalid())?;
    }
    // The amounts must be the ones opendocx computes: a file edited by hand is refused.
    let amounts = doc
        .lines
        .iter()
        .map(|line| money::line_amount(line.quantity_milli, line.unit_price_cents))
        .collect::<std::result::Result<Vec<i64>, _>>()
        .map_err(|_| damaged())?;
    if doc
        .lines
        .iter()
        .zip(&amounts)
        .any(|(line, amount)| line.amount_cents != *amount)
    {
        return Err(damaged());
    }
    let totals = money::totals(&amounts, doc.iva_bp, doc.irpf_bp).map_err(|_| damaged())?;
    let stated = (
        doc.base_cents,
        doc.iva_cents,
        doc.irpf_cents,
        doc.total_cents,
    );
    let computed = (
        totals.base_cents,
        totals.iva_cents,
        totals.irpf_cents,
        totals.total_cents,
    );
    if stated != computed {
        return Err(damaged());
    }
    if doc.status == DocStatus::Emitida
        && doc.kind.is_fiscal()
        && doc.content_hash.as_deref() != Some(documents::content_hash(doc)?.as_str())
    {
        return Err(damaged());
    }
    Ok(())
}

/// Imports a document file without overwriting or renumbering anything.
pub fn import_document(tx: &WriteTx<'_>, bytes: &[u8]) -> Result<DocumentImport> {
    let file = read_document_file(bytes)?;
    let issued = file.status == DocStatus::Emitida;
    let done = |id: String, outcome: Outcome, client: ClientLink| DocumentImport {
        id,
        kind: file.kind,
        outcome,
        number: file.display_number.clone(),
        client,
        irpf_changed: false,
    };

    // Already here: the same document, or the draft made from it last time.
    if let Ok(local) = documents::get(tx, &file.id) {
        if documents::content_hash(&local)? == documents::content_hash(&file)? {
            return Ok(done(local.id, Outcome::AlreadyPresent, ClientLink::None));
        }
    }
    if issued {
        let copy: Option<String> = tx
            .query_row(
                "SELECT id FROM documents WHERE source_id = ?1 AND deleted = 0 LIMIT 1",
                [&file.id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(id) = copy {
            return Ok(done(id, Outcome::AlreadyPresent, ClientLink::None));
        }
    }

    let mut doc = documents::blank(file.kind);
    let taken: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM documents WHERE id = ?1)",
        [&file.id],
        |row| row.get(0),
    )?;
    if issued {
        // Remembered so the same file is not added twice; not a local document.
        doc.source_id = Some(file.id.clone());
    } else {
        if !taken {
            doc.id = file.id.clone();
        }
        doc.issue_date = file.issue_date.clone();
        doc.operation_date = file.operation_date.clone();
        doc.due_date = file.due_date.clone();
    }
    doc.lines = file.lines.clone();
    for (index, line) in doc.lines.iter_mut().enumerate() {
        line.position = index as u32 + 1;
        line.description = line.description.trim().to_owned();
        if let Some(item) = &line.catalogue_item_id {
            let known: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM catalogue_items WHERE id = ?1 AND deleted = 0)",
                [item],
                |row| row.get(0),
            )?;
            if !known {
                line.catalogue_item_id = None;
            }
        }
    }
    doc.notes = file.notes.trim().to_owned();

    let mut irpf_changed = false;
    let client = if file.kind == DocKind::Rectificativa {
        // Same recipient and rates as the invoice it corrects, which must be here.
        let original = file
            .rectifies_id
            .as_deref()
            .and_then(|id| documents::get(tx, id).ok())
            .filter(|o| o.kind == DocKind::Factura && o.status == DocStatus::Emitida)
            .ok_or(Error::Rule("rectified_invoice_missing"))?;
        doc.rectifies_id = Some(original.id);
        doc.rectification_reason = file.rectification_reason.clone();
        doc.client_id = original.client_id;
        doc.client = original.client;
        doc.iva_mode = original.iva_mode;
        doc.iva_bp = original.iva_bp;
        doc.irpf_bp = original.irpf_bp;
        ClientLink::Linked
    } else {
        let (client_id, link) = link_client(tx, &file)?;
        doc.client_id = client_id;
        documents::refresh_client(tx, &mut doc)?;
        doc.iva_mode = file.iva_mode;
        let tax = settings::tax(tx)?;
        doc.iva_bp = tax.iva_bp(file.iva_mode);
        // Only the IRPF rates offered in Ajustes; any other becomes the default.
        if tax.irpf_options_bp.contains(&file.irpf_bp) {
            doc.irpf_bp = file.irpf_bp;
        } else {
            doc.irpf_bp = tax.irpf_default_bp;
            irpf_changed = true;
        }
        link
    };
    documents::recompute(&mut doc)?;
    documents::store(tx, &doc)?;
    let outcome = if issued {
        Outcome::CopiedAsDraft
    } else {
        Outcome::Added
    };
    Ok(DocumentImport {
        irpf_changed,
        ..done(doc.id, outcome, client)
    })
}

/// Finds or adds the client of `file` (see the module documentation).
fn link_client(tx: &WriteTx<'_>, file: &Document) -> Result<(Option<String>, ClientLink)> {
    if let Some(id) = &file.client_id {
        let row: Option<(bool, Option<i64>)> = tx
            .query_row(
                "SELECT deleted, erased_at FROM clients WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        match row {
            Some((false, None)) => return Ok((Some(id.clone()), ClientLink::Linked)),
            // Deleting a client erases its data too (privacy::ANONYMISE_CLIENT).
            Some(_) => return Ok((None, ClientLink::Erased)),
            None => {}
        }
    }
    let Some(snapshot) = file.client.as_ref().filter(|c| !c.name.trim().is_empty()) else {
        return Ok((None, ClientLink::None));
    };
    let nif = snapshot.nif.trim().to_uppercase();
    if !nif.is_empty() {
        let normalized = validate_tax_id(&nif).map_or(nif, |id| id.normalized);
        let same: Option<String> = tx
            .query_row(
                "SELECT id FROM clients WHERE deleted = 0 AND erased_at IS NULL AND upper(nif) = ?1
                 ORDER BY id LIMIT 1",
                [&normalized],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(id) = same {
            return Ok((Some(id), ClientLink::Linked));
        }
    }
    let input = ClientInput {
        name: snapshot.name.clone(),
        nif: snapshot.nif.clone(),
        address: snapshot.address.clone(),
        postal_code: snapshot.postal_code.clone(),
        city: snapshot.city.clone(),
        province: snapshot.province.clone(),
        country: snapshot.country.clone(),
        ..ClientInput::default()
    };
    match clients::save_client(tx, None, &input) {
        Ok(client) => Ok((Some(client.id), ClientLink::Added)),
        Err(Error::Invalid { .. }) => Ok((None, ClientLink::NotAdded)),
        Err(other) => Err(other),
    }
}
