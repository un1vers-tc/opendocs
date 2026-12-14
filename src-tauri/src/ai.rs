//! Optional AI help (tasks 5.5 and 5.6): «Corregir» and «Resumir» in the
//! document editor. This is the only HTTPS client of the app, and it sends
//! only the editor text it is given, only when the user turned the help on and
//! agreed to send text to that host (`opendocx_core::ai::request`). The web
//! view never talks to the service, so its CSP stays closed.
//!
//! The request is an OpenAI-compatible chat completions body (`model`,
//! `messages`), a widely documented format that many services and local
//! servers accept; no vendor SDK. The key goes in `Authorization: Bearer`,
//! marked sensitive, and is never logged; errors carry only a code.

use crate::commands::{open_db, AppState, CommandError, CommandResult};
use opendocx_core::ai::{self, AiRequest, AiStatus, AiTask};
use opendocx_core::dates;
use std::time::Duration;
use tauri::State;

/// The whole request, waiting for the answer included.
const TIMEOUT: Duration = Duration::from_secs(90);
/// Biggest answer read (a reply is text of about the size of the question).
#[cfg(feature = "ai")]
const MAX_REPLY_BYTES: usize = 2 * 1024 * 1024;

#[tauri::command]
pub fn ai_status(state: State<'_, AppState>) -> CommandResult<AiStatus> {
    Ok(ai::status(open_db(&state)?.conn())?)
}

/// Saves the address, the model and (when not empty) a new key.
#[tauri::command]
pub fn ai_save(
    state: State<'_, AppState>,
    endpoint: String,
    model: String,
    api_key: Option<String>,
) -> CommandResult<AiStatus> {
    Ok(ai::save(
        open_db(&state)?.conn(),
        &endpoint,
        &model,
        api_key.as_deref(),
    )?)
}

/// The user agreed, on the consent screen that named `host`, to send text there.
#[tauri::command]
pub fn ai_consent(state: State<'_, AppState>, host: String) -> CommandResult<AiStatus> {
    Ok(ai::give_consent(
        open_db(&state)?.conn(),
        &host,
        &dates::today_local(),
    )?)
}

/// Withdraws the consent and deletes the key.
#[tauri::command]
pub fn ai_revoke(state: State<'_, AppState>) -> CommandResult<AiStatus> {
    let db = open_db(&state)?;
    Ok(ai::revoke(&db)?)
}

/// Checks the text and reads what the request needs (the help must be on).
fn prepare(state: &AppState, text: &str) -> CommandResult<AiRequest> {
    let db = open_db(state)?;
    ai::check_text(text)?;
    Ok(ai::request(db.conn())?)
}

/// Sends the editor text and returns the corrected text or the summary, for
/// the user to accept or discard.
#[tauri::command]
pub async fn ai_run(
    state: State<'_, AppState>,
    task: AiTask,
    text: String,
) -> CommandResult<String> {
    let request = prepare(&state, &text)?;
    send(&request, task, &text, TIMEOUT).await
}

#[cfg(not(feature = "ai"))]
async fn send(_: &AiRequest, _: AiTask, _: &str, _: Duration) -> CommandResult<String> {
    Err(CommandError::code("ai_unavailable"))
}

#[cfg(feature = "ai")]
async fn send(
    request: &AiRequest,
    task: AiTask,
    text: &str,
    timeout: Duration,
) -> CommandResult<String> {
    use reqwest::header::{HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE};

    let body = serde_json::json!({
        "model": request.model,
        "messages": [
            { "role": "system", "content": task.instructions() },
            { "role": "user", "content": text },
        ],
        "stream": false,
    });
    let body = serde_json::to_vec(&body).map_err(|_| CommandError::code("internal"))?;
    let mut call = client(request.local, timeout)?
        .post(&request.endpoint)
        .header(CONTENT_TYPE, "application/json")
        .header(ACCEPT, "application/json")
        .body(body);
    if let Some(key) = &request.key {
        let mut value = HeaderValue::from_str(&format!("Bearer {}", key.expose()))
            .map_err(|_| CommandError::code("ai_unauthorized"))?;
        value.set_sensitive(true);
        call = call.header(AUTHORIZATION, value);
    }
    // Errors are reduced to a code: their text could name the address.
    let mut response = call.send().await.map_err(|e| transport_error(&e))?;
    let status = response.status();
    if !status.is_success() {
        return Err(status_error(status.as_u16(), request.key.is_some()));
    }
    let mut reply = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| transport_error(&e))? {
        if reply.len() + chunk.len() > MAX_REPLY_BYTES {
            return Err(CommandError::code("ai_bad_reply"));
        }
        reply.extend_from_slice(&chunk);
    }
    answer(&reply)
}

