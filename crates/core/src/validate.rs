//! Validation of Spanish tax identifiers (NIF: DNI, NIE, CIF) and IBANs.
//!
//! These checks catch typing mistakes; they do not prove that an identifier
//! exists. `src/lib/validate.ts` mirrors this file for inline form errors and
//! both run `tests/fixtures/validate.json`.

use serde::Serialize;

const DNI_LETTERS: &[u8; 23] = b"TRWAGMYFPDXBNJZSQVHLCKE";
const CIF_CONTROL_LETTERS: &[u8; 10] = b"JABCDEFGHI";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TaxIdKind {
    /// Natural person: DNI, or a K/L/M identifier.
    Dni,
    /// Foreign natural person (starts with X, Y or Z).
    Nie,
    /// Legal entity.
    Cif,
}

/// Why a value was rejected. The string codes are shared with the TS mirror.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ValidationError {
    Empty,
    Format,
    Length,
    Check,
}

impl ValidationError {
    pub fn code(self) -> &'static str {
        match self {
            ValidationError::Empty => "empty",
            ValidationError::Format => "format",
            ValidationError::Length => "length",
            ValidationError::Check => "check",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaxId {
    pub kind: TaxIdKind,
    /// Upper case, without spaces, dots or hyphens.
    pub normalized: String,
}

/// Upper case without separators (spaces, dots, hyphens).
fn normalize(input: &str) -> String {
    input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.' && *c != '-')
        .flat_map(char::to_uppercase)
        .collect()
}

/// Control value (0–9) of the seven digits of a CIF or a K/L/M identifier.
fn cif_control(digits: &[u8]) -> usize {
    let mut sum = 0usize;
    for (index, digit) in digits.iter().enumerate() {
        let value = usize::from(digit - b'0');
        if index % 2 == 0 {
            // 1st, 3rd, 5th and 7th digits: double and add the digits of the result.
            let doubled = value * 2;
            sum += doubled / 10 + doubled % 10;
        } else {
            sum += value;
        }
    }
    (10 - sum % 10) % 10
}

/// Validates a Spanish NIF (DNI, NIE or CIF) and returns its normalized form.
pub fn validate_tax_id(input: &str) -> Result<TaxId, ValidationError> {
    let normalized = normalize(input);
    if normalized.is_empty() {
        return Err(ValidationError::Empty);
    }
    let bytes = normalized.as_bytes();
    if bytes.len() != 9 || !bytes.iter().all(u8::is_ascii_alphanumeric) {
        return Err(ValidationError::Format);
    }
    let (first, middle, last) = (bytes[0], &bytes[1..8], bytes[8]);
    if !middle.iter().all(u8::is_ascii_digit) {
        return Err(ValidationError::Format);
    }

    let kind = match first {
        b'0'..=b'9' | b'X' | b'Y' | b'Z' => {
            // DNI / NIE: the letter is the number modulo 23.
            let (kind, lead) = match first {
                b'X' => (TaxIdKind::Nie, 0),
                b'Y' => (TaxIdKind::Nie, 1),
                b'Z' => (TaxIdKind::Nie, 2),
                digit => (TaxIdKind::Dni, u32::from(digit - b'0')),
            };
            let number = middle
                .iter()
                .fold(lead, |acc, d| acc * 10 + u32::from(d - b'0'));
            if last != DNI_LETTERS[(number % 23) as usize] {
                return Err(if last.is_ascii_alphabetic() {
                    ValidationError::Check
                } else {
                    ValidationError::Format
                });
            }
            kind
        }
        b'A'..=b'H' | b'J' | b'N' | b'P'..=b'S' | b'U' | b'V' | b'W' | b'K' | b'L' | b'M' => {
            let control = cif_control(middle);
            let digit_ok = last == b'0' + control as u8;
            let letter_ok = last == CIF_CONTROL_LETTERS[control];
            let ok = match first {
                // Control must be a letter.
                b'K' | b'L' | b'M' | b'N' | b'P' | b'Q' | b'R' | b'S' | b'W' => letter_ok,
                // Control must be a digit.
                b'A' | b'B' | b'E' | b'H' => digit_ok,
                // Either form is accepted.
                _ => digit_ok || letter_ok,
            };
            if !ok {
                return Err(ValidationError::Check);
            }
            if matches!(first, b'K' | b'L' | b'M') {
                TaxIdKind::Dni
            } else {
                TaxIdKind::Cif
            }
        }
        _ => return Err(ValidationError::Format),
    };

    Ok(TaxId { kind, normalized })
}

/// IBAN length per country for the countries a Spanish contractor is likely
/// to meet. Other countries are checked with the generic 15–34 range.
fn iban_length(country: &str) -> Option<usize> {
    Some(match country {
        "ES" | "AD" | "RO" => 24,
        "PT" => 25,
        "FR" | "IT" => 27,
        "DE" | "GB" | "IE" => 22,
        "NL" => 18,
        "BE" => 16,
        "LU" | "AT" => 20,
        "CH" => 21,
        "PL" | "MA" => 28,
        _ => return None,
    })
}

/// Validates an IBAN (ISO 13616, mod 97) and returns it without spaces, in upper case.
pub fn validate_iban(input: &str) -> Result<String, ValidationError> {
    let normalized: String = input
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_uppercase)
        .collect();
    if normalized.is_empty() {
        return Err(ValidationError::Empty);
    }
    let bytes = normalized.as_bytes();
    let shape_ok = bytes.len() >= 5
        && bytes.iter().all(u8::is_ascii_alphanumeric)
        && bytes[..2].iter().all(u8::is_ascii_uppercase)
        && bytes[2..4].iter().all(u8::is_ascii_digit);
    if !shape_ok {
        return Err(ValidationError::Format);
    }
    let length_ok = match iban_length(&normalized[..2]) {
        Some(expected) => bytes.len() == expected,
        None => (15..=34).contains(&bytes.len()),
    };
    if !length_ok {
        return Err(ValidationError::Length);
    }
    // Move the first four characters to the end, map A=10 … Z=35, then mod 97.
    let mut remainder = 0u32;
    for byte in bytes[4..].iter().chain(&bytes[..4]) {
        if byte.is_ascii_digit() {
            remainder = (remainder * 10 + u32::from(byte - b'0')) % 97;
        } else {
            remainder = (remainder * 100 + u32::from(byte - b'A') + 10) % 97;
        }
    }
    if remainder != 1 {
        return Err(ValidationError::Check);
    }
    Ok(normalized)
}

/// Groups a normalized IBAN in blocks of four for printing.
pub fn format_iban(normalized: &str) -> String {
    let mut out = String::with_capacity(normalized.len() + normalized.len() / 4);
    for (index, c) in normalized.chars().enumerate() {
        if index > 0 && index % 4 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn fixture() -> Value {
        serde_json::from_str(include_str!("../../../tests/fixtures/validate.json")).unwrap()
    }

    #[test]
    fn tax_ids_match_the_shared_fixture() {
        for case in fixture()["tax_ids"].as_array().unwrap() {
            let input = case["input"].as_str().unwrap();
            let got = validate_tax_id(input);
            if case["valid"].as_bool().unwrap() {
                let id = got.unwrap_or_else(|e| panic!("{input}: {e:?}"));
                assert_eq!(
                    id.normalized,
                    case["normalized"].as_str().unwrap(),
                    "{input}"
                );
                let kind = serde_json::to_value(id.kind).unwrap();
                assert_eq!(kind, case["kind"], "{input}");
            } else {
                let error = got.expect_err(input);
                assert_eq!(error.code(), case["error"].as_str().unwrap(), "{input}");
            }
        }
    }

    #[test]
    fn ibans_match_the_shared_fixture() {
        for case in fixture()["ibans"].as_array().unwrap() {
            let input = case["input"].as_str().unwrap();
            let got = validate_iban(input);
            if case["valid"].as_bool().unwrap() {
                let iban = got.unwrap_or_else(|e| panic!("{input}: {e:?}"));
                assert_eq!(iban, case["normalized"].as_str().unwrap(), "{input}");
                assert_eq!(
                    format_iban(&iban),
                    case["display"].as_str().unwrap(),
                    "{input}"
                );
            } else {
                let error = got.expect_err(input);
                assert_eq!(error.code(), case["error"].as_str().unwrap(), "{input}");
            }
        }
    }
}
