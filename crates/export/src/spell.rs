//! Spanish spell-check for the document editor (task 4.7): spellbook (MPL-2.0,
//! Hunspell-compatible) with the es_ES dictionary of the RLA-ES project
//! (GPL-3.0+ / LGPL-3.0+ / MPL-1.1+, used here under GPL-3.0-or-later; see
//! `dict/NOTICE.txt`). The dictionary is built into the binary, so it works the
//! same on Android, where there are no resource files to read.

use spellbook::Dictionary;
use std::collections::HashSet;
use std::sync::OnceLock;

const AFF: &str = include_str!("../dict/es_ES.aff");
const DIC: &str = include_str!("../dict/es_ES.dic");

/// Longest word that is checked; longer "words" are pasted codes or links.
pub const MAX_WORD_CHARS: usize = 60;
/// Suggestions offered for one word.
pub const MAX_SUGGESTIONS: usize = 6;

static DICTIONARY: OnceLock<Option<Dictionary>> = OnceLock::new();

/// The Spanish dictionary, parsed the first time it is needed (some tenths of a second).
fn dictionary() -> Option<&'static Dictionary> {
    DICTIONARY
        .get_or_init(|| match Dictionary::new(AFF, DIC) {
            Ok(dict) => Some(dict),
            Err(e) => {
                eprintln!("opendocx: cannot read the Spanish dictionary: {e}");
                None
            }
        })
        .as_ref()
}

/// True when the dictionary is usable.
pub fn available() -> bool {
    dictionary().is_some()
}

/// True when the word needs no check: numbers, codes and very long strings.
fn skip(word: &str) -> bool {
    word.chars().count() > MAX_WORD_CHARS
        || word.chars().count() < 2
        || word.chars().any(|c| c.is_numeric())
        || !word.chars().any(char::is_alphabetic)
}

/// True when the word is in the personal dictionary (as typed, or in lower case,
/// so "Pladur" added once also accepts "PLADUR" at the start of a title).
fn personal_has(personal: &HashSet<String>, word: &str) -> bool {
    personal.contains(word) || personal.contains(&word.to_lowercase())
}

/// The words of `words` that are not correct Spanish, without repeats, in order.
/// Without a dictionary nothing is marked.
pub fn misspelled<'a>(
    words: impl IntoIterator<Item = &'a str>,
    personal: &HashSet<String>,
) -> Vec<String> {
    let Some(dict) = dictionary() else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for word in words {
        if !seen.insert(word) || skip(word) || personal_has(personal, word) {
            continue;
        }
        if !dict.check(word) {
            out.push(word.to_owned());
        }
    }
    out
}

/// Spelling suggestions for one word, best first.
pub fn suggest(word: &str) -> Vec<String> {
    let Some(dict) = dictionary() else {
        return Vec::new();
    };
    if skip(word) {
        return Vec::new();
    }
    let mut out = Vec::new();
    dict.suggest(word, &mut out);
    out.truncate(MAX_SUGGESTIONS);
    out
}

/// A word the user may add to the personal dictionary: one word, letters only
/// (with inner hyphens or apostrophes), not too long.
pub fn valid_personal_word(word: &str) -> bool {
    let count = word.chars().count();
    (1..=MAX_WORD_CHARS).contains(&count)
        && word.chars().next().is_some_and(char::is_alphabetic)
        && word
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, '-' | '\'' | '’'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_spanish_words() {
        assert!(available());
        let none = HashSet::new();
        let text = "El albañil colocó la canción en la pared de pladur kasa cancion 2026 casa";
        assert_eq!(
            misspelled(text.split(' '), &none),
            vec!["pladur", "kasa", "cancion"]
        );
        // Capitals at the start of a sentence and accents are fine.
        assert!(misspelled(["Además", "Él", "PARED", "Madrid"], &none).is_empty());
    }

    #[test]
    fn suggests_the_accented_word() {
        assert!(suggest("cancion").iter().any(|s| s == "canción"));
        assert!(suggest("kasa").iter().any(|s| s == "casa"));
        assert!(suggest("2026").is_empty());
    }

    #[test]
    fn personal_words_are_accepted() {
        let personal: HashSet<String> = ["pladur".to_owned()].into();
        assert!(misspelled(["pladur", "Pladur"], &personal).is_empty());
        assert!(valid_personal_word("pladur"));
        assert!(valid_personal_word("teórico-práctico"));
        assert!(!valid_personal_word("dos palabras"));
        assert!(!valid_personal_word("<script>"));
        assert!(!valid_personal_word(""));
    }
}