#[cfg(feature = "ai")]
fn client(local: bool, timeout: Duration) -> CommandResult<reqwest::Client> {
    static PROVIDER: std::sync::Once = std::sync::Once::new();
    PROVIDER.call_once(|| {
        // rustls with the `ring` provider: aws-lc (rustls' default) carries
        // OpenSSL-licensed code and needs a C toolchain for Android and
        // Windows. `ring` has no post-quantum key exchange, hence the warning.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    let builder = reqwest::Client::builder()
        // A redirect would send the text to an address the user did not agree to.
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(timeout.min(Duration::from_secs(15)))
        .timeout(timeout)
        .user_agent("opendocx")
        .https_only(!local);
    // A server at home or on the local network is reached directly; a public
    // one through the system proxy, if there is one (school networks).
    let builder = if local { builder.no_proxy() } else { builder };
    #[cfg(target_os = "android")]
    let builder = builder.tls_certs_only(android_roots());
    builder
        .build()
        .map_err(|_| CommandError::code("ai_unreachable"))
}

/// The authorities Android trusts, one PEM file each (the Conscrypt module on
/// Android 14 and later). Read here because the platform verifier needs extra
/// Java code in the app. [user]: check on a real phone.
#[cfg(all(feature = "ai", target_os = "android"))]
fn android_roots() -> Vec<reqwest::Certificate> {
    for dir in [
        "/apex/com.android.conscrypt/cacerts",
        "/system/etc/security/cacerts",
    ] {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let certs: Vec<_> = entries
            .flatten()
            .filter_map(|entry| std::fs::read(entry.path()).ok())
            .filter_map(|pem| reqwest::Certificate::from_pem(&pem).ok())
            .collect();
        if !certs.is_empty() {
            return certs;
        }
    }
    Vec::new()
}

#[cfg(feature = "ai")]
fn transport_error(error: &reqwest::Error) -> CommandError {
    CommandError::code(if error.is_timeout() {
        "ai_timeout"
    } else {
        "ai_unreachable"
    })
}

/// Plain-language code for an HTTP error status.
#[cfg(feature = "ai")]
fn status_error(status: u16, has_key: bool) -> CommandError {
    CommandError::code(match status {
        401 | 403 if has_key => "ai_unauthorized",
        401 | 403 => "ai_no_key",
        408 | 504 => "ai_timeout",
        413 => "ai_text_too_long",
        429 => "ai_rate_limited",
        300..=399 | 400 | 404 | 405 | 422 => "ai_rejected",
        _ => "ai_server",
    })
}

/// The text of the first choice of a chat completions answer.
#[cfg(feature = "ai")]
fn answer(body: &[u8]) -> CommandResult<String> {
    let bad = || CommandError::code("ai_bad_reply");
    let value: serde_json::Value = serde_json::from_slice(body).map_err(|_| bad())?;
    let content = &value["choices"][0]["message"]["content"];
    let text = match content {
        serde_json::Value::String(text) => text.clone(),
        // Some services send the content as a list of parts.
        serde_json::Value::Array(parts) => parts
            .iter()
            .filter_map(|part| part["text"].as_str())
            .collect::<String>(),
        _ => return Err(bad()),
    };
    // Some local models first write their reasoning between <think> tags.
    let text = match text.trim_start().strip_prefix("<think>") {
        Some(rest) => rest.split_once("</think>").map_or("", |(_, after)| after),
        None => text.as_str(),
    };
    let text = text.trim();
    if text.is_empty() {
        return Err(bad());
    }
    Ok(text.to_owned())
}

#[cfg(all(test, feature = "ai"))]
mod tests {
    use super::*;
    use opendocx_core::db::Db;
    use serde_json::Value;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    /// What the fake service received.
    struct Seen {
        head: String,
        body: Value,
    }

    /// A one-request HTTP server on 127.0.0.1 (no real network). Returns the
    /// base address and what it received.
    fn fake(status: u16, reply: &str, delay: Duration) -> (String, mpsc::Receiver<Seen>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let reply = reply.to_owned();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            let mut reader = BufReader::new(stream);
            let mut head = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                if line == "\r\n" {
                    break;
                }
                head.push_str(&line);
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let _ = tx.send(Seen {
                head,
                body: serde_json::from_slice(&body).unwrap(),
            });
            thread::sleep(delay);
            let mut stream = reader.into_inner();
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
        });
        (format!("http://127.0.0.1:{port}/v1"), rx)
    }

    /// A database with the help turned on for `base`.
    fn turned_on(base: &str, key: Option<&str>) -> Db {
        let db = Db::open_in_memory().unwrap();
        let status = ai::save(db.conn(), base, "modelo-inventado", key).unwrap();
        ai::give_consent(db.conn(), &status.host, "2026-12-14").unwrap();
        db
    }

    fn run(db: &Db, task: AiTask, text: &str, timeout: Duration) -> CommandResult<String> {
        ai::check_text(text)?;
        let request = ai::request(db.conn())?;
        tauri::async_runtime::block_on(send(&request, task, text, timeout))
    }

    const OK: &str =
        r#"{"choices":[{"message":{"role":"assistant","content":" Una casa bonita. "}}]}"#;

    #[test]
    fn sends_an_openai_compatible_request_with_the_key() {
        let (base, seen) = fake(200, OK, Duration::ZERO);
        let db = turned_on(&base, Some("sk-inventada"));
        let text = run(&db, AiTask::Correct, "Una kasa bonita.", TIMEOUT).unwrap();
        assert_eq!(text, "Una casa bonita.");

        let seen = seen.recv().unwrap();
        assert!(seen.head.starts_with("POST /v1/chat/completions HTTP/1.1"));
        assert!(seen.head.contains("authorization: Bearer sk-inventada"));
        assert_eq!(seen.body["model"], "modelo-inventado");
        assert_eq!(seen.body["messages"][0]["role"], "system");
        assert_eq!(seen.body["messages"][1]["content"], "Una kasa bonita.");
        assert_eq!(seen.body["stream"], false);
    }

    #[test]
    fn summary_without_key_on_a_home_server() {
        let reply =
            r#"{"choices":[{"message":{"content":"<think>pienso</think>Resumen corto."}}]}"#;
        let (base, seen) = fake(200, reply, Duration::ZERO);
        let db = turned_on(&base, None);
        let text = run(&db, AiTask::Summarize, "Un texto largo.", TIMEOUT).unwrap();
        assert_eq!(text, "Resumen corto.");
        let seen = seen.recv().unwrap();
        assert!(!seen.head.contains("authorization"));
        assert!(seen.body["messages"][0]["content"]
            .as_str()
            .unwrap()
            .starts_with("Resume"));
    }

    #[test]
    fn nothing_leaves_without_consent() {
        let (base, seen) = fake(200, OK, Duration::ZERO);
        let db = Db::open_in_memory().unwrap();
        ai::save(db.conn(), &base, "modelo-inventado", Some("sk-inventada")).unwrap();
        let error = run(&db, AiTask::Correct, "Hola.", TIMEOUT).unwrap_err();
        assert_eq!(error, CommandError::code("ai_off"));
        // After revoking, the same.
        let db = turned_on(&base, Some("sk-inventada"));
        ai::revoke(&db).unwrap();
        let error = run(&db, AiTask::Correct, "Hola.", TIMEOUT).unwrap_err();
        assert_eq!(error, CommandError::code("ai_off"));
        assert!(seen.recv_timeout(Duration::from_millis(200)).is_err());
    }

    #[test]
    fn plain_errors_for_401_timeout_and_unreachable_host() {
        let (base, _seen) = fake(401, r#"{"error":"bad key"}"#, Duration::ZERO);
        let db = turned_on(&base, Some("sk-caducada"));
        let error = run(&db, AiTask::Correct, "Hola.", TIMEOUT).unwrap_err();
        assert_eq!(error, CommandError::code("ai_unauthorized"));

        let (base, _seen) = fake(401, "{}", Duration::ZERO);
        let db = turned_on(&base, None);
        let error = run(&db, AiTask::Correct, "Hola.", TIMEOUT).unwrap_err();
        assert_eq!(error, CommandError::code("ai_no_key"));

        let (base, _seen) = fake(200, OK, Duration::from_secs(3));
        let db = turned_on(&base, Some("sk-inventada"));
        let error = run(&db, AiTask::Correct, "Hola.", Duration::from_millis(300)).unwrap_err();
        assert_eq!(error, CommandError::code("ai_timeout"));

        // A port nobody listens on.
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = closed.local_addr().unwrap().port();
        drop(closed);
        let db = turned_on(&format!("http://127.0.0.1:{port}/v1"), Some("sk-inventada"));
        let error = run(&db, AiTask::Correct, "Hola.", TIMEOUT).unwrap_err();
        assert_eq!(error, CommandError::code("ai_unreachable"));
    }

    #[test]
    fn other_answers() {
        for (status, reply, code) in [
            (429, "{}", "ai_rate_limited"),
            (404, "{}", "ai_rejected"),
            (302, "", "ai_rejected"),
            (500, "{}", "ai_server"),
            (200, "<html>", "ai_bad_reply"),
            (200, r#"{"choices":[]}"#, "ai_bad_reply"),
        ] {
            let (base, _seen) = fake(status, reply, Duration::ZERO);
            let db = turned_on(&base, Some("sk-inventada"));
            let error = run(&db, AiTask::Correct, "Hola.", TIMEOUT).unwrap_err();
            assert_eq!(error, CommandError::code(code), "status {status}");
        }
        // The HTTPS client (rustls + the system's authorities) can be built.
        assert!(client(false, TIMEOUT).is_ok());
        let parts = br#"{"choices":[{"message":{"content":[{"type":"text","text":"Hola."}]}}]}"#;
        assert_eq!(answer(parts).unwrap(), "Hola.");
    }
}
