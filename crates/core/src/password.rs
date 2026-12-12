//! Weak-password check for copy files (REVIEW-phase3 M5): the password is the
//! only protection of a copy that leaves the device, so easy guesses are
//! refused. `src/lib/password.ts` mirrors this file; both run
//! `tests/fixtures/passwords.json`.
//!
//! Rules, on the password lower-cased, without accents and keeping only
//! letters and digits: remove the words of `weak_passwords.txt` and the
//! contractor's own details (name, NIF, phone…); what is left is weak when it
//! has fewer than 4 different characters, is a run of a keyboard or alphabet
//! row, repeats a short block, or is only digits (fewer than 12).

use std::collections::BTreeSet;

const WORDS: &str = include_str!("weak_passwords.txt");

const SEQUENCES: [&str; 8] = [
    "01234567890123456789",
    "98765432109876543210",
    "abcdefghijklmnopqrstuvwxyz",
    "zyxwvutsrqponmlkjihgfedcba",
    "qwertyuiopasdfghjklzxcvbnm",
    "mnbvcxzlkjhgfdsapoiuytrewq",
    "1q2w3e4r5t6y7u8i9o0p",
    "qazwsxedcrfvtgbyhnujmikolp",
];

/// Lower case, accents removed, only ASCII letters and digits kept.
pub fn normalize(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        })
        .filter(char::is_ascii_alphanumeric)
        .collect()
}

/// Tokens to remove: the listed words plus the given personal details (whole
/// and word by word), at least 4 characters long, longest first.
fn tokens(personal: &[&str]) -> Vec<String> {
    let listed = WORDS
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(normalize);
    let own = personal.iter().flat_map(|value| {
        let local = value.split('@').next().unwrap_or_default();
        std::iter::once(normalize(value))
            .chain(std::iter::once(normalize(local)))
            .chain(value.split_whitespace().map(normalize))
    });
    let mut all: Vec<String> = listed.chain(own).filter(|t| t.len() >= 4).collect();
    all.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    all.dedup();
    all
}

/// True when the password is easy to guess (see the module notes).
/// `personal`: the contractor's name, NIF, phone, e-mail…
pub fn is_weak(password: &str, personal: &[&str]) -> bool {
    let mut rest = normalize(password);
    for token in tokens(personal) {
        rest = rest.replace(&token, "");
    }
    let distinct = rest.chars().collect::<BTreeSet<_>>().len();
    distinct < 4
        || SEQUENCES.iter().any(|row| row.contains(rest.as_str()))
        || repeats(&rest)
        || (rest.len() < 12 && rest.chars().all(|c| c.is_ascii_digit()))
}

/// The text is a shorter block repeated (the last copy may be cut short).
fn repeats(text: &str) -> bool {
    let bytes = text.as_bytes();
    (1..=bytes.len() / 2).any(|k| (k..bytes.len()).all(|i| bytes[i] == bytes[i % k]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Case {
        password: String,
        weak: bool,
        #[serde(default)]
        personal_only: bool,
    }

    #[derive(Deserialize)]
    struct Fixture {
        personal: Vec<String>,
        cases: Vec<Case>,
    }

    #[test]
    fn shared_vectors() {
        let fixture: Fixture =
            serde_json::from_str(include_str!("../../../tests/fixtures/passwords.json")).unwrap();
        let personal: Vec<&str> = fixture.personal.iter().map(String::as_str).collect();
        for case in &fixture.cases {
            assert_eq!(
                is_weak(&case.password, &personal),
                case.weak,
                "{}",
                case.password
            );
            if case.personal_only {
                assert!(
                    !is_weak(&case.password, &[]),
                    "{} without details",
                    case.password
                );
            }
        }
    }
}
