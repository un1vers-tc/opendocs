//! Spanish spell-check of the document editor (task 4.7). The words come from
//! the UI; the dictionary is in `opendocx_export::spell`. The personal
//! dictionary is a local setting (it never leaves this device).

use crate::commands::{open_db, AppState, CommandError};
use opendocx_core::settings;
use opendocx_export::spell;
use std::collections::HashSet;
use tauri::State;

/// Local setting with the words the user added.
const PERSONAL_KEY: &str = "spell_personal";
/// Words checked in one call (a long document is sent in parts).
const MAX_WORDS: usize = 5000;
/// Words kept in the personal dictionary.
const MAX_PERSONAL: usize = 5000;

fn failed(code: &str) -> CommandError {
    CommandError::code(code)
}

fn personal(state: &AppState) -> Result<Vec<String>, CommandError> {
    Ok(settings::get_local(open_db(state)?.conn(), PERSONAL_KEY)?.unwrap_or_default())
}

/// The words that are not correct Spanish (and not in the personal dictionary).
#[tauri::command(async)]
pub fn spell_check(
    state: State<'_, AppState>,
    words: Vec<String>,
) -> Result<Vec<String>, CommandError> {
    if words.len() > MAX_WORDS {
        return Err(failed("invalid"));
    }
    let own: HashSet<String> = personal(&state)?.into_iter().collect();
    Ok(spell::misspelled(words.iter().map(String::as_str), &own))
}

/// Suggestions for one word, best first.
#[tauri::command(async)]
pub fn spell_suggest(
    state: State<'_, AppState>,
    word: String,
) -> Result<Vec<String>, CommandError> {
    drop(open_db(&state)?); // refuses while the app is locked
    Ok(spell::suggest(&word))
}

/// The personal dictionary, in alphabetical order.
#[tauri::command]
pub fn spell_personal(state: State<'_, AppState>) -> Result<Vec<String>, CommandError> {
    let mut words = personal(&state)?;
    words.sort_by_key(|w| w.to_lowercase());
    Ok(words)
}

/// Adds a word to the personal dictionary.
#[tauri::command]
pub fn spell_add_word(state: State<'_, AppState>, word: String) -> Result<(), CommandError> {
    let word = word.trim().to_owned();
    if !spell::valid_personal_word(&word) {
        return Err(failed("invalid"));
    }
    let mut words = personal(&state)?;
    if words.contains(&word) {
        return Ok(());
    }
    if words.len() >= MAX_PERSONAL {
        return Err(failed("spell_personal_full"));
    }
    words.push(word);
    Ok(settings::set_local(
        open_db(&state)?.conn(),
        PERSONAL_KEY,
        &words,
    )?)
}

/// Removes a word from the personal dictionary.
#[tauri::command]
pub fn spell_remove_word(state: State<'_, AppState>, word: String) -> Result<(), CommandError> {
    let mut words = personal(&state)?;
    words.retain(|w| *w != word);
    Ok(settings::set_local(
        open_db(&state)?.conn(),
        PERSONAL_KEY,
        &words,
    )?)
}
