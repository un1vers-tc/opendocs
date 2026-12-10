//! Optional PIN lock of the app on this device (docs/PLAN.md §2).
//!
//! The PIN locks the app, not the data: the database is not encrypted at
//! rest, as Ajustes and PRIVACIDAD.md say plainly. The PIN and a recovery
//! code are kept only as Argon2id hashes (PHC strings) in the local
//! `device_settings`; they are never synced. After a few wrong tries each
//! new try has to wait, longer every time.

use crate::error::{Error, Result};
use crate::settings::{get_local, set_local};
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::Argon2;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

const KEY_LOCK: &str = "lock";
pub const PIN_MIN_DIGITS: usize = 4;
pub const PIN_MAX_DIGITS: usize = 12;
/// Wrong tries allowed before each new try has to wait.
pub const FREE_TRIES: u32 = 5;
const FIRST_WAIT_MS: i64 = 30_000;
const MAX_WAIT_MS: i64 = 15 * 60_000;
/// Minutes without use before the app locks itself; 0 = never.
pub const AUTO_LOCK_OPTIONS: [u32; 5] = [0, 1, 5, 15, 30];
pub const DEFAULT_AUTO_LOCK_MIN: u32 = 5;
/// 32 letters and digits that cannot be confused (no 0/O, 1/I): 5 bits each.
const RECOVERY_ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
/// 12 characters = 60 random bits, shown as XXXX-XXXX-XXXX.
const RECOVERY_LEN: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LockData {
    pin_hash: String,
    recovery_hash: String,
    auto_lock_min: u32,
    failed: u32,
    /// Unix time in ms before which no new try is checked.
    retry_at_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LockStatus {
    pub enabled: bool,
    pub auto_lock_min: u32,
    /// Seconds to wait before the next try (0 = can try now).
    pub wait_seconds: u32,
}

/// Result of a PIN or recovery-code try.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Unlock {
    Ok,
    Wrong { tries_left: u32 },
    Wait { seconds: u32 },
}

fn load(conn: &Connection) -> Result<Option<LockData>> {
    Ok(get_local::<Option<LockData>>(conn, KEY_LOCK)?.flatten())
}

fn store(conn: &Connection, data: Option<&LockData>) -> Result<()> {
    set_local(conn, KEY_LOCK, &data)
}

fn wait_seconds(data: &LockData, now_ms: i64) -> u32 {
    let left = data.retry_at_ms.saturating_sub(now_ms).max(0);
    u32::try_from((left + 999) / 1000).unwrap_or(u32::MAX)
}

pub fn status(conn: &Connection, now_ms: i64) -> Result<LockStatus> {
    Ok(match load(conn)? {
        Some(data) => LockStatus {
            enabled: true,
            auto_lock_min: data.auto_lock_min,
            wait_seconds: wait_seconds(&data, now_ms),
        },
        None => LockStatus {
            enabled: false,
            auto_lock_min: DEFAULT_AUTO_LOCK_MIN,
            wait_seconds: 0,
        },
    })
}

/// Digits only, 4 to 12; spaces around (a pasted PIN) are ignored.
fn normalize_pin(pin: &str) -> Result<&str> {
    let pin = pin.trim();
    let digits = pin.len();
    if !(PIN_MIN_DIGITS..=PIN_MAX_DIGITS).contains(&digits)
        || !pin.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(Error::Invalid {
            field: "pin",
            code: "pin_format",
        });
    }
    Ok(pin)
}

/// Upper case without spaces or dashes; must be 12 characters of the alphabet.
fn normalize_code(code: &str) -> Result<String> {
    let code: String = code
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if code.len() != RECOVERY_LEN || !code.bytes().all(|b| RECOVERY_ALPHABET.contains(&b)) {
        return Err(Error::Invalid {
            field: "recovery_code",
            code: "format",
        });
    }
    Ok(code)
}

fn hash(secret: &str) -> Result<String> {
    Argon2::default()
        .hash_password(secret.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|_| Error::Rule("lock_failed"))
}

fn matches(secret: &str, phc: &str) -> Result<bool> {
    let parsed = PasswordHash::new(phc).map_err(|_| Error::Rule("lock_failed"))?;
    Ok(Argon2::default()
        .verify_password(secret.as_bytes(), &parsed)
        .is_ok())
}

