//! Invoices, corrective invoices, quotes and delivery notes.
//!
//! Life cycle: a document is a draft (`borrador`) until it is issued
//! (`emitida`). Issuing gives it a number and freezes the issuer and client
//! data. An issued invoice or corrective invoice can never be edited or
//! deleted (also enforced by triggers in the database); it can be cancelled
//! with a corrective invoice, marked as paid, or archived.

use crate::db::{new_id, now_ms, WriteTx};
use crate::error::{Error, Result};
use crate::model::{
    ClientSnapshot, DocKind, DocStatus, Document, DocumentFilter, DocumentInput, DocumentSummary,
    InvoicedIn, Issuer, IvaMode, Line, LineInput, PaymentStatus,
};
use crate::{audit, clients, dates, money, numbering, settings};
use rusqlite::{named_params, Connection, OptionalExtension, Row};
use serde::de::DeserializeOwned;
use serde::Serialize;
use sha2::{Digest, Sha256};

const COLUMNS: &str = "id, kind, status, series_code, year, number, display_number, issue_date, \
    operation_date, due_date, client_id, client_snapshot_json, issuer_snapshot_json, iva_mode, \
    iva_bp, irpf_bp, lines_json, base_cents, iva_cents, irpf_cents, total_cents, legal_text, \
    notes, payment_status, paid_at, rectifies_id, rectification_reason, source_id, template_id, \
    ready_to_issue, archived, issued_at, issued_by_device, content_hash, footer_text";

/// Something that stops a document from being issued. `field` names the form
/// field and `code` the reason; the UI turns both into a plain message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub field: &'static str,
    pub code: &'static str,
}

/// Seam for a future, separate module that must act when an invoice is issued
/// (for example Verifactu). Nothing uses it today.
pub trait IssueHook {
    fn on_issue(&self, tx: &WriteTx<'_>, document: &Document) -> Result<()>;
}

/// The default hook: does nothing.
pub struct NoHook;

impl IssueHook for NoHook {
    fn on_issue(&self, _tx: &WriteTx<'_>, _document: &Document) -> Result<()> {
        Ok(())
    }
}

fn json_column<T: DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<T>> {
    match row.get::<_, Option<String>>(index)? {
        None => Ok(None),
        Some(text) => serde_json::from_str(&text).map(Some).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(
                index,
                rusqlite::types::Type::Text,
                Box::new(e),
            )
        }),
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Document> {
    Ok(Document {
        id: row.get(0)?,
        kind: row.get(1)?,
        status: row.get(2)?,
        series_code: row.get(3)?,
        year: row.get(4)?,
        number: row.get(5)?,
        display_number: row.get(6)?,
        issue_date: row.get(7)?,
        operation_date: row.get(8)?,
        due_date: row.get(9)?,
        client_id: row.get(10)?,
        client: json_column(row, 11)?,
        issuer: json_column(row, 12)?,
        iva_mode: row.get(13)?,
        iva_bp: row.get(14)?,
        irpf_bp: row.get(15)?,
        lines: json_column(row, 16)?.unwrap_or_default(),
        base_cents: row.get(17)?,
        iva_cents: row.get(18)?,
        irpf_cents: row.get(19)?,
        total_cents: row.get(20)?,
        legal_text: row.get(21)?,
        notes: row.get(22)?,
        payment_status: row.get(23)?,
        paid_at: row.get(24)?,
        rectifies_id: row.get(25)?,
        rectification_reason: row.get(26)?,
        source_id: row.get(27)?,
        template_id: row.get(28)?,
        ready_to_issue: row.get(29)?,
        archived: row.get(30)?,
        issued_at: row.get(31)?,
        issued_by_device: row.get(32)?,
        content_hash: row.get(33)?,
        footer_text: row.get(34)?,
        rectified_by: None,
        invoiced_in: None,
    })
}

/// Number of the first issued rectificativa of document `id`, if any.
const RECTIFIED_BY: &str = "SELECT r.display_number FROM documents r
     WHERE r.rectifies_id = ?1 AND r.status = 'emitida' AND r.deleted = 0
     ORDER BY r.number LIMIT 1";

/// Condition for `i` to be an invoice made from document `d`. An invoice that
/// was corrected does not count: the work may have to be invoiced again.
/// `source_id` has several ids, separated by a space, in an invoice made from
/// several delivery notes (`billing::invoice_notes`).
pub(crate) const INVOICE_OF: &str = "instr(' ' || i.source_id || ' ', ' ' || d.id || ' ') > 0 AND i.kind = 'factura' AND i.deleted = 0
     AND d.kind IN ('presupuesto', 'albaran')
     AND NOT EXISTS (SELECT 1 FROM documents r
                      WHERE r.rectifies_id = i.id AND r.status = 'emitida' AND r.deleted = 0)";

pub fn get(conn: &Connection, id: &str) -> Result<Document> {
    let mut doc = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM documents WHERE id = ?1 AND deleted = 0"),
            [id],
            from_row,
        )
        .optional()?
        .ok_or(Error::NotFound("document"))?;
    doc.rectified_by = conn
        .query_row(RECTIFIED_BY, [id], |row| row.get(0))
        .optional()?;
    // An issued invoice is named before a draft.
    doc.invoiced_in = conn
        .query_row(
            &format!(
                "SELECT i.id, i.display_number FROM documents d JOIN documents i ON {INVOICE_OF}
                 WHERE d.id = ?1 ORDER BY i.number IS NULL, i.year, i.number, i.id LIMIT 1"
            ),
            [id],
            |row| {
                Ok(InvoicedIn {
                    id: row.get(0)?,
                    display_number: row.get(1)?,
                })
            },
        )
        .optional()?;
    Ok(doc)
}

