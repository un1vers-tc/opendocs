//! Data-protection rights (GDPR): erase a client's personal data (art. 17)
//! and export everything the app holds (art. 20). Issued invoices keep their
//! client snapshot because the law obliges the contractor to keep them
//! (art. 17.3.b); see docs/PLAN.md §7.

use crate::db::{now_ms, Db, WriteTx};
use crate::error::{Error, Result};
use crate::model::DocumentFilter;
use crate::{audit, blobs, clients, documents, settings, templates};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Name that replaces an erased client in the client book.
pub const ERASED_NAME: &str = "Cliente suprimido";

/// What an erasure did, so the UI can tell the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ErasureReport {
    /// Drafts, quotes and delivery notes whose copy of the data was cleared.
    pub documents_cleared: usize,
    /// Issued invoices that keep the client's data by legal obligation.
    pub invoices_kept: usize,
}

const FISCAL_ISSUED: &str = "status = 'emitida' AND kind IN ('factura', 'rectificativa')";

/// SQL condition on `documents` (no alias): the documents that lose the data
/// of an erased client. Not an issued factura or rectificativa (the law keeps
/// them, art. 17.3.b), and not a pending rectificativa: it copies the
/// original invoice and the law may still oblige to issue it (RD 1619/2012
/// art. 15). Local erasure, sync and «Fusionar» all use this one rule.
pub const SCRUBBABLE_DOCS: &str =
    "NOT (status = 'emitida' AND kind IN ('factura', 'rectificativa'))
    AND NOT (kind = 'rectificativa' AND status = 'borrador' AND deleted = 0)";

/// Anonymises client `?1` (`?2` = name, `?3` = time) without touching sync columns.
pub const ANONYMISE_CLIENT: &str = "UPDATE clients SET name = ?2, nif = NULL, address = NULL,
    postal_code = NULL, city = NULL, province = NULL, country = 'ES', email = NULL,
    phone = NULL, notes = NULL, erased_at = COALESCE(erased_at, ?3)
    WHERE id = ?1";

/// Anonymises a client: the row keeps only "Cliente suprimido" and `erased_at`;
/// the copies in drafts, quotes and delivery notes are cleared; issued invoices
/// are not touched. One transaction, with an audit entry that holds no personal
/// data. Erasing an already erased client does nothing.
pub fn erase_client(tx: &WriteTx<'_>, id: &str) -> Result<ErasureReport> {
    erase_client_at(tx, id, now_ms() as i64)
}