fn recovery_code() -> Result<String> {
    let mut bytes = [0u8; RECOVERY_LEN];
    getrandom::fill(&mut bytes).map_err(|_| Error::Rule("lock_failed"))?;
    // 256 is a multiple of 32, so taking 5 bits keeps every character equally likely.
    let chars: Vec<char> = bytes
        .iter()
        .map(|b| char::from(RECOVERY_ALPHABET[usize::from(b & 31)]))
        .collect();
    Ok(chars
        .chunks(4)
        .map(|group| group.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-"))
}

/// Result of setting, changing or removing the PIN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum PinChange {
    /// Done. `recovery_code` is the new code (shown once), empty on removal.
    Ok {
        recovery_code: String,
    },
    Wrong {
        tries_left: u32,
    },
    Wait {
        seconds: u32,
    },
}

impl PinChange {
    fn refused(check: Unlock) -> Option<Self> {
        match check {
            Unlock::Ok => None,
            Unlock::Wrong { tries_left } => Some(Self::Wrong { tries_left }),
            Unlock::Wait { seconds } => Some(Self::Wait { seconds }),
        }
    }
}

/// When a PIN exists, the current one must be given (same throttled tries
/// as unlocking), so nobody at an unlocked app can take it over.
fn check_current(conn: &Connection, current: Option<&str>, now_ms: i64) -> Result<Unlock> {
    if load(conn)?.is_none() {
        return Ok(Unlock::Ok);
    }
    let current = current
        .map(str::trim)
        .filter(|pin| !pin.is_empty())
        .ok_or(Error::Invalid {
            field: "current_pin",
            code: "required",
        })?;
    attempt(conn, current, false, now_ms)
}

/// Sets or changes the PIN. On success returns a new recovery code, shown once.
pub fn set_pin(
    conn: &Connection,
    current: Option<&str>,
    pin: &str,
    now_ms: i64,
) -> Result<PinChange> {
    let pin = normalize_pin(pin)?;
    if let Some(refused) = PinChange::refused(check_current(conn, current, now_ms)?) {
        return Ok(refused);
    }
    Ok(PinChange::Ok {
        recovery_code: store_pin(conn, pin)?,
    })
}

/// Removes the PIN after checking the current one.
pub fn remove_pin(conn: &Connection, current: &str, now_ms: i64) -> Result<PinChange> {
    if let Some(refused) = PinChange::refused(check_current(conn, Some(current), now_ms)?) {
        return Ok(refused);
    }
    store(conn, None)?;
    Ok(PinChange::Ok {
        recovery_code: String::new(),
    })
}

fn store_pin(conn: &Connection, pin: &str) -> Result<String> {
    let code = recovery_code()?;
    let auto_lock_min = load(conn)?.map_or(DEFAULT_AUTO_LOCK_MIN, |d| d.auto_lock_min);
    let data = LockData {
        pin_hash: hash(pin)?,
        recovery_hash: hash(&normalize_code(&code)?)?,
        auto_lock_min,
        failed: 0,
        retry_at_ms: 0,
    };
    store(conn, Some(&data))?;
    Ok(code)
}

pub fn set_auto_lock(conn: &Connection, minutes: u32) -> Result<()> {
    if !AUTO_LOCK_OPTIONS.contains(&minutes) {
        return Err(Error::Invalid {
            field: "auto_lock",
            code: "format",
        });
    }
    let mut data = load(conn)?.ok_or(Error::Rule("pin_not_set"))?;
    data.auto_lock_min = minutes;
    store(conn, Some(&data))
}

/// Checks one try against the PIN or the recovery code, counting failures.
fn attempt(conn: &Connection, secret: &str, recovery: bool, now_ms: i64) -> Result<Unlock> {
    let mut data = load(conn)?.ok_or(Error::Rule("pin_not_set"))?;
    let wait = wait_seconds(&data, now_ms);
    if wait > 0 {
        return Ok(Unlock::Wait { seconds: wait });
    }
    let phc = if recovery {
        &data.recovery_hash
    } else {
        &data.pin_hash
    };
    if matches(secret, phc)? {
        data.failed = 0;
        data.retry_at_ms = 0;
        store(conn, Some(&data))?;
        return Ok(Unlock::Ok);
    }
    data.failed = data.failed.saturating_add(1);
    let result = if data.failed < FREE_TRIES {
        Unlock::Wrong {
            tries_left: FREE_TRIES - data.failed,
        }
    } else {
        let doublings = (data.failed - FREE_TRIES).min(10);
        let wait_ms = (FIRST_WAIT_MS << doublings).min(MAX_WAIT_MS);
        data.retry_at_ms = now_ms.saturating_add(wait_ms);
        Unlock::Wait {
            seconds: wait_seconds(&data, now_ms),
        }
    };
    store(conn, Some(&data))?;
    Ok(result)
}

pub fn unlock(conn: &Connection, pin: &str, now_ms: i64) -> Result<Unlock> {
    let pin = normalize_pin(pin)?;
    attempt(conn, pin, false, now_ms)
}

/// Unlocks with the recovery code and removes the PIN (the user sets a new one).
pub fn recover(conn: &Connection, code: &str, now_ms: i64) -> Result<Unlock> {
    let code = normalize_code(code)?;
    let result = attempt(conn, &code, true, now_ms)?;
    if result == Unlock::Ok {
        store(conn, None)?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn db() -> Db {
        Db::open_in_memory().expect("in-memory db")
    }

    /// Sets a PIN and returns the recovery code.
    fn set(conn: &Connection, current: Option<&str>, pin: &str) -> String {
        match set_pin(conn, current, pin, 0).unwrap() {
            PinChange::Ok { recovery_code } => recovery_code,
            other => panic!("expected the PIN to be set, got {other:?}"),
        }
    }

    #[test]
    fn pin_unlocks_and_wrong_tries_wait() {
        let db = db();
        let conn = db.conn();
        assert!(!status(conn, 0).unwrap().enabled);
        let code = set(conn, None, " 4826 ");
        assert_eq!(code.len(), 14);
        assert!(status(conn, 0).unwrap().enabled);
        assert_eq!(unlock(conn, "4826", 0).unwrap(), Unlock::Ok);

        for left in (1..FREE_TRIES).rev() {
            assert_eq!(
                unlock(conn, "1111", 0).unwrap(),
                Unlock::Wrong { tries_left: left }
            );
        }
        assert_eq!(
            unlock(conn, "1111", 0).unwrap(),
            Unlock::Wait { seconds: 30 }
        );
        // Even the right PIN waits until the time is up.
        assert_eq!(
            unlock(conn, "4826", 10_000).unwrap(),
            Unlock::Wait { seconds: 20 }
        );
        assert_eq!(status(conn, 10_000).unwrap().wait_seconds, 20);
        assert_eq!(
            unlock(conn, "1111", 30_000).unwrap(),
            Unlock::Wait { seconds: 60 }
        );
        assert_eq!(unlock(conn, "4826", 90_000).unwrap(), Unlock::Ok);
        assert_eq!(
            unlock(conn, "1111", 90_000).unwrap(),
            Unlock::Wrong { tries_left: 4 }
        );
    }

    #[test]
    fn recovery_code_removes_the_pin() {
        let db = db();
        let conn = db.conn();
        let code = set(conn, None, "4826");
        assert!(matches!(
            recover(conn, "2222-2222-2222", 0).unwrap(),
            Unlock::Wrong { .. }
        ));
        let typed = code.to_lowercase().replace('-', " ");
        assert_eq!(recover(conn, &typed, 0).unwrap(), Unlock::Ok);
        assert!(!status(conn, 0).unwrap().enabled);
    }

    #[test]
    fn formats_and_settings_are_checked() {
        let db = db();
        let conn = db.conn();
        for bad in ["123", "1234567890123", "12a4", ""] {
            assert!(matches!(
                set_pin(conn, None, bad, 0),
                Err(Error::Invalid { field: "pin", .. })
            ));
        }
        assert!(matches!(
            unlock(conn, "1234", 0),
            Err(Error::Rule("pin_not_set"))
        ));
        set(conn, None, "1234");
        assert!(matches!(
            recover(conn, "IIII-0000-OOOO", 0),
            Err(Error::Invalid {
                field: "recovery_code",
                ..
            })
        ));
        assert!(set_auto_lock(conn, 7).is_err());
        set_auto_lock(conn, 15).unwrap();
        set(conn, Some("1234"), "5678");
        assert_eq!(status(conn, 0).unwrap().auto_lock_min, 15);
        remove_pin(conn, "5678", 0).unwrap();
        assert!(!status(conn, 0).unwrap().enabled);
    }

    #[test]
    fn changing_or_removing_the_pin_needs_the_current_one() {
        let db = db();
        let conn = db.conn();
        set(conn, None, "4826");
        assert!(matches!(
            set_pin(conn, None, "1111", 0),
            Err(Error::Invalid {
                field: "current_pin",
                code: "required"
            })
        ));
        assert_eq!(
            set_pin(conn, Some("0000"), "1111", 0).unwrap(),
            PinChange::Wrong { tries_left: 4 }
        );
        assert_eq!(
            remove_pin(conn, "0000", 0).unwrap(),
            PinChange::Wrong { tries_left: 3 }
        );
        // A bad new PIN is refused before the current one is tried.
        assert!(matches!(
            set_pin(conn, Some("0000"), "12", 0),
            Err(Error::Invalid { field: "pin", .. })
        ));
        assert_eq!(unlock(conn, "4826", 0).unwrap(), Unlock::Ok);
        set(conn, Some("4826"), "1111");
        assert_eq!(unlock(conn, "1111", 0).unwrap(), Unlock::Ok);
        assert!(matches!(
            remove_pin(conn, "1111", 0).unwrap(),
            PinChange::Ok { .. }
        ));
        assert!(!status(conn, 0).unwrap().enabled);
    }
}