/// Documents for the list screen: drafts first, then newest first.
pub fn list(conn: &Connection, filter: &DocumentFilter) -> Result<Vec<DocumentSummary>> {
    let mut statement = conn.prepare(&format!(
        "SELECT d.id, d.kind, d.status, d.display_number, d.issue_date, d.due_date,
                COALESCE(json_extract(d.client_snapshot_json, '$.name'), ''),
                d.total_cents, d.payment_status, d.archived, d.ready_to_issue,
                (SELECT r.display_number FROM documents r
                  WHERE r.rectifies_id = d.id AND r.status = 'emitida' AND r.deleted = 0
                  ORDER BY r.number LIMIT 1),
                EXISTS (SELECT 1 FROM documents i WHERE {INVOICE_OF})
         FROM documents d
         WHERE d.deleted = 0
           AND (?1 IS NULL OR d.kind = ?1)
           AND (?2 IS NULL OR d.status = ?2)
           AND (?3 IS NULL OR d.payment_status = ?3)
           AND (?4 OR d.archived = 0)
         ORDER BY d.status = 'borrador' DESC, d.issue_date DESC, d.number DESC, d.id DESC"
    ))?;
    let rows = statement.query_map(
        rusqlite::params![
            filter.kind,
            filter.status,
            filter.payment,
            filter.include_archived
        ],
        |row| {
            Ok(DocumentSummary {
                id: row.get(0)?,
                kind: row.get(1)?,
                status: row.get(2)?,
                display_number: row.get(3)?,
                issue_date: row.get(4)?,
                due_date: row.get(5)?,
                client_name: row.get(6)?,
                total_cents: row.get(7)?,
                payment_status: row.get(8)?,
                archived: row.get(9)?,
                ready_to_issue: row.get(10)?,
                rectified_by: row.get(11)?,
                invoiced: row.get(12)?,
            })
        },
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Inserts or fully rewrites a document row. Never used on an issued invoice.
pub(crate) fn store(tx: &WriteTx<'_>, doc: &Document) -> Result<()> {
    let placeholders: Vec<String> = COLUMNS.split(", ").map(|c| format!(":{c}")).collect();
    let updates: Vec<String> = COLUMNS
        .split(", ")
        .skip(1)
        .map(|c| format!("{c} = excluded.{c}"))
        .collect();
    let sql = format!(
        "INSERT INTO documents ({COLUMNS}, hlc, local_seq, deleted)
         VALUES ({}, :hlc, :local_seq, 0)
         ON CONFLICT (id) DO UPDATE SET {}, hlc = excluded.hlc, local_seq = excluded.local_seq",
        placeholders.join(", "),
        updates.join(", ")
    );
    let stamp = tx.stamp()?;
    let client_json = doc.client.as_ref().map(serde_json::to_string).transpose()?;
    let issuer_json = doc.issuer.as_ref().map(serde_json::to_string).transpose()?;
    tx.execute(
        &sql,
        named_params! {
            ":id": doc.id,
            ":kind": doc.kind,
            ":status": doc.status,
            ":series_code": doc.series_code,
            ":year": doc.year,
            ":number": doc.number,
            ":display_number": doc.display_number,
            ":issue_date": doc.issue_date,
            ":operation_date": doc.operation_date,
            ":due_date": doc.due_date,
            ":client_id": doc.client_id,
            ":client_snapshot_json": client_json,
            ":issuer_snapshot_json": issuer_json,
            ":iva_mode": doc.iva_mode,
            ":iva_bp": doc.iva_bp,
            ":irpf_bp": doc.irpf_bp,
            ":lines_json": serde_json::to_string(&doc.lines)?,
            ":base_cents": doc.base_cents,
            ":iva_cents": doc.iva_cents,
            ":irpf_cents": doc.irpf_cents,
            ":total_cents": doc.total_cents,
            ":legal_text": doc.legal_text,
            ":notes": doc.notes,
            ":payment_status": doc.payment_status,
            ":paid_at": doc.paid_at,
            ":rectifies_id": doc.rectifies_id,
            ":rectification_reason": doc.rectification_reason,
            ":source_id": doc.source_id,
            ":template_id": doc.template_id,
            ":ready_to_issue": doc.ready_to_issue,
            ":archived": doc.archived,
            ":issued_at": doc.issued_at,
            ":issued_by_device": doc.issued_by_device,
            ":content_hash": doc.content_hash,
            ":footer_text": doc.footer_text,
            ":hlc": stamp.hlc,
            ":local_seq": stamp.seq,
        },
    )?;
    Ok(())
}

pub(crate) fn blank(kind: DocKind) -> Document {
    Document {
        id: new_id(),
        kind,
        status: DocStatus::Borrador,
        series_code: None,
        year: None,
        number: None,
        display_number: None,
        issue_date: None,
        operation_date: None,
        due_date: None,
        client_id: None,
        client: None,
        issuer: None,
        iva_mode: IvaMode::General,
        iva_bp: 0,
        irpf_bp: 0,
        lines: Vec::new(),
        base_cents: 0,
        iva_cents: 0,
        irpf_cents: 0,
        total_cents: 0,
        legal_text: String::new(),
        notes: String::new(),
        payment_status: PaymentStatus::Pendiente,
        paid_at: None,
        rectifies_id: None,
        rectification_reason: None,
        source_id: None,
        template_id: None,
        ready_to_issue: false,
        archived: false,
        issued_at: None,
        issued_by_device: None,
        content_hash: None,
        footer_text: None,
        rectified_by: None,
        invoiced_in: None,
    }
}

fn compute_lines(inputs: &[LineInput]) -> Result<Vec<Line>> {
    inputs
        .iter()
        .enumerate()
        .map(|(index, input)| {
            Ok(Line {
                position: index as u32 + 1,
                catalogue_item_id: input.catalogue_item_id.clone(),
                description: input.description.trim().to_owned(),
                quantity_milli: input.quantity_milli,
                unit: input.unit,
                unit_price_cents: input.unit_price_cents,
                amount_cents: money::line_amount(input.quantity_milli, input.unit_price_cents)?,
            })
        })
        .collect()
}

/// Recomputes every line amount and the totals from quantities, prices and rates.
pub(crate) fn recompute(doc: &mut Document) -> Result<()> {
    for line in &mut doc.lines {
        line.amount_cents = money::line_amount(line.quantity_milli, line.unit_price_cents)?;
    }
    let amounts: Vec<i64> = doc.lines.iter().map(|line| line.amount_cents).collect();
    let totals = money::totals(&amounts, doc.iva_bp, doc.irpf_bp)?;
    doc.base_cents = totals.base_cents;
    doc.iva_cents = totals.iva_cents;
    doc.irpf_cents = totals.irpf_cents;
    doc.total_cents = totals.total_cents;
    Ok(())
}

/// Copies the current data of the document's client into its snapshot.
pub(crate) fn refresh_client(conn: &Connection, doc: &mut Document) -> Result<()> {
    doc.client = match &doc.client_id {
        None => None,
        Some(id) => match clients::get_client(conn, id) {
            Ok(client) if client.erased_at.is_none() => Some(ClientSnapshot::from(&client.data)),
            // The client was deleted or erased: keep what the document already has.
            Ok(_) | Err(Error::NotFound(_)) => doc.client.take(),
            Err(other) => return Err(other),
        },
    };
    Ok(())
}

/// Creates an empty draft with the default tax options.
pub fn create(tx: &WriteTx<'_>, kind: DocKind) -> Result<Document> {
    if kind == DocKind::Rectificativa {
        return Err(Error::Rule("corrective_needs_original"));
    }
    let tax = settings::tax(tx)?;
    let mut doc = blank(kind);
    doc.iva_bp = tax.iva_bp(IvaMode::General);
    doc.irpf_bp = tax.irpf_default_bp;
    store(tx, &doc)?;
    Ok(doc)
}

/// Saves the editable fields of a draft (or of a finalised quote or delivery
/// note) and recomputes amounts and totals.
pub fn save(tx: &WriteTx<'_>, id: &str, input: &DocumentInput) -> Result<Document> {
    let mut doc = get(tx, id)?;
    if doc.kind.is_fiscal() && doc.status == DocStatus::Emitida {
        return Err(Error::Immutable);
    }
    doc.issue_date = dates::clean("issue_date", &input.issue_date)?;
    doc.operation_date = dates::clean("operation_date", &input.operation_date)?;
    doc.due_date = dates::clean("due_date", &input.due_date)?;
    if let Some(year) = doc.year {
        // A numbered quote or delivery note stays in the year of its number.
        if doc.issue_date.as_deref().map(dates::year) != Some(year) {
            return Err(Error::Invalid {
                field: "issue_date",
                code: "wrong_year",
            });
        }
    }
    if doc.kind == DocKind::Rectificativa {
        // Same recipient and tax rates as the invoice it corrects.
        doc.rectification_reason = input
            .rectification_reason
            .as_deref()
            .map(str::trim)
            .filter(|reason| !reason.is_empty())
            .map(str::to_owned);
    } else {
        doc.client_id = input.client_id.clone();
        doc.iva_mode = input.iva_mode;
        doc.iva_bp = settings::tax(tx)?.iva_bp(input.iva_mode);
        doc.irpf_bp = input.irpf_bp;
    }
    refresh_client(tx, &mut doc)?;
    doc.lines = compute_lines(&input.lines)?;
    doc.notes = input.notes.trim().to_owned();
    doc.ready_to_issue = input.ready_to_issue && doc.status == DocStatus::Borrador;
    recompute(&mut doc)?;
    store(tx, &doc)?;
    Ok(doc)
}

/// Deletes a draft, or a quote or delivery note. Issued invoices are refused.
pub fn delete(tx: &WriteTx<'_>, id: &str) -> Result<()> {
    let doc = get(tx, id)?;
    if doc.kind.is_fiscal() && doc.status == DocStatus::Emitida {
        return Err(Error::Immutable);
    }
    let stamp = tx.stamp()?;
    tx.execute(
        "UPDATE documents SET deleted = 1, hlc = ?2, local_seq = ?3 WHERE id = ?1",
        (id, &stamp.hlc, stamp.seq),
    )?;
    Ok(())
}

fn missing(text: &str) -> bool {
    text.trim().is_empty()
}

/// Problems of draft `id` with its client's current data, the way
/// [`issue`] will see them.
pub fn problems_now(conn: &Connection, id: &str, today: &str) -> Result<Vec<Problem>> {
    let mut doc = get(conn, id)?;
    if doc.status == DocStatus::Borrador {
        refresh_client(conn, &mut doc)?;
    }
    issue_problems(conn, &doc, today)
}

/// Everything that stops `doc` from being issued today, in form order.
/// An empty list means it can be issued (if this device holds the numbering).
pub fn issue_problems(conn: &Connection, doc: &Document, today: &str) -> Result<Vec<Problem>> {
    let mut problems = Vec::new();
    let mut add = |field, code| problems.push(Problem { field, code });

    if doc.status != DocStatus::Borrador {
        add("status", "already_issued");
        return Ok(problems);
    }
    match settings::issuer(conn)? {
        None => add("issuer", "required"),
        Some(issuer) => {
            if missing(&issuer.legal_name) || missing(&issuer.nif) || missing(&issuer.address) {
                add("issuer", "required");
            }
        }
    }
    match &doc.client {
        None => add("client", "required"),
        Some(client) => {
            if missing(&client.name) {
                add("client", "required");
            }
            // Safest reading of RD 1619/2012 art. 6: a full invoice names the
            // recipient with NIF and address.
            if doc.kind.is_fiscal() {
                if missing(&client.nif) {
                    add("client_nif", "required");
                }
                if missing(&client.address) {
                    add("client_address", "required");
                } else if is_spain(&client.country)
                    && (missing(&client.postal_code) || missing(&client.city))
                {
                    // A Spanish address needs its postal code and town too.
                    add("client_address", "incomplete");
                }
            }
        }
    }
    if doc.lines.is_empty() {
        add("lines", "required");
    }
    if doc.lines.iter().any(|line| missing(&line.description)) {
        add("lines", "description_required");
    }
    if doc.lines.iter().any(|line| line.quantity_milli == 0) {
        add("lines", "quantity_required");
    }
    // A negative invoice is a correction without the art. 15 reference:
    // that has to go through a rectificativa.
    if doc.kind == DocKind::Factura && doc.total_cents < 0 {
        add("lines", "negative_total");
    }

    let issue_date = doc.issue_date.as_deref().unwrap_or(today);
    if issue_date > today {
        add("issue_date", "future_date");
    }
    if let Some(due) = &doc.due_date {
        if due.as_str() < issue_date {
            add("due_date", "before_issue_date");
        }
    }
    if doc.kind.is_fiscal() {
        if let Some(lease) = numbering::lease(conn)? {
            let series = numbering::series_code(doc.kind, &lease.series_suffix, "");
            let last = numbering::last_issue_date(conn, &series, dates::year(issue_date))?;
            if last.is_some_and(|last| last.as_str() > issue_date) {
                add("issue_date", "before_last_issue");
            }
        }
    }
    if doc.kind == DocKind::Rectificativa {
        let original = doc.rectifies_id.as_deref().map(|id| get(conn, id));
        match original {
            Some(Ok(original))
                if original.kind == DocKind::Factura && original.status == DocStatus::Emitida =>
            {
                if original
                    .issue_date
                    .as_deref()
                    .is_some_and(|original_date| issue_date < original_date)
                {
                    add("issue_date", "before_original");
                }
            }
            _ => add("rectifies", "required"),
        }
        if doc.rectification_reason.as_deref().is_none_or(missing) {
            add("rectification_reason", "required");
        }
    }
    Ok(problems)
}

/// True for an empty country (the default) or Spain written in any usual way.
fn is_spain(country: &str) -> bool {
    let country = country.trim().to_lowercase();
    ["", "españa", "espana", "es", "spain"].contains(&country.as_str())
}

/// Legal wording printed on the document: reverse charge, reduced VAT note
/// and, for corrective invoices, the reference to the original and the reason.
fn legal_text(conn: &Connection, doc: &Document) -> Result<String> {
    let tax = settings::tax(conn)?;
    let mut parts: Vec<String> = Vec::new();
    if let (DocKind::Rectificativa, Some(original_id)) = (doc.kind, &doc.rectifies_id) {
        let original = get(conn, original_id)?;
        parts.push(format!(
            "Rectifica la factura {} de fecha {}. Motivo: {}",
            original.display_number.unwrap_or_default(),
            dates::display(original.issue_date.as_deref().unwrap_or_default()),
            doc.rectification_reason
                .as_deref()
                .unwrap_or_default()
                .trim()
        ));
    }
    match doc.iva_mode {
        IvaMode::Isp => parts.push(tax.isp_legend),
        IvaMode::Reducido if !tax.reducido_note.is_empty() => parts.push(tax.reducido_note),
        _ => {}
    }
    Ok(parts.join("\n"))
}

/// SHA-256 of the fiscal content of an issued invoice. It lets sync detect a
/// corrupted or diverging copy. It is not chained and is not a compliance feature.
pub fn content_hash(doc: &Document) -> Result<String> {
    #[derive(Serialize)]
    struct Fiscal<'a> {
        id: &'a str,
        kind: DocKind,
        display_number: &'a Option<String>,
        issue_date: &'a Option<String>,
        operation_date: &'a Option<String>,
        client: &'a Option<ClientSnapshot>,
        issuer: &'a Option<Issuer>,
        iva_mode: IvaMode,
        iva_bp: u32,
        irpf_bp: u32,
        lines: &'a [Line],
        base_cents: i64,
        iva_cents: i64,
        irpf_cents: i64,
        total_cents: i64,
        legal_text: &'a str,
        rectifies_id: &'a Option<String>,
        rectification_reason: &'a Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        footer_text: &'a Option<String>,
    }
    let bytes = serde_json::to_vec(&Fiscal {
        id: &doc.id,
        kind: doc.kind,
        display_number: &doc.display_number,
        issue_date: &doc.issue_date,
        operation_date: &doc.operation_date,
        client: &doc.client,
        issuer: &doc.issuer,
        iva_mode: doc.iva_mode,
        iva_bp: doc.iva_bp,
        irpf_bp: doc.irpf_bp,
        lines: &doc.lines,
        base_cents: doc.base_cents,
        iva_cents: doc.iva_cents,
        irpf_cents: doc.irpf_cents,
        total_cents: doc.total_cents,
        legal_text: &doc.legal_text,
        rectifies_id: &doc.rectifies_id,
        rectification_reason: &doc.rectification_reason,
        footer_text: &doc.footer_text,
    })?;
    Ok(Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// The number `doc` would get if it were issued now, for the confirmation
/// message. `None` when this device cannot number it (invoice numbering held
/// by another device, or no installation).
pub fn preview_number(conn: &Connection, doc: &Document, today: &str) -> Result<Option<String>> {
    let series = if doc.kind.is_fiscal() {
        match numbering::lease(conn)? {
            Some(lease) if lease.holder_device == device_id(conn)? => {
                numbering::series_code(doc.kind, &lease.series_suffix, "")
            }
            _ => return Ok(None),
        }
    } else {
        let tag = settings::device_tag(conn, &device_id(conn)?)?;
        numbering::series_code(doc.kind, "", &tag)
    };
    let year = dates::year(doc.issue_date.as_deref().unwrap_or(today));
    let number = numbering::peek_number(conn, &series, year)?;
    Ok(Some(numbering::display_number(&series, year, number)))
}

/// Sync quarantine reasons that stop invoices from being issued until the
/// user has read them (docs/PLAN.md §6): a diverging copy of an issued
/// invoice, or the same number on two different invoices.
pub const BLOCKING_SYNC_REASONS: [&str; 2] = ["content_hash_mismatch", "number_collision"];

/// Number of unread sync conflicts that block issuing.
pub fn unread_sync_conflicts(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT count(*) FROM sync_quarantine WHERE seen = 0 AND reason IN (?1, ?2)",
        BLOCKING_SYNC_REASONS,
        |row| row.get(0),
    )?)
}

fn device_id(conn: &Connection) -> Result<String> {
    Ok(conn.query_row(
        "SELECT value FROM local_meta WHERE key = 'device_id'",
        [],
        |row| row.get(0),
    )?)
}

/// Issues an invoice or corrective invoice, or finalises a quote or delivery
/// note: gives it the next number and freezes issuer and client data.
/// `today` is the current local date (`YYYY-MM-DD`).
pub fn issue(tx: &WriteTx<'_>, id: &str, today: &str) -> Result<Document> {
    issue_with_hook(tx, id, today, &NoHook)
}

pub fn issue_with_hook(
    tx: &WriteTx<'_>,
    id: &str,
    today: &str,
    hook: &dyn IssueHook,
) -> Result<Document> {
    dates::validate("today", today)?;
    let mut doc = get(tx, id)?;
    refresh_client(tx, &mut doc)?;

    // Only the holder of the numbering may issue invoices.
    let series = if doc.kind.is_fiscal() {
        let lease = numbering::lease(tx)?.ok_or(Error::Rule("installation_missing"))?;
        if lease.holder_device != tx.device_id() {
            return Err(Error::LeaseNotHeld {
                holder: lease.holder_device,
            });
        }
        if unread_sync_conflicts(tx)? > 0 {
            return Err(Error::Rule("sync_conflict_unread"));
        }
        numbering::series_code(doc.kind, &lease.series_suffix, "")
    } else {
        let tag = settings::device_tag(tx, tx.device_id())?;
        numbering::series_code(doc.kind, "", &tag)
    };

    if let Some(problem) = issue_problems(tx, &doc, today)?.first() {
        return Err(match problem.code {
            "already_issued" => Error::Rule("already_issued"),
            code => Error::Invalid {
                field: problem.field,
                code,
            },
        });
    }

    let issue_date = doc.issue_date.clone().unwrap_or_else(|| today.to_owned());
    let year = dates::year(&issue_date);
    let number = numbering::take_number(tx, &series, year, &issue_date, doc.kind.is_fiscal())?;

    if doc.kind != DocKind::Rectificativa {
        doc.iva_bp = settings::tax(tx)?.iva_bp(doc.iva_mode);
    }
    recompute(&mut doc)?;
    doc.issuer = settings::issuer(tx)?;
    doc.legal_text = legal_text(tx, &doc)?;
    let invoice_settings = settings::invoice(tx)?;
    // The payment term in Ajustes proposes the due date when none was typed.
    if doc.due_date.is_none() && doc.kind.is_fiscal() {
        doc.due_date = invoice_settings
            .payment_terms_days
            .map(|days| dates::add_days(&issue_date, days));
    }
    doc.footer_text = Some(invoice_settings.footer_note);
    doc.status = DocStatus::Emitida;
    doc.display_number = Some(numbering::display_number(&series, year, number));
    doc.series_code = Some(series);
    doc.year = Some(year);
    doc.number = Some(number);
    doc.issue_date = Some(issue_date);
    doc.ready_to_issue = false;
    doc.issued_at = Some(now_ms() as i64);
    doc.issued_by_device = Some(tx.device_id().to_owned());
    if doc.kind.is_fiscal() {
        doc.content_hash = Some(content_hash(&doc)?);
    }
    store(tx, &doc)?;

    let action = if doc.kind == DocKind::Rectificativa {
        "rectify"
    } else {
        "issue"
    };
    audit::record(
        tx,
        action,
        Some(&doc.id),
        serde_json::json!({ "number": doc.display_number, "kind": doc.kind }),
    )?;
    hook.on_issue(tx, &doc)?;
    Ok(doc)
}

/// Marks an issued invoice as paid or pending. `paid_at` is the payment date.
pub fn set_payment(
    tx: &WriteTx<'_>,
    id: &str,
    status: PaymentStatus,
    paid_at: Option<&str>,
) -> Result<Document> {
    set_payment_on(tx, id, status, paid_at, &dates::today_local())
}

/// [`set_payment`] with today's date given: the payment date can be neither
/// before the invoice date nor after `today`.
pub fn set_payment_on(
    tx: &WriteTx<'_>,
    id: &str,
    status: PaymentStatus,
    paid_at: Option<&str>,
    today: &str,
) -> Result<Document> {
    let doc = get(tx, id)?;
    if doc.kind != DocKind::Factura || doc.status != DocStatus::Emitida {
        return Err(Error::Rule("not_an_issued_invoice"));
    }
    let paid_at = match (status, paid_at) {
        (PaymentStatus::Pendiente, _) => None,
        (PaymentStatus::Pagada, Some(date)) => {
            dates::validate("paid_at", date)?;
            if doc
                .issue_date
                .as_deref()
                .is_some_and(|issued| date < issued)
            {
                return Err(Error::Invalid {
                    field: "paid_at",
                    code: "before_issue_date",
                });
            }
            if date > today {
                return Err(Error::Invalid {
                    field: "paid_at",
                    code: "after_today",
                });
            }
            Some(date.to_owned())
        }
        (PaymentStatus::Pagada, None) => None,
    };
    let stamp = tx.stamp()?;
    tx.execute(
        "UPDATE documents SET payment_status = ?2, paid_at = ?3, hlc = ?4, local_seq = ?5 WHERE id = ?1",
        rusqlite::params![id, status, paid_at, stamp.hlc, stamp.seq],
    )?;
    get(tx, id)
}

/// Archives a document (hides it from the default list) or brings it back.
pub fn set_archived(tx: &WriteTx<'_>, id: &str, archived: bool) -> Result<Document> {
    get(tx, id)?;
    let stamp = tx.stamp()?;
    tx.execute(
        "UPDATE documents SET archived = ?2, hlc = ?3, local_seq = ?4 WHERE id = ?1",
        rusqlite::params![id, archived, stamp.hlc, stamp.seq],
    )?;
    if archived {
        audit::record(tx, "archive", Some(id), serde_json::json!({}))?;
    }
    get(tx, id)
}

/// New draft with the same client and lines. `as_kind` changes the kind, for
/// example to turn a quote into an invoice.
pub fn duplicate(tx: &WriteTx<'_>, id: &str, as_kind: Option<DocKind>) -> Result<Document> {
    let source = get(tx, id)?;
    let kind = as_kind.unwrap_or(source.kind);
    if kind == DocKind::Rectificativa || source.kind == DocKind::Rectificativa {
        return Err(Error::Rule("corrective_needs_original"));
    }
    let mut doc = blank(kind);
    doc.source_id = Some(source.id);
    doc.client_id = source.client_id;
    doc.client = source.client;
    doc.iva_mode = source.iva_mode;
    doc.iva_bp = settings::tax(tx)?.iva_bp(source.iva_mode);
    doc.irpf_bp = source.irpf_bp;
    doc.lines = source.lines;
    doc.notes = source.notes;
    doc.template_id = source.template_id;
    // An issued invoice keeps an erased client's data by law; a new draft must not.
    let gone = match &doc.client_id {
        Some(client) => match clients::get_client(tx, client) {
            Ok(found) => found.erased_at.is_some(),
            Err(Error::NotFound(_)) => true,
            Err(other) => return Err(other),
        },
        None => false,
    };
    if gone {
        doc.client_id = None;
        doc.client = None;
    }
    refresh_client(tx, &mut doc)?;
    recompute(&mut doc)?;
    store(tx, &doc)?;
    Ok(doc)
}

/// Starts a corrective invoice for an issued invoice: a draft with every line
/// negated (rectification by differences). Issued as it is, it cancels the
/// original; the user can also edit the lines to correct only part of it.
pub fn rectify(tx: &WriteTx<'_>, original_id: &str, reason: &str) -> Result<Document> {
    let original = get(tx, original_id)?;
    if original.kind != DocKind::Factura || original.status != DocStatus::Emitida {
        return Err(Error::Rule("not_an_issued_invoice"));
    }
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(Error::Invalid {
            field: "rectification_reason",
            code: "required",
        });
    }
    let mut doc = blank(DocKind::Rectificativa);
    doc.rectifies_id = Some(original.id);
    doc.rectification_reason = Some(reason.to_owned());
    doc.client_id = original.client_id;
    doc.client = original.client;
    doc.iva_mode = original.iva_mode;
    doc.iva_bp = original.iva_bp;
    doc.irpf_bp = original.irpf_bp;
    doc.lines = original.lines;
    for line in &mut doc.lines {
        line.quantity_milli = -line.quantity_milli;
    }
    doc.template_id = original.template_id;
    recompute(&mut doc)?;
    store(tx, &doc)?;
    Ok(doc)
}
