//! Several delivery notes in one invoice, and how much money is owed.

use crate::db::WriteTx;
use crate::documents::{self, INVOICE_OF};
use crate::error::{Error, Result};
use crate::model::{DocKind, DocStatus, Document};
use crate::{dates, documents::get};
use rusqlite::Connection;
use serde::Serialize;

/// Most delivery notes in one invoice (a month of work has far fewer).
pub const MAX_NOTES: usize = 100;

/// A finished delivery note that no invoice includes yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PendingNote {
    pub id: String,
    pub display_number: String,
    pub issue_date: String,
    pub total_cents: i64,
}

/// The delivery notes of one client still to be invoiced, oldest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClientNotes {
    pub client_id: String,
    pub client_name: String,
    pub notes: Vec<PendingNote>,
}

/// Delivery notes still to be invoiced, by client name.
pub fn pending_notes(conn: &Connection) -> Result<Vec<ClientNotes>> {
    let mut statement = conn.prepare(&format!(
        "SELECT d.client_id, COALESCE(json_extract(d.client_snapshot_json, '$.name'), ''),
                d.id, d.display_number, d.issue_date, d.total_cents
         FROM documents d
         WHERE d.kind = 'albaran' AND d.status = 'emitida' AND d.deleted = 0 AND d.archived = 0
           AND d.client_id IS NOT NULL
           AND NOT EXISTS (SELECT 1 FROM documents i WHERE {INVOICE_OF})
         ORDER BY 2 COLLATE NOCASE, d.client_id, d.issue_date, d.number"
    ))?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            PendingNote {
                id: row.get(2)?,
                display_number: row.get(3)?,
                issue_date: row.get(4)?,
                total_cents: row.get(5)?,
            },
        ))
    })?;
    let mut clients: Vec<ClientNotes> = Vec::new();
    for row in rows {
        let (client_id, client_name, note) = row?;
        match clients.iter_mut().find(|c| c.client_id == client_id) {
            Some(client) => client.notes.push(note),
            None => clients.push(ClientNotes {
                client_id,
                client_name,
                notes: vec![note],
            }),
        }
    }
    Ok(clients)
}

/// One draft invoice with every line of these delivery notes. They must be
/// finished, of the same client, with the same taxes, and not invoiced yet.
/// Their numbers and dates go in the notes and the date of the last one is the
/// operation date (RD 1619/2012 art. 13: a summary invoice says when each
/// operation was done).
pub fn invoice_notes(tx: &WriteTx<'_>, ids: &[String]) -> Result<Document> {
    if ids.is_empty() || ids.len() > MAX_NOTES {
        return Err(Error::Rule("combine_none"));
    }
    let mut notes = ids
        .iter()
        .map(|id| get(tx, id))
        .collect::<Result<Vec<_>>>()?;
    notes.sort_by(|a, b| (&a.issue_date, a.number).cmp(&(&b.issue_date, b.number)));
    notes.dedup_by(|a, b| a.id == b.id);
    let Some(first) = notes.first() else {
        return Err(Error::Rule("combine_none"));
    };
    for note in &notes {
        if note.kind != DocKind::Albaran || note.status != DocStatus::Emitida {
            return Err(Error::Rule("combine_not_finished"));
        }
        if note.client_id.is_none() || note.client_id != first.client_id {
            return Err(Error::Rule("combine_other_client"));
        }
        if note.iva_mode != first.iva_mode || note.irpf_bp != first.irpf_bp {
            return Err(Error::Rule("combine_other_taxes"));
        }
        if note.invoiced_in.is_some() {
            return Err(Error::Rule("combine_already_invoiced"));
        }
    }
    let mut doc = documents::duplicate(tx, &first.id, Some(DocKind::Factura))?;
    let list = notes
        .iter()
        .map(|note| {
            format!(
                "{} ({})",
                note.display_number.as_deref().unwrap_or_default(),
                dates::display(note.issue_date.as_deref().unwrap_or_default())
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let title = if notes.len() == 1 {
        "Albarán incluido"
    } else {
        "Albaranes incluidos"
    };
    let mut text = vec![format!("{title}: {list}.")];
    for note in &notes {
        let own = note.notes.trim();
        if !own.is_empty() && !text.iter().any(|t| t == own) {
            text.push(own.to_owned());
        }
    }
    doc.notes = text.join("\n");
    doc.operation_date = notes.last().and_then(|note| note.issue_date.clone());
    doc.source_id = Some(
        notes
            .iter()
            .map(|note| note.id.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    );
    doc.lines = notes.iter().flat_map(|note| note.lines.clone()).collect();
    for (position, line) in (1u32..).zip(&mut doc.lines) {
        line.position = position;
    }
    documents::recompute(&mut doc)?;
    documents::store(tx, &doc)?;
    Ok(doc)
}

/// What the home screen says about money.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct MoneySummary {
    /// Still to be paid: unpaid invoices less what their corrective invoices took off.
    pub pending_cents: i64,
    pub pending_count: u32,
    /// Part of it past its due date.
    pub overdue_cents: i64,
    pub overdue_count: u32,
    pub year: i32,
    /// 1 to 4: the quarter `today` is in.
    pub quarter: u8,
    /// Invoiced in that quarter without VAT, corrective invoices included.
    pub quarter_base_cents: i64,
    pub quarter_iva_cents: i64,
    pub quarter_count: u32,
}

/// `today` is `YYYY-MM-DD`.
pub fn money_summary(conn: &Connection, today: &str) -> Result<MoneySummary> {
    dates::validate("today", today)?;
    let month: u8 = today[5..7].parse().unwrap_or(1);
    let quarter = (month - 1) / 3 + 1;
    let year = dates::year(today);
    let mut summary = MoneySummary {
        year,
        quarter,
        ..MoneySummary::default()
    };
    let mut unpaid = conn.prepare(
        "SELECT d.due_date, d.total_cents + COALESCE((SELECT sum(r.total_cents) FROM documents r
                 WHERE r.rectifies_id = d.id AND r.status = 'emitida' AND r.deleted = 0), 0)
         FROM documents d
         WHERE d.kind = 'factura' AND d.status = 'emitida' AND d.deleted = 0
           AND d.payment_status = 'pendiente'",
    )?;
    let rows = unpaid.query_map([], |row| {
        Ok((row.get::<_, Option<String>>(0)?, row.get::<_, i64>(1)?))
    })?;
    for row in rows {
        let (due, cents) = row?;
        if cents <= 0 {
            continue; // Cancelled by a corrective invoice.
        }
        summary.pending_cents += cents;
        summary.pending_count += 1;
        if due.is_some_and(|due| due.as_str() < today) {
            summary.overdue_cents += cents;
            summary.overdue_count += 1;
        }
    }
    let first_month = (quarter - 1) * 3 + 1;
    let (base, iva, count) = conn.query_row(
        "SELECT COALESCE(sum(base_cents), 0), COALESCE(sum(iva_cents), 0), count(*) FROM documents
         WHERE kind IN ('factura', 'rectificativa') AND status = 'emitida' AND deleted = 0
           AND issue_date >= ?1 AND issue_date <= ?2",
        (
            format!("{year}-{first_month:02}-01"),
            format!("{year}-{:02}-31", first_month + 2),
        ),
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    summary.quarter_base_cents = base;
    summary.quarter_iva_cents = iva;
    summary.quarter_count = count;
    Ok(summary)
}
