//! Document numbers (docs/PLAN.md §5).
//!
//! Rule: every counter has exactly one writer at any time.
//! - Invoices (`F`) and corrective invoices (`R`) are numbered only by the
//!   device that holds the lease (the "talonario").
//! - Quotes (`P`) and delivery notes (`A`) use a counter per device (series
//!   code + device tag), so they need no lease.
//!
//! Counters are per series and year and only move forward.

use crate::db::WriteTx;
use crate::error::{Error, Result};
use crate::model::{DocKind, Lease};
use rusqlite::{Connection, OptionalExtension};

/// Who holds the invoice numbering, if the installation exists.
pub fn lease(conn: &Connection) -> Result<Option<Lease>> {
    Ok(conn
        .query_row(
            "SELECT holder_device, epoch, series_suffix FROM lease WHERE id = 'fiscal'",
            [],
            |row| {
                Ok(Lease {
                    holder_device: row.get(0)?,
                    epoch: row.get(1)?,
                    series_suffix: row.get(2)?,
                })
            },
        )
        .optional()?)
}

/// Series code of a document kind. `lease_suffix` is the recovery code of the
/// lease ("" normally); `device_tag` is the tag of this device ("" for the first).
pub fn series_code(kind: DocKind, lease_suffix: &str, device_tag: &str) -> String {
    match kind {
        DocKind::Factura => format!("F{lease_suffix}"),
        DocKind::Rectificativa => format!("R{lease_suffix}"),
        DocKind::Presupuesto => format!("P{device_tag}"),
        DocKind::Albaran => format!("A{device_tag}"),
    }
}

/// Visible number: `2026-001` for invoices, `R-2026-001` for corrective
/// invoices, `P-2026-001` / `A-2026-001` for quotes and delivery notes, and
/// `B-2026-001` / `RB-2026-001` after a forced recovery with code `B`.
pub fn display_number(series_code: &str, year: i32, number: i64) -> String {
    match series_code.strip_prefix('F') {
        Some("") => format!("{year}-{number:03}"),
        Some(suffix) => format!("{suffix}-{year}-{number:03}"),
        None => format!("{series_code}-{year}-{number:03}"),
    }
}

/// Last issue date of a series and year, if it has issued anything.
pub fn last_issue_date(conn: &Connection, series_code: &str, year: i32) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT last_issue_date FROM series_counters WHERE id = ?1",
            [counter_id(series_code, year)],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten())
}

/// Number the next document of a series and year would get (nothing is taken).
pub fn peek_number(conn: &Connection, series_code: &str, year: i32) -> Result<i64> {
    let last: Option<i64> = conn
        .query_row(
            "SELECT last_number FROM series_counters WHERE id = ?1",
            [counter_id(series_code, year)],
            |row| row.get(0),
        )
        .optional()?;
    Ok(last.unwrap_or(0) + 1)
}

fn counter_id(series_code: &str, year: i32) -> String {
    format!("{series_code}:{year}")
}

/// Takes the next number of a series and year. With `keep_date_order`, the
/// issue date may not be earlier than the last one of the series (invoices
/// must be correlative in number and date).
pub(crate) fn take_number(
    tx: &WriteTx<'_>,
    series_code: &str,
    year: i32,
    issue_date: &str,
    keep_date_order: bool,
) -> Result<i64> {
    let id = counter_id(series_code, year);
    let current: Option<(i64, Option<String>)> = tx
        .query_row(
            "SELECT last_number, last_issue_date FROM series_counters WHERE id = ?1",
            [&id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let (last_number, last_date) = current.unwrap_or((0, None));
    let mut new_date = issue_date.to_owned();
    if let Some(last) = last_date {
        if last.as_str() > issue_date {
            if keep_date_order {
                return Err(Error::Invalid {
                    field: "issue_date",
                    code: "before_last_issue",
                });
            }
            new_date = last;
        }
    }
    let number = last_number + 1;
    let stamp = tx.stamp()?;
    tx.execute(
        "INSERT INTO series_counters (id, series_code, year, last_number, last_issue_date, hlc, local_seq)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (id) DO UPDATE SET last_number = excluded.last_number,
           last_issue_date = excluded.last_issue_date, hlc = excluded.hlc, local_seq = excluded.local_seq",
        rusqlite::params![id, series_code, year, number, new_date, stamp.hlc, stamp.seq],
    )?;
    Ok(number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_numbers_follow_the_spec() {
        assert_eq!(display_number("F", 2026, 1), "2026-001");
        assert_eq!(display_number("F", 2026, 1000), "2026-1000");
        assert_eq!(display_number("R", 2026, 12), "R-2026-012");
        assert_eq!(display_number("P", 2026, 3), "P-2026-003");
        assert_eq!(display_number("AM", 2027, 3), "AM-2027-003");
        assert_eq!(display_number("FB", 2026, 1), "B-2026-001");
        assert_eq!(display_number("RB", 2026, 1), "RB-2026-001");
    }

    #[test]
    fn series_codes_separate_kinds_devices_and_recoveries() {
        assert_eq!(series_code(DocKind::Factura, "", "M"), "F");
        assert_eq!(series_code(DocKind::Rectificativa, "B", "M"), "RB");
        assert_eq!(series_code(DocKind::Presupuesto, "B", ""), "P");
        assert_eq!(series_code(DocKind::Albaran, "", "M"), "AM");
    }
}
