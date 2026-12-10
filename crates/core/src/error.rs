//! One error type for the core crate. Every error has a stable `code()` that
//! the UI maps to a plain-language Spanish message (src/lib/i18n/es.ts).

use crate::money::MoneyError;
use std::fmt;

#[derive(Debug)]
pub enum Error {
    /// Database failure that is not one of the rule violations below.
    Db(rusqlite::Error),
    Io(std::io::Error),
    Json(serde_json::Error),
    Money(MoneyError),
    /// A field failed validation: `field` is the form field, `code` the reason.
    Invalid {
        field: &'static str,
        code: &'static str,
    },
    /// The record does not exist (or was deleted).
    NotFound(&'static str),
    /// An issued invoice cannot be edited or deleted.
    Immutable,
    /// This device does not hold the invoice numbering ("talonario").
    LeaseNotHeld {
        holder: String,
    },
    /// A rule other than the above refused the operation.
    Rule(&'static str),
    /// The database was written by a newer version of opendocx.
    SchemaTooNew,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Stable identifier used by the UI to pick a message.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Db(_) => "db",
            Error::Io(_) => "io",
            Error::Json(_) => "json",
            Error::Money(MoneyError::OutOfRange) => "amount_out_of_range",
            Error::Money(MoneyError::InvalidRate) => "invalid_rate",
            Error::Invalid { .. } => "invalid",
            Error::NotFound(_) => "not_found",
            Error::Immutable => "issued_document_immutable",
            Error::LeaseNotHeld { .. } => "lease_not_held",
            Error::Rule(code) => code,
            Error::SchemaTooNew => "schema_too_new",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Db(e) => write!(f, "database error: {e}"),
            Error::Io(e) => write!(f, "file error: {e}"),
            Error::Json(e) => write!(f, "data format error: {e}"),
            Error::Money(e) => write!(f, "{e}"),
            Error::Invalid { field, code } => write!(f, "invalid {field}: {code}"),
            Error::NotFound(what) => write!(f, "{what} not found"),
            Error::Immutable => f.write_str("an issued invoice cannot be edited or deleted"),
            Error::LeaseNotHeld { holder } => {
                write!(f, "invoice numbering is held by device {holder}")
            }
            Error::Rule(code) => write!(f, "operation refused: {code}"),
            Error::SchemaTooNew => f.write_str("database written by a newer version"),
        }
    }
}

impl std::error::Error for Error {}

/// Messages raised by the triggers in migrations/001_init.sql.
const TRIGGER_RULES: [&str; 4] = [
    "issued_document_immutable",
    "document_number_frozen",
    "counter_cannot_go_back",
    "audit_log_append_only",
];

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        if let rusqlite::Error::SqliteFailure(_, Some(message)) = &error {
            if message.contains(TRIGGER_RULES[0]) {
                return Error::Immutable;
            }
            for rule in &TRIGGER_RULES[1..] {
                if message.contains(rule) {
                    return Error::Rule(rule);
                }
            }
        }
        Error::Db(error)
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Error::Io(error)
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Error::Json(error)
    }
}

impl From<MoneyError> for Error {
    fn from(error: MoneyError) -> Self {
        Error::Money(error)
    }
}