/// [`erase_client`] with the erasure time `erased_at` (ms), for an erasure
/// made earlier that must be applied again (for example after «Restaurar»).
pub fn erase_client_at(tx: &WriteTx<'_>, id: &str, erased_at_ms: i64) -> Result<ErasureReport> {
    let erased_at: Option<Option<i64>> = tx
        .query_row("SELECT erased_at FROM clients WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()?;
    match erased_at {
        None => return Err(Error::NotFound("client")),
        Some(Some(_)) => {
            return Ok(ErasureReport {
                documents_cleared: 0,
                invoices_kept: count_invoices(tx, id)?,
            })
        }
        Some(None) => {}
    }
    let stamp = tx.stamp()?;
    tx.execute(
        ANONYMISE_CLIENT,
        rusqlite::params![id, ERASED_NAME, erased_at_ms],
    )?;
    tx.execute(
        "UPDATE clients SET hlc = ?2, local_seq = ?3 WHERE id = ?1",
        rusqlite::params![id, stamp.hlc, stamp.seq],
    )?;
    // Every document that may still change loses the client's data and link,
    // except a pending rectificativa ([`SCRUBBABLE_DOCS`]).
    let ids: Vec<String> = {
        let mut statement = tx.prepare(&format!(
            "SELECT id FROM documents WHERE client_id = ?1 AND {SCRUBBABLE_DOCS}"
        ))?;
        let rows = statement.query_map([id], |row| row.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for document in &ids {
        let stamp = tx.stamp()?;
        tx.execute(
            "UPDATE documents SET client_snapshot_json = NULL, client_id = NULL, hlc = ?2, local_seq = ?3
             WHERE id = ?1",
            rusqlite::params![document, stamp.hlc, stamp.seq],
        )?;
    }
    let report = ErasureReport {
        documents_cleared: ids.len(),
        invoices_kept: count_invoices(tx, id)?,
    };
    audit::record(
        tx,
        "client_erased",
        Some(id),
        serde_json::json!({
            "documents_cleared": report.documents_cleared,
            "invoices_kept": report.invoices_kept,
        }),
    )?;
    Ok(report)
}

/// After [`erase_client`]: removes the erased data from the write-ahead log
/// and from the copies taken before migrations. A copy that cannot be cleaned
/// is deleted: the live database is the one that counts.
pub fn erase_from_disk(db: &Db, id: &str) -> Result<()> {
    db.checkpoint()?;
    for path in db.snapshots()? {
        if scrub_snapshot(&path, id).is_err() {
            std::fs::remove_file(&path)?;
        }
    }
    Ok(())
}

fn scrub_snapshot(path: &Path, id: &str) -> Result<()> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "secure_delete", "ON")?;
    conn.execute(
        ANONYMISE_CLIENT,
        rusqlite::params![id, ERASED_NAME, now_ms() as i64],
    )?;
    conn.execute(
        &format!(
            "UPDATE documents SET client_snapshot_json = NULL, client_id = NULL
             WHERE client_id = ?1 AND NOT ({FISCAL_ISSUED})"
        ),
        [id],
    )?;
    conn.execute_batch("VACUUM")?;
    Ok(())
}

fn count_invoices(conn: &Connection, client_id: &str) -> Result<usize> {
    let count: i64 = conn.query_row(
        &format!(
            "SELECT COUNT(*) FROM documents WHERE client_id = ?1 AND deleted = 0 AND {FISCAL_ISSUED}"
        ),
        [client_id],
        |row| row.get(0),
    )?;
    Ok(usize::try_from(count).unwrap_or(0))
}

/// Writes everything the app holds into `dir` (created): `data.json` with the
/// issuer, settings, look, clients, catalogue, documents and templates; the
/// logos as `logo-<hash8>.png` and the Word templates under `plantillas/`
/// (`data.json` → `files` says which file holds each hash). Nothing is
/// encrypted; the UI warns about it.
pub fn export_all(conn: &Connection, blobs_dir: &Path, dir: &Path) -> Result<PathBuf> {
    let issuer = settings::issuer(conn)?;
    let ids: Vec<String> = conn
        .prepare("SELECT id FROM clients WHERE deleted = 0 ORDER BY name COLLATE NOCASE, id")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let client_rows = ids
        .iter()
        .map(|id| clients::get_client(conn, id))
        .collect::<Result<Vec<_>>>()?;
    let filter = DocumentFilter {
        include_archived: true,
        ..DocumentFilter::default()
    };
    let docs = documents::list(conn, &filter)?
        .iter()
        .map(|summary| documents::get(conn, &summary.id))
        .collect::<Result<Vec<_>>>()?;
    let template_rows = templates::list(conn)?;
    std::fs::create_dir_all(dir)?;

    // Files first, so data.json can say where each one went.
    let mut files = std::collections::BTreeMap::<String, String>::new();
    let logos: std::collections::BTreeSet<String> = issuer
        .iter()
        .chain(docs.iter().filter_map(|d| d.issuer.as_ref()))
        .filter_map(|i| i.logo_blob.clone())
        .collect();
    for hash in logos {
        let name = format!("logo-{}.png", &hash[..hash.len().min(8)]);
        if copy_blob(blobs_dir, &hash, &dir.join(&name))? {
            files.insert(hash, name);
        }
    }
    for template in &template_rows {
        let Some(hash) = template
            .tagged_blob
            .as_ref()
            .or(template.source_blob.as_ref())
        else {
            continue;
        };
        let folder = dir.join("plantillas");
        std::fs::create_dir_all(&folder)?;
        let docx = templates::dotx_file_name(Some(template)).replace(".dotx", ".docx");
        let Some(path) = templates::free_file_name(&folder, &docx) else {
            continue;
        };
        if copy_blob(blobs_dir, hash, &path)? {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
            files.insert(
                hash.clone(),
                format!("plantillas/{}", name.unwrap_or_default()),
            );
        }
    }

    let data = serde_json::json!({
        "format": "opendocx-export-1",
        "exported_at": chrono::Utc::now().to_rfc3339(),
        "issuer": issuer,
        "tax": settings::tax(conn)?,
        "invoice": settings::invoice(conn)?,
        "style": settings::style(conn)?,
        "clients": client_rows,
        "catalogue": clients::list_catalogue(conn)?,
        "documents": docs,
        "templates": template_rows,
        "files": files,
    });
    std::fs::write(dir.join("data.json"), serde_json::to_vec_pretty(&data)?)?;
    Ok(dir.to_path_buf())
}

/// Copies a stored file; `false` if it is missing on disk (that must not
/// block the export of the data).
fn copy_blob(blobs_dir: &Path, hash: &str, to: &Path) -> Result<bool> {
    match blobs::read(blobs_dir, hash) {
        Ok(bytes) => {
            std::fs::write(to, bytes)?;
            Ok(true)
        }
        Err(Error::NotFound(_)) => Ok(false),
        Err(other) => Err(other),
    }
}
