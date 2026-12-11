//! Calendar dates. Stored as `YYYY-MM-DD` text, which sorts chronologically.

use crate::error::{Error, Result};
use chrono::{Datelike, Local, NaiveDate};

fn parse(date: &str) -> Option<NaiveDate> {
    if date.len() != 10 {
        return None;
    }
    NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()
}

/// Checks that `date` is a real calendar date written as `YYYY-MM-DD`.
pub fn validate(field: &'static str, date: &str) -> Result<()> {
    parse(date).map(|_| ()).ok_or(Error::Invalid {
        field,
        code: "date_format",
    })
}

/// Year of a valid date.
pub fn year(date: &str) -> i32 {
    parse(date).map_or(0, |d| d.year())
}

/// `date` plus `days` (a valid date is expected; an invalid one is returned as is).
pub fn add_days(date: &str, days: u32) -> String {
    parse(date).map_or_else(
        || date.to_owned(),
        |d| {
            (d + chrono::Days::new(u64::from(days)))
                .format("%Y-%m-%d")
                .to_string()
        },
    )
}

/// Today in the device's time zone.
pub fn today_local() -> String {
    Local::now().date_naive().format("%Y-%m-%d").to_string()
}

/// Spanish display form: `2026-02-03` → `03/02/2026`.
pub fn display(date: &str) -> String {
    parse(date).map_or_else(|| date.to_owned(), |d| d.format("%d/%m/%Y").to_string())
}

/// Turns an empty or blank optional date into `None` and validates the rest.
pub fn clean(field: &'static str, date: &Option<String>) -> Result<Option<String>> {
    match date.as_deref().map(str::trim) {
        None | Some("") => Ok(None),
        Some(value) => {
            validate(field, value)?;
            Ok(Some(value.to_owned()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_formats() {
        assert!(validate("issue_date", "2026-02-28").is_ok());
        assert!(validate("issue_date", "2026-02-30").is_err());
        assert!(validate("issue_date", "28/02/2026").is_err());
        assert!(validate("issue_date", "2026-2-3").is_err());
        assert_eq!(year("2026-12-31"), 2026);
        assert_eq!(display("2026-02-03"), "03/02/2026");
        assert_eq!(clean("due_date", &Some("  ".into())).unwrap(), None);
        assert_eq!(today_local().len(), 10);
    }
}
