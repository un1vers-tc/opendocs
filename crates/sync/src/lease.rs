//! The "talonario": who numbers invoices (docs/PLAN.md §5).
//!
//! - **Transfer** happens only inside a live session, after both sides have
//!   exchanged all their changes. The holder commits `holder = requester,
//!   epoch + 1` first and only then sends the lease and the invoice counters.
//!   If the link drops in between, nobody holds it until the next sync:
//!   two holders are impossible.
//! - **Forced recovery** (holder lost): this device takes the lease with
//!   `epoch + 1`, revokes the lost device and opens a new series with a
//!   recovery code (next letter B, C, … without A/P/R, plus this device's
//!   tag), so invoices the lost device issued without syncing cannot collide.
//!   The UI asks for a typed confirmation first.

use crate::error::{Error, Result};
use crate::identity;
use crate::rows::{self, Change};
use opendocx_core::db::Db;
use opendocx_core::model::Lease;
use opendocx_core::{audit, numbering, settings};
use rusqlite::Connection;

/// True if this device holds the invoice numbering.
pub fn holds(conn: &Connection, device_id: &str) -> Result<bool> {
    Ok(numbering::lease(conn)?.is_some_and(|lease| lease.holder_device == device_id))
}

/// The lease row and every invoice / corrective-invoice counter, as sent with a grant.
fn fiscal_rows(conn: &Connection) -> Result<(Change, Vec<Change>)> {
    let lease = rows::read(conn, rows::table("lease")?, "fiscal")?
        .ok_or(Error::Refused("installation_missing"))?;
    let counters =
        rows::changed_after(conn, rows::table("series_counters")?, i64::MIN, usize::MAX)?
            .into_iter()
            .filter(|c| {
                rows::text(&c.row, "series_code").is_some_and(|code| code.starts_with(['F', 'R']))
            })
            .collect();
    Ok((lease, counters))
}

/// Holder side of a transfer to `requester` (a paired device in a live
/// session). Commits before anything is sent.
pub(crate) fn grant(db: &mut Db, requester: &str) -> Result<(Change, Vec<Change>)> {
    crate::write(db, |tx| {
        let lease = numbering::lease(tx)?.ok_or(Error::Refused("installation_missing"))?;
        if lease.holder_device != tx.device_id() {
            return Err(Error::Refused("not_holder"));
        }
        if identity::peer_keys(tx, requester)?.is_none() {
            return Err(Error::Refused("not_paired"));
        }
        let stamp = tx.stamp()?;
        tx.execute(
            "UPDATE lease SET holder_device = ?1, epoch = epoch + 1, hlc = ?2, local_seq = ?3
             WHERE id = 'fiscal'",
            rusqlite::params![requester, stamp.hlc, stamp.seq],
        )?;
        audit::record(
            tx,
            "lease_transfer",
            None,
            serde_json::json!({ "to": requester, "epoch": lease.epoch + 1 }),
        )?;
        Ok(())
    })?;
    fiscal_rows(db.conn())
}

/// Letters of recovery codes, in order.
fn recovery_letters() -> impl Iterator<Item = char> {
    ('B'..='Z').filter(|c| !matches!(c, 'P' | 'R'))
}

/// The next recovery letter: after every letter any invoice series has used.
fn next_recovery_letter(conn: &Connection, current_suffix: &str) -> Result<char> {
    let mut statement = conn.prepare(
        "SELECT series_code FROM series_counters
         UNION SELECT series_code FROM documents WHERE series_code IS NOT NULL",
    )?;
    let codes = statement.query_map([], |row| row.get::<_, String>(0))?;
    let mut used = current_suffix.chars().next();
    for code in codes {
        let code = code?;
        if code.starts_with(['F', 'R']) {
            used = used.max(code.chars().nth(1));
        }
    }
    recovery_letters()
        .find(|letter| used.is_none_or(|used| *letter > used))
        .ok_or(Error::Refused("no_recovery_code_left"))
}

/// The recovery code: the next letter plus the device's tag (a tag no other
/// device has, so two recoveries never share a code).
fn suffix_for(conn: &Connection, lease: &Lease, device_id: &str) -> Result<String> {
    let letter = next_recovery_letter(conn, &lease.series_suffix)?;
    let tag = settings::next_device_tag(conn, device_id)?;
    Ok(format!("{letter}{tag}"))
}

/// The series code «Recuperar el talonario» would open on `device_id` now
/// (shown before confirming; nothing is written).
pub fn recovery_suffix(conn: &Connection, device_id: &str) -> Result<String> {
    let lease = numbering::lease(conn)?.ok_or(Error::Refused("installation_missing"))?;
    suffix_for(conn, &lease, device_id)
}

