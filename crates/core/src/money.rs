//! Money rules (docs/PLAN.md §1). No floating point anywhere.
//!
//! - amounts: `i64` cents
//! - quantities: `i64` thousandths of a unit (3 decimals)
//! - rates: basis points (2100 = 21 %)
//! - rounding: half away from zero, symmetric for negative amounts
//!
//! `src/lib/money.ts` mirrors this file; both run `tests/fixtures/money.json`.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Largest amount accepted (2^53 − 1), so every value is also exact in JavaScript.
pub const MAX_AMOUNT: i64 = 9_007_199_254_740_991;

/// Highest valid rate: 100 %.
pub const MAX_RATE_BP: u32 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyError {
    /// An input or a result is outside ±[`MAX_AMOUNT`].
    OutOfRange,
    /// A rate above 100 %.
    InvalidRate,
}

impl fmt::Display for MoneyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoneyError::OutOfRange => f.write_str("amount out of range"),
            MoneyError::InvalidRate => f.write_str("rate must be between 0 and 10000 basis points"),
        }
    }
}

impl std::error::Error for MoneyError {}

/// Totals of a document. One VAT rate and one IRPF rate per document, both
/// computed once on the tax base, so there is no per-line rounding drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    pub base_cents: i64,
    pub iva_cents: i64,
    pub irpf_cents: i64,
    pub total_cents: i64,
}

/// `n / d` rounded half away from zero. `d` must be positive.
fn round_div(n: i128, d: i128) -> i128 {
    debug_assert!(d > 0);
    let quotient = n / d; // truncates toward zero
    let remainder = n % d;
    if 2 * remainder.abs() >= d {
        quotient + n.signum()
    } else {
        quotient
    }
}

fn in_range(value: i128) -> Result<i64, MoneyError> {
    if value.abs() <= i128::from(MAX_AMOUNT) {
        Ok(value as i64)
    } else {
        Err(MoneyError::OutOfRange)
    }
}

/// Amount of one line: quantity × unit price, rounded to the cent.
pub fn line_amount(quantity_milli: i64, unit_price_cents: i64) -> Result<i64, MoneyError> {
    in_range(i128::from(quantity_milli))?;
    in_range(i128::from(unit_price_cents))?;
    in_range(round_div(
        i128::from(quantity_milli) * i128::from(unit_price_cents),
        1000,
    ))
}

/// `rate_bp` basis points of `base_cents`, rounded to the cent.
pub fn percentage(base_cents: i64, rate_bp: u32) -> Result<i64, MoneyError> {
    if rate_bp > MAX_RATE_BP {
        return Err(MoneyError::InvalidRate);
    }
    in_range(i128::from(base_cents))?;
    in_range(round_div(
        i128::from(base_cents) * i128::from(rate_bp),
        10_000,
    ))
}

/// Tax base, VAT, IRPF withholding and total: `total = base + IVA − IRPF`.
pub fn totals(line_amounts: &[i64], iva_bp: u32, irpf_bp: u32) -> Result<Totals, MoneyError> {
    let mut base: i128 = 0;
    for amount in line_amounts {
        base += i128::from(in_range(i128::from(*amount))?);
    }
    let base_cents = in_range(base)?;
    let iva_cents = percentage(base_cents, iva_bp)?;
    let irpf_cents = percentage(base_cents, irpf_bp)?;
    let total_cents =
        in_range(i128::from(base_cents) + i128::from(iva_cents) - i128::from(irpf_cents))?;
    Ok(Totals {
        base_cents,
        iva_cents,
        irpf_cents,
        total_cents,
    })
}

/// Spanish formatting with two decimals: `123456` → `"1.234,56"`.
pub fn format_cents(cents: i64) -> String {
    let abs = cents.unsigned_abs();
    let units = (abs / 100).to_string();
    let mut grouped = String::with_capacity(units.len() + units.len() / 3 + 4);
    for (index, digit) in units.chars().enumerate() {
        if index > 0 && (units.len() - index).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    let sign = if cents < 0 { "-" } else { "" };
    format!("{sign}{grouped},{:02}", abs % 100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn fixture() -> Value {
        serde_json::from_str(include_str!("../../../tests/fixtures/money.json")).unwrap()
    }

    fn int(value: &Value, key: &str) -> i64 {
        value[key]
            .as_i64()
            .unwrap_or_else(|| panic!("missing {key}"))
    }

    #[test]
    fn line_amounts_match_the_shared_fixture() {
        for case in fixture()["lines"].as_array().unwrap() {
            let got = line_amount(int(case, "quantity_milli"), int(case, "unit_price_cents"));
            assert_eq!(got, Ok(int(case, "amount_cents")), "{}", case["name"]);
        }
    }

    #[test]
    fn totals_match_the_shared_fixture() {
        for case in fixture()["totals"].as_array().unwrap() {
            let lines: Vec<i64> = case["lines"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
            let got = totals(
                &lines,
                int(case, "iva_bp") as u32,
                int(case, "irpf_bp") as u32,
            );
            let want = Totals {
                base_cents: int(case, "base_cents"),
                iva_cents: int(case, "iva_cents"),
                irpf_cents: int(case, "irpf_cents"),
                total_cents: int(case, "total_cents"),
            };
            assert_eq!(got, Ok(want), "{}", case["name"]);
        }
    }

    #[test]
    fn format_matches_the_shared_fixture() {
        for case in fixture()["format"].as_array().unwrap() {
            assert_eq!(
                format_cents(int(case, "cents")),
                case["text"].as_str().unwrap()
            );
        }
    }

    #[test]
    fn rejects_out_of_range_and_bad_rates() {
        assert_eq!(line_amount(MAX_AMOUNT, 2000), Err(MoneyError::OutOfRange));
        assert_eq!(line_amount(i64::MAX, 1), Err(MoneyError::OutOfRange));
        assert_eq!(totals(&[MAX_AMOUNT, 1], 0, 0), Err(MoneyError::OutOfRange));
        assert_eq!(percentage(100, 10_001), Err(MoneyError::InvalidRate));
        assert_eq!(percentage(100, 10_000), Ok(100));
    }
}
