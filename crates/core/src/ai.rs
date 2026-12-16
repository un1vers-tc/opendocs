//! Optional AI help (tasks 5.5 and 5.6): the service address, the model, the
//! user's own API key and their consent. Off by default.
//!
//! Everything here is local to this device: the settings live in
//! `device_settings` and the key in `secrets`, which are never synced,
//! exported or copied into a backup. There is no network code in this crate:
//! the Tauri layer (`src-tauri/src/ai.rs`) sends the request, and only with
//! what [`request`] returns, so no text leaves the device before the user
//! has agreed to send it to that host.

use crate::db::Db;
use crate::error::{Error, Result};
use crate::settings::{get_local, set_local};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;
use url::{Host, Url};

/// `device_settings` key of [`AiSettings`].
pub const SETTINGS_KEY: &str = "ai";
/// `secrets` name of the API key.
pub const SECRET_NAME: &str = "ai_api_key";

const MAX_ENDPOINT: usize = 2000;
const MAX_MODEL: usize = 200;
const MAX_API_KEY: usize = 4096;
/// Characters of text sent in one request (about 10 pages).
pub const MAX_TEXT_CHARS: usize = 30_000;
/// Path of an OpenAI-compatible chat completions request.
const CHAT_PATH: &str = "/chat/completions";

/// What is stored in `device_settings` (never the key).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AiSettings {
    /// Full address of the chat completions request.
    pub endpoint: String,
    pub model: String,
    /// Host the user agreed to send text to.
    pub consent_host: Option<String>,
    /// Day of that consent (`YYYY-MM-DD`, device time zone).
    pub consent_at: Option<String>,
}

/// What Ajustes and the editor see. It never carries the key.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AiStatus {
    pub endpoint: String,
    pub model: String,
    /// Host the text goes to, taken from `endpoint` ("" while there is none).
    pub host: String,
    /// The host is this computer or the local network: plain `http://` is
    /// allowed and the key is optional (for example a model run at home).
    pub local: bool,
    /// Nobody else on the network can read the text or the key: `https://`,
    /// or this very computer. False for `http://` on the local network.
    pub secure: bool,
    pub has_key: bool,
    /// Day the user agreed to send text to `host`; `None` without consent.
    pub consent_at: Option<String>,
    /// The help is on: address, model and consent for this very host.
    pub enabled: bool,
}

/// The API key. Its `Debug` output never shows it, so it cannot reach a log.
pub struct ApiKey(String);

impl ApiKey {
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(<hidden>)")
    }
}

/// Everything needed to send one request, given only when the help is on.
#[derive(Debug)]
pub struct AiRequest {
    pub endpoint: String,
    pub host: String,
    pub local: bool,
    pub model: String,
    pub key: Option<ApiKey>,
}

/// What the user asked for in the editor.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AiTask {
    Correct,
    Summarize,
}

impl AiTask {
    /// Instructions sent with the text (the user's text goes as its own message).
    pub fn instructions(self) -> &'static str {
        match self {
            AiTask::Correct => {
                "Corrige la ortografía, la gramática y la puntuación del texto en español que \
                 te envía el usuario. Mantén su sentido, su tono, su vocabulario y sus saltos de \
                 párrafo; no cambies lo que ya está bien. Responde solo con el texto corregido, \
                 sin comillas, sin explicaciones y sin comentarios."
            }
            AiTask::Summarize => {
                "Resume en español el texto que te envía el usuario en pocas frases claras, sin \
                 añadir nada que no diga el texto. Responde solo con el resumen, sin título, sin \
                 introducción y sin comentarios."
            }
        }
    }
}

/// A checked service address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// Full address of the request, ending in `/chat/completions`.
    pub url: String,
    /// Host (and port, when it is not the usual one) shown in the consent.
    pub host: String,
    pub local: bool,
    /// `https://`, or plain `http://` that never leaves this computer.
    pub secure: bool,
}

