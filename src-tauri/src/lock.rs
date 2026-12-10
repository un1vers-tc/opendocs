//! PIN lock commands (rules in `opendocx_core::lock`). While the app is
//! locked every other command answers `locked` (see `commands::open_db`).
//! Argon2id takes a moment, so these run off the main thread.

use crate::commands::{open_db, AppState, CommandError, CommandResult};
use opendocx_core::db::Db;
use opendocx_core::lock::{self, LockStatus, Unlock};
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

#[derive(Debug, Serialize)]
pub struct AppLock {
    #[serde(flatten)]
    status: LockStatus,
    locked: bool,
}

/// Reads the lock settings even while locked.
fn raw_status(state: &AppState) -> CommandResult<LockStatus> {
    let db = state
        .db
        .lock()
        .map_err(|_| CommandError::code("internal"))?;
    Ok(lock::status(db.conn(), now_ms())?)
}

#[tauri::command]
pub fn lock_status(state: State<'_, AppState>) -> CommandResult<AppLock> {
    Ok(AppLock {
        status: raw_status(&state)?,
        locked: state.locked.load(Ordering::SeqCst),
    })
}

/// One try with the PIN or the recovery code; unlocks the app on success.
fn attempt(
    state: &AppState,
    f: impl FnOnce(&Db) -> opendocx_core::error::Result<Unlock>,
) -> CommandResult<Unlock> {
    let db = state
        .db
        .lock()
        .map_err(|_| CommandError::code("internal"))?;
    let result = f(&db)?;
    if result == Unlock::Ok {
        state.locked.store(false, Ordering::SeqCst);
    }
    Ok(result)
}

#[tauri::command(async)]
pub fn unlock(state: State<'_, AppState>, pin: String) -> CommandResult<Unlock> {
    attempt(&state, |db| lock::unlock(db.conn(), &pin, now_ms()))
}

/// Unlocks with the recovery code; the PIN is removed.
#[tauri::command(async)]
pub fn recover_pin(state: State<'_, AppState>, code: String) -> CommandResult<Unlock> {
    attempt(&state, |db| lock::recover(db.conn(), &code, now_ms()))
}

/// Locks the app now (auto-lock or the "Bloquear ahora" button). No-op without a PIN.
#[tauri::command]
pub fn lock_now(state: State<'_, AppState>) -> CommandResult<bool> {
    let enabled = raw_status(&state)?.enabled;
    if enabled {
        state.locked.store(true, Ordering::SeqCst);
    }
    Ok(enabled)
}

/// Sets or changes the PIN (only while unlocked). Changing it needs the
/// current PIN; on success the result carries the new recovery code.
#[tauri::command(async)]
pub fn set_pin(
    state: State<'_, AppState>,
    current: Option<String>,
    pin: String,
) -> CommandResult<lock::PinChange> {
    let db = open_db(&state)?;
    Ok(lock::set_pin(
        db.conn(),
        current.as_deref(),
        &pin,
        now_ms(),
    )?)
}

/// Removes the PIN after checking the current one.
#[tauri::command(async)]
pub fn remove_pin(state: State<'_, AppState>, current: String) -> CommandResult<lock::PinChange> {
    let db = open_db(&state)?;
    Ok(lock::remove_pin(db.conn(), &current, now_ms())?)
}

#[tauri::command]
pub fn set_auto_lock(state: State<'_, AppState>, minutes: u32) -> CommandResult<()> {
    let db = open_db(&state)?;
    Ok(lock::set_auto_lock(db.conn(), minutes)?)
}