/// "Recuperar el talonario": this device takes the numbering from a lost
/// holder, revokes it and starts a new series. Returns the new lease.
pub fn recover(db: &mut Db, device_name: &str) -> Result<Lease> {
    crate::write(db, |tx| {
        let lease = numbering::lease(tx)?.ok_or(Error::Refused("installation_missing"))?;
        if lease.holder_device == tx.device_id() {
            return Err(Error::Refused("already_holder"));
        }
        let series_suffix = suffix_for(tx, &lease, tx.device_id())?;
        settings::register_device(tx, tx.device_id(), device_name)?;
        let recovered = Lease {
            holder_device: tx.device_id().to_owned(),
            epoch: lease.epoch + 1,
            series_suffix,
        };
        identity::revoke_in(tx, &lease.holder_device)?;
        let stamp = tx.stamp()?;
        tx.execute(
            "UPDATE lease SET holder_device = ?1, epoch = ?2, series_suffix = ?3, hlc = ?4,
               local_seq = ?5 WHERE id = 'fiscal'",
            rusqlite::params![
                recovered.holder_device,
                recovered.epoch,
                recovered.series_suffix,
                stamp.hlc,
                stamp.seq
            ],
        )?;
        audit::record(
            tx,
            "lease_recover",
            None,
            serde_json::json!({
                "lost": lease.holder_device,
                "epoch": recovered.epoch,
                "series_suffix": recovered.series_suffix,
            }),
        )?;
        Ok(recovered)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::LeaseMove;
    use crate::testutil::{self, Device};
    use opendocx_core::error::Error as CoreError;
    use opendocx_core::model::DocKind;

    fn issued_numbers(conn: &Connection) -> Vec<String> {
        let mut statement = conn
            .prepare("SELECT display_number FROM documents WHERE status = 'emitida' ORDER BY 1")
            .unwrap();
        let rows = statement.query_map([], |row| row.get(0)).unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    }

    fn issue_new(device: &mut Device, client_id: &str) -> opendocx_core::error::Result<String> {
        let draft = testutil::draft(device, DocKind::Factura, client_id);
        Ok(testutil::issue(device, &draft.id)?
            .display_number
            .unwrap_or_default())
    }

    #[test]
    fn recovery_series_cannot_collide_with_a_lost_holder() {
        let (mut pc, client_id) = testutil::pc();
        let mut phone = Device::new();
        testutil::pair(&mut pc, &mut phone);
        assert_eq!(issue_new(&mut pc, &client_id).unwrap(), "2026-001");

        // The phone brings the talonario over, issues offline and is lost.
        let (mine, theirs) = testutil::sync_wanting(&mut phone, &mut pc, true);
        assert_eq!(
            (mine.lease, theirs.lease),
            (LeaseMove::Received, LeaseMove::Given)
        );
        assert!(holds(phone.db.conn(), &phone.id()).unwrap());
        assert!(!holds(pc.db.conn(), &pc.id()).unwrap());
        assert_eq!(issue_new(&mut phone, &client_id).unwrap(), "2026-002");

        // "Recuperar el talonario" on the PC: new series, the phone is unlinked.
        assert_eq!(recovery_suffix(pc.db.conn(), &pc.id()).unwrap(), "B");
        let lease = recover(&mut pc.db, "PC de casa").unwrap();
        assert_eq!((lease.epoch, lease.series_suffix.as_str()), (3, "B"));
        assert_eq!(issue_new(&mut pc, &client_id).unwrap(), "B-2026-001");
        let (lost, _) = testutil::try_sync(&mut phone, &mut pc, false);
        assert_eq!(lost.unwrap_err().code(), "handshake_failed");

        // Found again: paired anew and synced. Nothing collides, one holder.
        testutil::pair(&mut pc, &mut phone);
        testutil::sync(&mut phone, &mut pc);
        testutil::sync(&mut phone, &mut pc);
        for device in [&pc, &phone] {
            let conn = device.db.conn();
            assert_eq!(issued_numbers(conn), ["2026-001", "2026-002", "B-2026-001"]);
            assert!(crate::merge::quarantined(conn).unwrap().is_empty());
            let lease = numbering::lease(conn).unwrap().unwrap();
            assert_eq!((lease.holder_device, lease.epoch), (pc.id(), 3));
        }
        assert!(matches!(
            issue_new(&mut phone, &client_id),
            Err(CoreError::LeaseNotHeld { .. })
        ));
        assert_eq!(issue_new(&mut pc, &client_id).unwrap(), "B-2026-002");
        // A second recovery (by the phone this time) moves to the next letter;
        // the preview shown before confirming is what it opens.
        let preview = recovery_suffix(phone.db.conn(), &phone.id()).unwrap();
        let next = recover(&mut phone.db, "Móvil").unwrap();
        assert_eq!(next.series_suffix, preview);
        assert_eq!(
            next.series_suffix,
            format!(
                "C{}",
                settings::device_tag(phone.db.conn(), &phone.id()).unwrap()
            )
        );
        assert!(
            recover(&mut phone.db, "Móvil").is_err(),
            "already the holder"
        );
    }

    #[test]
    fn equal_epochs_resolve_to_the_lower_device_id() {
        let row = |holder: &str, epoch: i64| {
            let mut row = rows::Row::new();
            row.insert("holder_device".into(), holder.into());
            row.insert("epoch".into(), epoch.into());
            row
        };
        assert!(crate::merge::lease_wins(&row("b", 3), &row("a", 2)));
        assert!(crate::merge::lease_wins(&row("a", 3), &row("b", 3)));
        assert!(!crate::merge::lease_wins(&row("b", 3), &row("a", 3)));
        assert!(!crate::merge::lease_wins(&row("a", 2), &row("b", 3)));
    }
}
