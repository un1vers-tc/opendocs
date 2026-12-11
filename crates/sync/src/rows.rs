//! Generic access to the synced tables (docs/PLAN.md §4). Only the tables in
//! [`TABLES`] can ever be read for, or written from, a peer: local tables
//! (secrets, devices, device settings…) cannot leak.
//!
//! A row travels as a JSON object of column → value. `local_seq` never
//! travels: it is this device's own change counter.

use crate::error::{Error, Result};
use opendocx_core::db::WriteTx;
use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub type Row = Map<String, Value>;

/// One changed row of a synced table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub table: String,
    /// Sender's `local_seq` of the row (its position in the sender's feed).
    pub seq: i64,
    pub row: Row,
}

/// A synced table and its primary-key column.
#[derive(Debug, PartialEq, Eq)]
pub struct Table {
    pub name: &'static str,
    pub key: &'static str,
}

/// The allowlist of synced tables.
pub const TABLES: [Table; 9] = [
    Table {
        name: "settings",
        key: "key",
    },
    Table {
        name: "clients",
        key: "id",
    },
    Table {
        name: "catalogue_items",
        key: "id",
    },
    Table {
        name: "templates",
        key: "id",
    },
    Table {
        name: "blobs",
        key: "hash",
    },
    Table {
        name: "documents",
        key: "id",
    },
    Table {
        name: "series_counters",
        key: "id",
    },
    Table {
        name: "lease",
        key: "id",
    },
    Table {
        name: "audit_log",
        key: "id",
    },
];

pub fn table(name: &str) -> Result<&'static Table> {
    TABLES
        .iter()
        .find(|t| t.name == name)
        .ok_or(Error::Protocol("unknown_table"))
}

/// Columns of a synced table in this schema, without `local_seq`.
pub fn columns(conn: &Connection, table: &Table) -> Result<Vec<String>> {
    let mut statement = conn.prepare_cached("SELECT name FROM pragma_table_info(?1)")?;
    let names = statement.query_map([table.name], |row| row.get::<_, String>(0))?;
    let mut columns = Vec::new();
    for name in names {
        let name = name?;
        if name != "local_seq" {
            columns.push(name);
        }
    }
    Ok(columns)
}

fn quoted(columns: &[String]) -> String {
    columns
        .iter()
        .map(|c| format!("\"{c}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

fn to_json(value: ValueRef<'_>) -> Result<Value> {
    Ok(match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::from(i),
        ValueRef::Real(f) => Value::from(f),
        ValueRef::Text(t) => Value::String(
            std::str::from_utf8(t)
                .map_err(|_| Error::Protocol("bad_text"))?
                .to_owned(),
        ),
        // Synced tables hold no binary columns (files travel as blobs).
        ValueRef::Blob(_) => return Err(Error::Protocol("binary_column")),
    })
}

fn to_sql(value: &Value) -> Result<SqlValue> {
    Ok(match value {
        Value::Null => SqlValue::Null,
        Value::Bool(b) => SqlValue::Integer(i64::from(*b)),
        Value::Number(n) => match n.as_i64() {
            Some(i) => SqlValue::Integer(i),
            None => SqlValue::Real(n.as_f64().ok_or(Error::Protocol("bad_number"))?),
        },
        Value::String(s) => SqlValue::Text(s.clone()),
        Value::Array(_) | Value::Object(_) => return Err(Error::Protocol("bad_value")),
    })
}

fn read_rows(
    conn: &Connection,
    table: &Table,
    filter: &str,
    params: impl rusqlite::Params,
) -> Result<Vec<Change>> {
    let columns = columns(conn, table)?;
    let sql = format!(
        "SELECT local_seq, {} FROM {} WHERE {filter}",
        quoted(&columns),
        table.name
    );
    let mut statement = conn.prepare(&sql)?;
    let mut rows = statement.query(params)?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let mut map = Row::new();
        for (index, name) in columns.iter().enumerate() {
            map.insert(name.clone(), to_json(row.get_ref(index + 1)?)?);
        }
        out.push(Change {
            table: table.name.to_owned(),
            seq: row.get(0)?,
            row: map,
        });
    }
    Ok(out)
}

/// The row of `table` whose key is `key`, if present.
pub fn read(conn: &Connection, table: &Table, key: &str) -> Result<Option<Change>> {
    Ok(
        read_rows(conn, table, &format!("\"{}\" = ?1", table.key), [key])?
            .into_iter()
            .next(),
    )
}

/// Up to `limit` rows of `table` changed after `after`, in change order.
pub fn changed_after(
    conn: &Connection,
    table: &Table,
    after: i64,
    limit: usize,
) -> Result<Vec<Change>> {
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    read_rows(
        conn,
        table,
        "local_seq > ?1 ORDER BY local_seq LIMIT ?2",
        rusqlite::params![after, limit],
    )
}

/// Text value of a column, if it is text.
pub fn text<'a>(row: &'a Row, column: &str) -> Option<&'a str> {
    row.get(column).and_then(Value::as_str)
}