/// Checks the address the user typed. `https://` is required, except for this
/// computer or the local network. A base address such as
/// `https://api.example.com/v1` gets `/chat/completions` added.
pub fn parse_endpoint(input: &str) -> Result<Endpoint> {
    let input = input.trim();
    if input.is_empty() {
        return Err(Error::Invalid {
            field: "ai_endpoint",
            code: "required",
        });
    }
    if input.chars().count() > MAX_ENDPOINT {
        return Err(Error::Invalid {
            field: "ai_endpoint",
            code: "too_long",
        });
    }
    let format = Error::Invalid {
        field: "ai_endpoint",
        code: "format",
    };
    let Ok(mut url) = Url::parse(input) else {
        return Err(format);
    };
    // A user name or password inside the address would travel to the host.
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err(format);
    }
    let (local, loopback) = match url.host() {
        Some(host) => (is_local(&host), is_loopback(&host)),
        None => return Err(format),
    };
    let secure = url.scheme() == "https" || loopback;
    match url.scheme() {
        "https" => {}
        "http" if local => {}
        "http" => {
            return Err(Error::Invalid {
                field: "ai_endpoint",
                code: "insecure",
            })
        }
        _ => return Err(format),
    }
    let path = url.path().trim_end_matches('/').to_owned();
    if !path.ends_with(CHAT_PATH) {
        url.set_path(&format!("{path}{CHAT_PATH}"));
    }
    let name = url.host_str().unwrap_or_default();
    let host = match url.port() {
        Some(port) => format!("{name}:{port}"),
        None => name.to_owned(),
    };
    Ok(Endpoint {
        url: url.into(),
        host,
        local,
        secure,
    })
}

/// This computer or a private network address (never a public host). Of the
/// names, only `localhost` itself: a `*.localhost` name is whatever DNS says.
fn is_local(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(name) => *name == "localhost",
        Host::Ipv4(ip) => ip.is_loopback() || ip.is_private(),
        Host::Ipv6(ip) => ip.is_loopback() || is_unique_local(ip) || mapped_local(ip),
    }
}

/// This computer only (`localhost`, `127.0.0.0/8`, `::1`).
fn is_loopback(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(name) => *name == "localhost",
        Host::Ipv4(ip) => ip.is_loopback(),
        Host::Ipv6(ip) => {
            ip.is_loopback() || ip.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback())
        }
    }
}

fn is_unique_local(ip: &Ipv6Addr) -> bool {
    (ip.segments()[0] & 0xfe00) == 0xfc00
}

fn mapped_local(ip: &Ipv6Addr) -> bool {
    ip.to_ipv4_mapped()
        .is_some_and(|v4: Ipv4Addr| v4.is_loopback() || v4.is_private())
}

fn clean_model(model: &str) -> Result<String> {
    let model = model.trim();
    if model.is_empty() {
        return Err(Error::Invalid {
            field: "ai_model",
            code: "required",
        });
    }
    if model.chars().count() > MAX_MODEL {
        return Err(Error::Invalid {
            field: "ai_model",
            code: "too_long",
        });
    }
    if model.chars().any(char::is_control) {
        return Err(Error::Invalid {
            field: "ai_model",
            code: "format",
        });
    }
    Ok(model.to_owned())
}

/// `None` for an empty key (keep the saved one).
fn clean_key(key: &str) -> Result<Option<String>> {
    let key = key.trim();
    if key.is_empty() {
        return Ok(None);
    }
    if key.len() > MAX_API_KEY {
        return Err(Error::Invalid {
            field: "ai_api_key",
            code: "too_long",
        });
    }
    // It travels in an HTTP header: visible ASCII only, no spaces.
    if !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(Error::Invalid {
            field: "ai_api_key",
            code: "format",
        });
    }
    Ok(Some(key.to_owned()))
}

fn settings(conn: &Connection) -> Result<AiSettings> {
    Ok(get_local(conn, SETTINGS_KEY)?.unwrap_or_default())
}

