//! The change feed and the merge rules per entity (docs/PLAN.md §6).
//!
//! | Entity | Rule |
//! |---|---|
//! | settings | LWW per key by HLC; `device_registry` merges by union; `installation_id` never changes |
//! | clients | LWW per row; `erased_at` is sticky: erased data never comes back |
//! | catalogue_items, templates | LWW per row (a newer tombstone wins) |
//! | drafts, quotes, delivery notes | whole-row LWW; a finalised number is never undone |
//! | issued invoices | insert-only; only payment (LWW) and archived (sticky) change; a different `content_hash` or number is quarantined |
//! | series_counters | max(last_number), max(last_issue_date) |
//! | lease | higher epoch wins; equal epoch: the lower device id holds |
//! | audit_log, blobs | union |
//!
//! Remote rows go through the same database triggers as local writes; a row
//! that is refused lands in `sync_quarantine` and the rest of the batch goes on.

use crate::error::{Error, Result};
use crate::rows::{self, Change, Row, Table};
use opendocx_core::db::{now_ms, WriteTx};
use opendocx_core::error::Error as CoreError;
use opendocx_core::model::DeviceRegistry;
use opendocx_core::settings::{KEY_DEVICES, KEY_INSTALLATION};
use opendocx_core::{documents, privacy};
use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;

/// Rows per CHANGES message.
pub const BATCH_ROWS: usize = 200;

/// Up to `limit` rows of every synced table changed after `after`, in change order.
pub fn feed(conn: &Connection, after: i64, limit: usize) -> Result<Vec<Change>> {
    let mut changes = Vec::new();
    for table in &rows::TABLES {
        changes.extend(rows::changed_after(conn, table, after, limit)?);
    }
    changes.sort_by_key(|change| change.seq);
    changes.truncate(limit);
    Ok(changes)
}

/// What applying a batch did.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Applied {
    /// Rows that changed something here.
    pub changed: usize,
    /// Rows already known or older than ours.
    pub unchanged: usize,
    /// Rows refused and kept aside for the user to read.
    pub quarantined: usize,
}

impl std::ops::AddAssign for Applied {
    fn add_assign(&mut self, other: Applied) {
        self.changed += other.changed;
        self.unchanged += other.unchanged;
        self.quarantined += other.quarantined;
    }
}

enum Outcome {
    Changed,
    Unchanged,
    Quarantine(&'static str),
}

/// Applies a batch received from `peer` inside the caller's transaction.
/// Each row runs in its own savepoint, so a refused row is undone alone.
pub fn apply_batch(tx: &WriteTx<'_>, peer: &str, changes: &[Change]) -> Result<Applied> {
    let mut applied = Applied::default();
    for change in changes {
        // An unknown table or a row without key is a protocol error, not data.
        let table = rows::table(&change.table)?;
        rows::key(table, &change.row)?;
        tx.execute_batch("SAVEPOINT sync_row")?;
        let outcome = apply_row(tx, table, &change.row)
            .unwrap_or_else(|error| Outcome::Quarantine(reason(table, &change.row, &error)));
        match outcome {
            Outcome::Quarantine(reason) => {
                tx.execute_batch("ROLLBACK TO sync_row; RELEASE sync_row")?;
                quarantine(tx, peer, change, reason)?;
                applied.quarantined += 1;
            }
            Outcome::Changed => {
                tx.execute_batch("RELEASE sync_row")?;
                applied.changed += 1;
            }
            Outcome::Unchanged => {
                tx.execute_batch("RELEASE sync_row")?;
                applied.unchanged += 1;
            }
        }
    }
    Ok(applied)
}

fn reason(table: &Table, row: &Row, error: &Error) -> &'static str {
    match error {
        Error::Core(CoreError::Db(rusqlite::Error::SqliteFailure(failure, _)))
            if table.name == "documents"
                && failure.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
        {
            if is_issued_fiscal(row) {
                "number_collision"
            } else {
                "duplicate_number"
            }
        }
        Error::Core(CoreError::Db(_)) | Error::Io(_) => "rejected",
        other => other.code(),
    }
}

