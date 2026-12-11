//! One error type for the sync crate. `code()` is stable: the UI maps it to a
//! plain-language Spanish message (src/lib/i18n/es.ts).

use std::fmt;

#[derive(Debug)]
pub enum Error {
    /// A rule or database error from the core crate.
    Core(opendocx_core::error::Error),
    /// Network failure (connection refused, reset…).
    Io(std::io::Error),
    /// The peer did not answer in time.
    Timeout,
    /// The encrypted channel could not be set up: the peer is not paired, was
    /// unlinked, or holds a different key. Deliberately not more precise.
    Handshake,
    /// The operation was refused for a reason the user can act on.
    Refused(&'static str),
    /// The peer sent something this version does not understand.
    Protocol(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::Core(e) => e.code(),
            Error::Io(_) => "network",
            Error::Timeout => "timeout",
            Error::Handshake => "handshake_failed",
            Error::Refused(code) => code,
            Error::Protocol(_) => "protocol",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Core(e) => write!(f, "{e}"),
            Error::Io(e) => write!(f, "network error: {e}"),
            Error::Timeout => f.write_str("the other device did not answer in time"),
            Error::Handshake => f.write_str("secure channel could not be established"),
            Error::Refused(code) => write!(f, "refused: {code}"),
            Error::Protocol(what) => write!(f, "protocol error: {what}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<opendocx_core::error::Error> for Error {
    fn from(error: opendocx_core::error::Error) -> Self {
        Error::Core(error)
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Error::Core(error.into())
    }
}

impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Error::Protocol("bad_message")
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        match error.kind() {
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut => Error::Timeout,
            _ => Error::Io(error),
        }
    }
}

impl From<snow::Error> for Error {
    fn from(_: snow::Error) -> Self {
        Error::Handshake
    }
}
