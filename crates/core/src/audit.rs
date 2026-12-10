//! Append-only log of the operations that matter for traceability (issue,
//! rectify, archive, lease changes…). It is a local record for the user, not
//! a compliance feature.

use crate::db::{new_id, now_ms, WriteTx};
use crate::error::Result;

pub fn record(
    tx: &WriteTx<'_>,
    action: &str,
    entity_id: Option<&str>,
    details: serde_json::Value,
) -> Result<()> {
    let seq = tx.next_seq()?;
    tx.execute(
        "INSERT INTO audit_log (id, at, device, action, entity_id, details_json, local_seq)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![
            new_id(),
            now_ms() as i64,
            tx.device_id(),
            action,
            entity_id,
            details.to_string(),
            seq
        ],
    )?;
    Ok(())
}