fn quarantine(tx: &WriteTx<'_>, peer: &str, change: &Change, reason: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO sync_quarantine (at, peer, table_name, row_json, reason) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            now_ms() as i64,
            peer,
            change.table,
            serde_json::to_string(&change.row)?,
            reason
        ],
    )?;
    Ok(())
}

/// A row kept aside by sync, for the alert the user must read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Quarantined {
    pub id: i64,
    pub at: i64,
    pub peer: String,
    pub table_name: String,
    pub reason: String,
    pub seen: bool,
    /// Number of the refused document (`2026-001`, `PB-2026-003`…), so the
    /// user can tell the gestor which one.
    pub display_number: Option<String>,
}

impl Quarantined {
    /// True if this alert stops invoices from being issued until it is read.
    pub fn blocks_issuing(&self) -> bool {
        documents::BLOCKING_SYNC_REASONS.contains(&self.reason.as_str())
    }
}

/// Rows refused by sync, newest first.
pub fn quarantined(conn: &Connection) -> Result<Vec<Quarantined>> {
    let mut statement = conn.prepare(
        "SELECT id, at, peer, table_name, reason, seen, row_json FROM sync_quarantine
         ORDER BY id DESC",
    )?;
    let rows = statement.query_map([], |row| {
        let table_name: String = row.get(3)?;
        let display_number = if table_name == "documents" {
            serde_json::from_str::<Value>(&row.get::<_, String>(6)?)
                .ok()
                .and_then(|json| json.get("display_number")?.as_str().map(str::to_owned))
                .filter(|number| !number.is_empty())
        } else {
            None
        };
        Ok(Quarantined {
            id: row.get(0)?,
            at: row.get(1)?,
            peer: row.get(2)?,
            table_name,
            reason: row.get(4)?,
            seen: row.get(5)?,
            display_number,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The user has read the alert (issuing invoices is allowed again).
pub fn mark_seen(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("UPDATE sync_quarantine SET seen = 1 WHERE id = ?1", [id])?;
    Ok(())
}

fn hlc(row: &Row) -> &str {
    rows::text(row, "hlc").unwrap_or("")
}

fn newer(remote: &Row, local: &Row) -> bool {
    hlc(remote) > hlc(local)
}

fn max_hlc<'a>(a: &'a Row, b: &'a Row) -> &'a str {
    opendocx_core::hlc::max(hlc(a), hlc(b))
}

fn apply_row(tx: &WriteTx<'_>, table: &Table, remote: &Row) -> Result<Outcome> {
    let key = rows::key(table, remote)?;
    let local = rows::read(tx, table, key)?.map(|change| change.row);
    match table.name {
        "settings" => merge_setting(tx, table, key, local, remote),
        "clients" => merge_client(tx, table, key, local, remote),
        "documents" => merge_document(tx, table, key, local, remote),
        "series_counters" => merge_counter(tx, table, key, local, remote),
        "lease" => merge_lease(tx, table, local, remote),
        "blobs" | "audit_log" => match local {
            Some(_) => Ok(Outcome::Unchanged),
            None => {
                rows::upsert(tx, table, remote)?;
                Ok(Outcome::Changed)
            }
        },
        _ => lww(tx, table, local.as_ref(), remote),
    }
}

fn lww(tx: &WriteTx<'_>, table: &Table, local: Option<&Row>, remote: &Row) -> Result<Outcome> {
    match local {
        Some(local) if !newer(remote, local) => Ok(Outcome::Unchanged),
        _ => {
            rows::upsert(tx, table, remote)?;
            Ok(Outcome::Changed)
        }
    }
}

fn registry(row: &Row) -> Option<DeviceRegistry> {
    rows::text(row, "value_json").and_then(|json| serde_json::from_str(json).ok())
}

fn merge_setting(
    tx: &WriteTx<'_>,
    table: &Table,
    key: &str,
    local: Option<Row>,
    remote: &Row,
) -> Result<Outcome> {
    let Some(local) = local else {
        rows::upsert(tx, table, remote)?;
        return Ok(Outcome::Changed);
    };
    match key {
        KEY_INSTALLATION
            if rows::text(&local, "value_json") != rows::text(remote, "value_json") =>
        {
            Ok(Outcome::Quarantine("different_installation"))
        }
        KEY_DEVICES => {
            let (Some(mine), Some(theirs)) = (registry(&local), registry(remote)) else {
                return Ok(Outcome::Quarantine("bad_row"));
            };
            // Union; on the same device the entry of the newer row wins.
            let mut merged = mine.clone();
            if newer(remote, &local) {
                merged.extend(theirs);
            } else {
                for (device, entry) in theirs {
                    merged.entry(device).or_insert(entry);
                }
            }
            if merged == mine {
                return Ok(Outcome::Unchanged);
            }
            let mut row = remote.clone();
            row.insert("value_json".into(), serde_json::to_string(&merged)?.into());
            row.insert("hlc".into(), max_hlc(&local, remote).into());
            row.insert("deleted".into(), 0.into());
            rows::upsert(tx, table, &row)?;
            Ok(Outcome::Changed)
        }
        _ => lww(tx, table, Some(&local), remote),
    }
}

fn is_erased(row: &Row) -> bool {
    !matches!(row.get("erased_at"), None | Some(Value::Null))
}

/// Clears the client's data from every document that may still change
/// (drafts, quotes, delivery notes; not a pending rectificativa), as erasing
/// on this device does ([`privacy::SCRUBBABLE_DOCS`]).
fn scrub_documents(tx: &WriteTx<'_>, client_id: &str) -> Result<()> {
    let ids: Vec<String> = {
        let mut statement = tx.prepare(&format!(
            "SELECT id FROM documents WHERE client_id = ?1 AND {}",
            privacy::SCRUBBABLE_DOCS
        ))?;
        let rows = statement.query_map([client_id], |row| row.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for id in ids {
        let stamp = tx.stamp()?;
        tx.execute(
            "UPDATE documents SET client_snapshot_json = NULL, client_id = NULL, hlc = ?2, local_seq = ?3
             WHERE id = ?1",
            rusqlite::params![id, stamp.hlc, stamp.seq],
        )?;
    }
    Ok(())
}

fn merge_client(
    tx: &WriteTx<'_>,
    table: &Table,
    key: &str,
    local: Option<Row>,
    remote: &Row,
) -> Result<Outcome> {
    let Some(local) = local else {
        rows::upsert(tx, table, remote)?;
        if is_erased(remote) {
            scrub_documents(tx, key)?;
        }
        return Ok(Outcome::Changed);
    };
    match (is_erased(&local), is_erased(remote)) {
        // Erased here: personal data never comes back; only a newer tombstone counts.
        (true, false) => {
            let deletes =
                rows::int(remote, "deleted") == Some(1) && rows::int(&local, "deleted") != Some(1);
            if !(deletes && newer(remote, &local)) {
                return Ok(Outcome::Unchanged);
            }
            tx.execute(
                "UPDATE clients SET deleted = 1, hlc = ?2, local_seq = ?3 WHERE id = ?1",
                rusqlite::params![key, hlc(remote), tx.next_seq()?],
            )?;
            tx.observe_hlc(hlc(remote))?;
            Ok(Outcome::Changed)
        }
        // Erased there: the erasure wins over any edit, older or newer.
        (false, true) => {
            let mut row = remote.clone();
            row.insert("hlc".into(), max_hlc(&local, remote).into());
            let deleted = rows::int(&local, "deleted").max(rows::int(remote, "deleted"));
            row.insert("deleted".into(), deleted.unwrap_or(0).into());
            rows::upsert(tx, table, &row)?;
            scrub_documents(tx, key)?;
            Ok(Outcome::Changed)
        }
        _ => lww(tx, table, Some(&local), remote),
    }
}

fn is_issued_fiscal(row: &Row) -> bool {
    rows::text(row, "status") == Some("emitida")
        && matches!(rows::text(row, "kind"), Some("factura" | "rectificativa"))
}

/// True if the stored issued invoice matches its own `content_hash`.
fn hash_matches(tx: &WriteTx<'_>, id: &str) -> bool {
    documents::get(tx, id)
        .ok()
        .and_then(|doc| {
            let computed = documents::content_hash(&doc).ok()?;
            Some(doc.content_hash.as_deref() == Some(computed.as_str()))
        })
        .unwrap_or(false)
}

/// After a draft, quote or delivery note arrived: if its client was erased
/// here, its copy of the client's data is cleared again (a pending
/// rectificativa keeps it, [`privacy::SCRUBBABLE_DOCS`]).
fn scrub_if_client_erased(tx: &WriteTx<'_>, remote: &Row) -> Result<()> {
    if is_issued_fiscal(remote) {
        return Ok(());
    }
    if let Some(client_id) = rows::text(remote, "client_id") {
        let erased: Option<i64> = tx
            .query_row(
                "SELECT erased_at FROM clients WHERE id = ?1",
                [client_id],
                |row| row.get(0),
            )
            .unwrap_or(None);
        if erased.is_some() {
            scrub_documents(tx, client_id)?;
        }
    }
    Ok(())
}

/// The only columns of an issued invoice that may differ between copies
/// (the database triggers allow the same ones, plus `local_seq`).
const MUTABLE: [&str; 4] = ["payment_status", "paid_at", "archived", "hlc"];

fn merge_document(
    tx: &WriteTx<'_>,
    table: &Table,
    key: &str,
    local: Option<Row>,
    remote: &Row,
) -> Result<Outcome> {
    let remote_issued = is_issued_fiscal(remote);
    let Some(local) = local else {
        rows::upsert(tx, table, remote)?;
        if remote_issued && !hash_matches(tx, key) {
            return Ok(Outcome::Quarantine("content_hash_mismatch"));
        }
        scrub_if_client_erased(tx, remote)?;
        return Ok(Outcome::Changed);
    };

    if is_issued_fiscal(&local) {
        // Issued here: never overwritten.
        if !remote_issued {
            return Ok(if newer(remote, &local) {
                Outcome::Quarantine("edited_after_issue")
            } else {
                Outcome::Unchanged
            });
        }
        let diverges = local.iter().any(|(column, value)| {
            !MUTABLE.contains(&column.as_str()) && remote.get(column) != Some(value)
        });
        if diverges {
            return Ok(Outcome::Quarantine("content_hash_mismatch"));
        }
        // Only the payment (last writer wins) and the archive flag (sticky) change.
        let source = if newer(remote, &local) {
            remote
        } else {
            &local
        };
        let payment_status = source.get("payment_status").cloned().unwrap_or(Value::Null);
        let paid_at = source.get("paid_at").cloned().unwrap_or(Value::Null);
        let archived = rows::int(&local, "archived")
            .max(rows::int(remote, "archived"))
            .unwrap_or(0);
        if local.get("payment_status") == Some(&payment_status)
            && local.get("paid_at") == Some(&paid_at)
            && rows::int(&local, "archived") == Some(archived)
        {
            return Ok(Outcome::Unchanged);
        }
        tx.execute(
            "UPDATE documents SET payment_status = ?2, paid_at = ?3, archived = ?4, hlc = ?5,
               local_seq = ?6 WHERE id = ?1",
            rusqlite::params![
                key,
                payment_status.as_str(),
                paid_at.as_str(),
                archived,
                max_hlc(&local, remote),
                tx.next_seq()?
            ],
        )?;
        tx.observe_hlc(hlc(remote))?;
        return Ok(Outcome::Changed);
    }

    let outcome = if remote_issued {
        // Issuing is final: it replaces the draft whatever the clocks say.
        rows::upsert(tx, table, remote)?;
        if !hash_matches(tx, key) {
            return Ok(Outcome::Quarantine("content_hash_mismatch"));
        }
        Outcome::Changed
    } else if rows::text(&local, "status") == Some("emitida")
        && rows::text(remote, "status") != Some("emitida")
    {
        // A finalised quote or delivery note never goes back to draft.
        if newer(remote, &local) {
            Outcome::Quarantine("edited_after_issue")
        } else {
            Outcome::Unchanged
        }
    } else {
        lww(tx, table, Some(&local), remote)?
    };
    if matches!(outcome, Outcome::Changed) {
        scrub_if_client_erased(tx, remote)?;
    }
    Ok(outcome)
}

fn merge_counter(
    tx: &WriteTx<'_>,
    table: &Table,
    key: &str,
    local: Option<Row>,
    remote: &Row,
) -> Result<Outcome> {
    let Some(local) = local else {
        rows::upsert(tx, table, remote)?;
        return Ok(Outcome::Changed);
    };
    let last_number = rows::int(&local, "last_number").max(rows::int(remote, "last_number"));
    let last_date =
        rows::text(&local, "last_issue_date").max(rows::text(remote, "last_issue_date"));
    if last_number == rows::int(&local, "last_number")
        && last_date == rows::text(&local, "last_issue_date")
    {
        return Ok(Outcome::Unchanged);
    }
    tx.execute(
        "UPDATE series_counters SET last_number = ?2, last_issue_date = ?3, hlc = ?4, local_seq = ?5
         WHERE id = ?1",
        rusqlite::params![key, last_number, last_date, max_hlc(&local, remote), tx.next_seq()?],
    )?;
    tx.observe_hlc(hlc(remote))?;
    Ok(Outcome::Changed)
}

/// Whether a remote lease row beats ours: higher epoch, or the same epoch
/// held by a lower device id (the other holder stops issuing; their series
/// codes differ, so nothing collides).
pub(crate) fn lease_wins(remote: &Row, local: &Row) -> bool {
    let (remote_epoch, local_epoch) = (rows::int(remote, "epoch"), rows::int(local, "epoch"));
    remote_epoch > local_epoch
        || (remote_epoch == local_epoch
            && rows::text(remote, "holder_device") < rows::text(local, "holder_device"))
}

fn merge_lease(
    tx: &WriteTx<'_>,
    table: &Table,
    local: Option<Row>,
    remote: &Row,
) -> Result<Outcome> {
    match local {
        Some(local) if !lease_wins(remote, &local) => Ok(Outcome::Unchanged),
        _ => {
            rows::upsert(tx, table, remote)?;
            Ok(Outcome::Changed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil;
    use opendocx_core::model::DocKind;

    fn apply(device: &mut testutil::Device, row: Row) -> Applied {
        let change = Change {
            table: "documents".into(),
            seq: 1,
            row,
        };
        crate::write(&mut device.db, |tx| apply_batch(tx, "peer", &[change])).unwrap()
    }

    #[test]
    fn issued_invoices_are_never_overwritten_and_conflicts_block_issuing() {
        let (mut pc, client_id) = testutil::pc();
        let draft = testutil::draft(&mut pc, DocKind::Factura, &client_id);
        let invoice = testutil::issue(&mut pc, &draft.id).unwrap();
        let table = rows::table("documents").unwrap();
        let original = rows::read(pc.db.conn(), table, &invoice.id)
            .unwrap()
            .unwrap()
            .row;

        // A newer copy with another total: refused, the invoice is unchanged.
        let mut forged = original.clone();
        forged.insert("total_cents".into(), 1.into());
        forged.insert("hlc".into(), "9999999999999-0000-ffffffff".into());
        assert_eq!(apply(&mut pc, forged).quarantined, 1);
        // Another invoice claiming the same number.
        let mut twin = original.clone();
        twin.insert("id".into(), "other-id".into());
        assert_eq!(apply(&mut pc, twin).quarantined, 1);
        // A new invoice whose content does not match its hash.
        let mut damaged = original.clone();
        damaged.insert("id".into(), "third-id".into());
        damaged.insert("number".into(), 77.into());
        assert_eq!(apply(&mut pc, damaged).quarantined, 1);
        assert_eq!(documents::get(pc.db.conn(), &invoice.id).unwrap(), invoice);
        assert!(documents::get(pc.db.conn(), "other-id").is_err());
        let reasons: Vec<String> = quarantined(pc.db.conn())
            .unwrap()
            .into_iter()
            .map(|q| q.reason)
            .collect();
        assert_eq!(
            reasons,
            [
                "content_hash_mismatch",
                "number_collision",
                "content_hash_mismatch"
            ]
        );
        // Each alert says which number it is about, and all of them block.
        for alert in quarantined(pc.db.conn()).unwrap() {
            assert_eq!(alert.display_number.as_deref(), Some("2026-001"));
            assert!(alert.blocks_issuing());
        }

        // Issuing waits until the user has read the alerts.
        let next = testutil::draft(&mut pc, DocKind::Factura, &client_id);
        let blocked = testutil::issue(&mut pc, &next.id).unwrap_err();
        assert_eq!(blocked.code(), "sync_conflict_unread");
        for alert in quarantined(pc.db.conn()).unwrap() {
            mark_seen(pc.db.conn(), alert.id).unwrap();
        }
        assert_eq!(
            testutil::issue(&mut pc, &next.id)
                .unwrap()
                .display_number
                .as_deref(),
            Some("2026-002")
        );

        // Payment and archive still merge; the same copy again changes nothing.
        let mut paid = original.clone();
        paid.insert("payment_status".into(), "pagada".into());
        paid.insert("paid_at".into(), "2026-03-04".into());
        paid.insert("archived".into(), 1.into());
        paid.insert("hlc".into(), "9999999999999-0000-ffffffff".into());
        assert_eq!(apply(&mut pc, paid.clone()).changed, 1);
        assert_eq!(apply(&mut pc, paid).unchanged, 1);
        let mut older = original;
        older.insert("archived".into(), 0.into());
        assert_eq!(apply(&mut pc, older).unchanged, 1, "archived is sticky");
        let stored = documents::get(pc.db.conn(), &invoice.id).unwrap();
        assert!(stored.archived);
        assert_eq!(stored.paid_at.as_deref(), Some("2026-03-04"));
    }

    #[test]
    fn a_pending_rectificativa_keeps_an_erased_client_through_sync() {
        let (mut pc, client_id) = testutil::pc();
        let mut phone = testutil::Device::new();
        testutil::pair(&mut pc, &mut phone);
        let draft = testutil::draft(&mut pc, DocKind::Factura, &client_id);
        let invoice = testutil::issue(&mut pc, &draft.id).unwrap();
        let corrective = pc
            .db
            .write(|tx| documents::rectify(tx, &invoice.id, "Precio mal puesto"))
            .unwrap();
        let quote = testutil::draft(&mut pc, DocKind::Presupuesto, &client_id);
        testutil::sync(&mut phone, &mut pc);

        // The PC erases the client; the erasure travels both ways and back.
        pc.db
            .write(|tx| opendocx_core::clients::delete_client(tx, &client_id))
            .unwrap();
        testutil::sync(&mut phone, &mut pc);
        testutil::sync(&mut phone, &mut pc);
        for device in [&pc, &phone] {
            let conn = device.db.conn();
            let kept = documents::get(conn, &corrective.id).unwrap();
            assert_eq!(kept.client, corrective.client);
            assert!(documents::get(conn, &quote.id).unwrap().client.is_none());
            let erased: Option<i64> = conn
                .query_row(
                    "SELECT erased_at FROM clients WHERE id = ?1",
                    [&client_id],
                    |row| row.get(0),
                )
                .unwrap();
            assert!(erased.is_some());
        }
        let issued = testutil::issue(&mut pc, &corrective.id).unwrap();
        assert_eq!(issued.display_number.as_deref(), Some("R-2026-001"));
        assert_eq!(issued.client, corrective.client);
    }
}