fn api_key(conn: &Connection) -> Result<Option<ApiKey>> {
    let value: Option<Vec<u8>> = conn
        .query_row(
            "SELECT value FROM secrets WHERE name = ?1",
            [SECRET_NAME],
            |row| row.get(0),
        )
        .optional()?;
    Ok(value
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .map(ApiKey))
}

/// The settings as the screens see them. Off until the user agrees.
pub fn status(conn: &Connection) -> Result<AiStatus> {
    let saved = settings(conn)?;
    let endpoint = parse_endpoint(&saved.endpoint).ok();
    let host = endpoint
        .as_ref()
        .map(|e| e.host.clone())
        .unwrap_or_default();
    let consented = !host.is_empty() && saved.consent_host.as_deref() == Some(host.as_str());
    Ok(AiStatus {
        local: endpoint.as_ref().is_some_and(|e| e.local),
        secure: endpoint.as_ref().is_some_and(|e| e.secure),
        has_key: api_key(conn)?.is_some(),
        consent_at: saved.consent_at.filter(|_| consented),
        enabled: consented && !saved.model.is_empty(),
        endpoint: saved.endpoint,
        model: saved.model,
        host,
    })
}

/// Saves the address, the model and, when given, a new key. Another host
/// than the one the user agreed to turns the help off until they agree again.
pub fn save(conn: &Connection, endpoint: &str, model: &str, key: Option<&str>) -> Result<AiStatus> {
    let endpoint = parse_endpoint(endpoint)?;
    let model = clean_model(model)?;
    let key = key.map(clean_key).transpose()?.flatten();
    let mut saved = settings(conn)?;
    if saved.consent_host.as_deref() != Some(endpoint.host.as_str()) {
        saved.consent_host = None;
        saved.consent_at = None;
    }
    saved.endpoint = endpoint.url;
    saved.model = model;
    let tx = conn.unchecked_transaction()?;
    set_local(&tx, SETTINGS_KEY, &saved)?;
    if let Some(key) = key {
        tx.execute(
            "INSERT INTO secrets (name, value) VALUES (?1, ?2)
             ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            (SECRET_NAME, key.as_bytes()),
        )?;
    }
    tx.commit()?;
    status(conn)
}

/// The user agreed to send text to `host` (the one the consent screen
/// showed) on `today`. Refused if the saved address points elsewhere now.
pub fn give_consent(conn: &Connection, host: &str, today: &str) -> Result<AiStatus> {
    let current = status(conn)?;
    if current.host.is_empty() {
        return Err(Error::Invalid {
            field: "ai_endpoint",
            code: "required",
        });
    }
    if current.model.is_empty() {
        return Err(Error::Invalid {
            field: "ai_model",
            code: "required",
        });
    }
    if current.host != host {
        return Err(Error::Rule("ai_host_changed"));
    }
    let mut saved = settings(conn)?;
    saved.consent_host = Some(current.host);
    saved.consent_at = Some(today.to_owned());
    set_local(conn, SETTINGS_KEY, &saved)?;
    status(conn)
}

/// Withdraws the consent and deletes the key, also from the write-ahead log
/// and from the copies taken before migrations. The address and the model
/// stay, so agreeing again only needs the key.
pub fn revoke(db: &Db) -> Result<AiStatus> {
    let conn = db.conn();
    let mut saved = settings(conn)?;
    saved.consent_host = None;
    saved.consent_at = None;
    let tx = conn.unchecked_transaction()?;
    set_local(&tx, SETTINGS_KEY, &saved)?;
    tx.execute("DELETE FROM secrets WHERE name = ?1", [SECRET_NAME])?;
    tx.commit()?;
    db.checkpoint()?;
    for path in db.snapshots()? {
        if scrub_snapshot(&path).is_err() {
            std::fs::remove_file(&path)?;
        }
    }
    status(conn)
}

fn scrub_snapshot(path: &Path) -> Result<()> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "secure_delete", "ON")?;
    conn.execute("DELETE FROM secrets WHERE name = ?1", [SECRET_NAME])?;
    conn.execute("DELETE FROM device_settings WHERE key = ?1", [SETTINGS_KEY])?;
    conn.execute_batch("VACUUM")?;
    Ok(())
}