/// Integer value of a column, if it is an integer.
pub fn int(row: &Row, column: &str) -> Option<i64> {
    row.get(column).and_then(Value::as_i64)
}

/// The key of a row, which must be text.
pub fn key<'a>(table: &Table, row: &'a Row) -> Result<&'a str> {
    text(row, table.key).ok_or(Error::Protocol("missing_key"))
}

/// Writes `row` as given (inserting or replacing every column) and gives it
/// the next local sequence number, so it travels on to other peers. The
/// database triggers still apply. Moves the local clock past the row's `hlc`.
pub fn upsert(tx: &WriteTx<'_>, table: &Table, row: &Row) -> Result<()> {
    key(table, row)?;
    let columns = columns(tx, table)?;
    let mut values = columns
        .iter()
        .map(|c| row.get(c).map(to_sql).unwrap_or(Ok(SqlValue::Null)))
        .collect::<Result<Vec<_>>>()?;
    values.push(SqlValue::Integer(tx.next_seq()?));
    let placeholders = (1..=values.len())
        .map(|i| format!("?{i}"))
        .collect::<Vec<_>>()
        .join(", ");
    let updates = columns
        .iter()
        .filter(|c| c.as_str() != table.key)
        .chain(std::iter::once(&"local_seq".to_owned()))
        .map(|c| format!("\"{c}\" = excluded.\"{c}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "INSERT INTO {} ({}, local_seq) VALUES ({placeholders})
         ON CONFLICT (\"{}\") DO UPDATE SET {updates}",
        table.name,
        quoted(&columns),
        table.key
    );
    tx.execute(&sql, rusqlite::params_from_iter(values))?;
    if let Some(hlc) = text(row, "hlc") {
        tx.observe_hlc(hlc)?;
    }
    Ok(())
}

/// Whether a row with this key exists.
pub fn exists(conn: &Connection, table: &Table, key: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            &format!("SELECT 1 FROM {} WHERE \"{}\" = ?1", table.name, table.key),
            [key],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use opendocx_core::db::Db;
    use opendocx_core::settings;

    #[test]
    fn rows_round_trip_between_databases() {
        let mut a = Db::open_in_memory().unwrap();
        let mut b = Db::open_in_memory().unwrap();
        a.write(|tx| settings::initialize_installation(tx, "PC de casa"))
            .unwrap();
        let lease = read(a.conn(), table("lease").unwrap(), "fiscal")
            .unwrap()
            .unwrap();
        assert!(!lease.row.contains_key("local_seq"));
        crate::write(&mut b, |tx| upsert(tx, table("lease").unwrap(), &lease.row)).unwrap();
        let copied = read(b.conn(), table("lease").unwrap(), "fiscal")
            .unwrap()
            .unwrap();
        assert_eq!(copied.row, lease.row);
        assert!(table("secrets").is_err(), "local tables never travel");
    }
}