/// The text the editor wants to send: not empty and not too long.
pub fn check_text(text: &str) -> Result<()> {
    if text.trim().is_empty() {
        return Err(Error::Rule("ai_text_empty"));
    }
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(Error::Rule("ai_text_too_long"));
    }
    Ok(())
}

/// What a request needs, only when the help is on: the user agreed to send
/// text to this host, and a public host has a key.
pub fn request(conn: &Connection) -> Result<AiRequest> {
    let current = status(conn)?;
    if !current.enabled {
        return Err(Error::Rule("ai_off"));
    }
    let endpoint = parse_endpoint(&current.endpoint).map_err(|_| Error::Rule("ai_off"))?;
    let key = api_key(conn)?;
    if key.is_none() && !endpoint.local {
        return Err(Error::Rule("ai_no_key"));
    }
    Ok(AiRequest {
        endpoint: endpoint.url,
        host: endpoint.host,
        local: endpoint.local,
        model: current.model,
        key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Db {
        Db::open_in_memory().unwrap()
    }

    fn code(result: Result<impl fmt::Debug>) -> String {
        match result.unwrap_err() {
            Error::Invalid { field, code } => format!("{field}.{code}"),
            other => other.code().to_owned(),
        }
    }

    #[test]
    fn addresses_need_https_except_at_home() {
        let e = parse_endpoint(" https://api.example.com/v1/ ").unwrap();
        assert_eq!(e.url, "https://api.example.com/v1/chat/completions");
        assert_eq!(e.host, "api.example.com");
        assert!(!e.local);
        let full = parse_endpoint("https://API.Example.com:8443/v1/chat/completions").unwrap();
        assert_eq!(full.url, "https://api.example.com:8443/v1/chat/completions");
        assert_eq!(full.host, "api.example.com:8443");
        assert!(e.secure);
        let home = parse_endpoint("http://localhost:11434/v1").unwrap();
        assert!(home.local);
        assert!(home.secure);
        assert_eq!(home.host, "localhost:11434");
        // Plain http on the local network: allowed, but anyone there can read it.
        let lan = parse_endpoint("http://192.168.1.20:8080/v1").unwrap();
        assert!(lan.local && !lan.secure);
        assert!(!parse_endpoint("http://10.0.0.5/v1").unwrap().secure);
        assert!(parse_endpoint("https://192.168.1.20/v1").unwrap().secure);
        assert!(parse_endpoint("http://127.0.0.1:8080/v1").unwrap().secure);
        let loopback = parse_endpoint("http://[::1]:8080").unwrap();
        assert!(loopback.local && loopback.secure);
        // Only `localhost` itself: other names may resolve to any address.
        assert_eq!(
            code(parse_endpoint("http://servidor.localhost/v1")),
            "ai_endpoint.insecure"
        );
        assert!(
            !parse_endpoint("https://servidor.localhost/v1")
                .unwrap()
                .local
        );

        assert_eq!(
            code(parse_endpoint("http://api.example.com/v1")),
            "ai_endpoint.insecure"
        );
        assert_eq!(
            code(parse_endpoint("http://8.8.8.8/v1")),
            "ai_endpoint.insecure"
        );
        assert_eq!(code(parse_endpoint("")), "ai_endpoint.required");
        assert_eq!(
            code(parse_endpoint("api.example.com")),
            "ai_endpoint.format"
        );
        assert_eq!(
            code(parse_endpoint("ftp://api.example.com")),
            "ai_endpoint.format"
        );
        assert_eq!(
            code(parse_endpoint("https://user:secreto@api.example.com/v1")),
            "ai_endpoint.format"
        );
    }

    #[test]
    fn off_by_default() {
        let db = db();
        let s = status(db.conn()).unwrap();
        assert!(!s.enabled && !s.has_key && s.host.is_empty() && s.consent_at.is_none());
        assert_eq!(code(request(db.conn())), "ai_off");
    }

    #[test]
    fn consent_names_the_host_and_is_needed_before_sending() {
        let db = db();
        let conn = db.conn();
        let s = save(
            conn,
            "https://api.example.com/v1",
            "modelo-1",
            Some("sk-inventada"),
        )
        .unwrap();
        assert!(s.has_key && !s.enabled);
        assert_eq!(s.host, "api.example.com");
        assert_eq!(
            code(request(conn)),
            "ai_off",
            "nothing is sent before consent"
        );

        assert_eq!(
            code(give_consent(conn, "otro.example.com", "2026-12-14")),
            "ai_host_changed"
        );
        let s = give_consent(conn, "api.example.com", "2026-12-14").unwrap();
        assert!(s.enabled);
        assert_eq!(s.consent_at.as_deref(), Some("2026-12-14"));
        let r = request(conn).unwrap();
        assert_eq!(r.endpoint, "https://api.example.com/v1/chat/completions");
        assert_eq!(r.key.as_ref().map(ApiKey::expose), Some("sk-inventada"));
        assert!(
            !format!("{r:?}").contains("sk-inventada"),
            "the key never reaches a log"
        );

        // Same host, new model: still on. Empty key: the saved one stays.
        let s = save(
            conn,
            "https://api.example.com/v1/chat/completions",
            "modelo-2",
            Some(" "),
        )
        .unwrap();
        assert!(s.enabled && s.has_key);
        // Another host: off until the user agrees again.
        let s = save(conn, "https://otro.example.com/v1", "modelo-2", None).unwrap();
        assert!(!s.enabled && s.consent_at.is_none());
        assert_eq!(code(request(conn)), "ai_off");
    }

    #[test]
    fn revoking_deletes_the_key() {
        let db = db();
        save(
            db.conn(),
            "https://api.example.com/v1",
            "modelo-1",
            Some("sk-inventada"),
        )
        .unwrap();
        give_consent(db.conn(), "api.example.com", "2026-12-14").unwrap();
        let s = revoke(&db).unwrap();
        assert!(!s.enabled && !s.has_key && s.consent_at.is_none());
        assert_eq!(s.host, "api.example.com", "the address stays");
        let keys: i64 = db
            .conn()
            .query_row(
                "SELECT count(*) FROM secrets WHERE name = ?1",
                [SECRET_NAME],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(keys, 0);
        assert_eq!(code(request(db.conn())), "ai_off");
    }

    #[test]
    fn a_public_host_needs_a_key_a_home_one_does_not() {
        let db = db();
        let conn = db.conn();
        save(conn, "https://api.example.com/v1", "modelo-1", None).unwrap();
        give_consent(conn, "api.example.com", "2026-12-14").unwrap();
        assert_eq!(code(request(conn)), "ai_no_key");

        save(conn, "http://127.0.0.1:11434/v1", "modelo-local", None).unwrap();
        give_consent(conn, "127.0.0.1:11434", "2026-12-14").unwrap();
        let r = request(conn).unwrap();
        assert!(r.local && r.key.is_none());
        assert!(status(conn).unwrap().secure);

        // The status tells the consent screen that the local network can read it.
        let lan = save(conn, "http://192.168.1.20:8080/v1", "modelo-local", None).unwrap();
        assert!(lan.local && !lan.secure);
    }

    #[test]
    fn checks_model_key_and_text() {
        let db = db();
        let conn = db.conn();
        assert_eq!(
            code(save(conn, "https://api.example.com", " ", None)),
            "ai_model.required"
        );
        assert_eq!(
            code(save(
                conn,
                "https://api.example.com",
                "m",
                Some("sk con espacios")
            )),
            "ai_api_key.format"
        );
        assert_eq!(code(check_text(" \n ")), "ai_text_empty");
        assert_eq!(
            code(check_text(&"a".repeat(MAX_TEXT_CHARS + 1))),
            "ai_text_too_long"
        );
        assert!(check_text("Una kasa bonita.").is_ok());
    }
}
