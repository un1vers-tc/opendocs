//! From a list in the spreadsheet to a quote, a delivery note or an invoice.
//!
//! The columns are found by their titles («Concepto», «Cantidad», «Precio»,
//! «Importe»…); without titles, by what they hold. The result is always a
//! draft: the user chooses the client and checks it before issuing.

use crate::db::WriteTx;
use crate::error::{Error, Result};
use crate::model::{DocKind, Document, DocumentInput, IvaMode, LineInput, Unit};
use crate::{documents, money, settings};
use serde::{Deserialize, Serialize};

/// Most lines in one document.
pub const MAX_LINES: usize = 500;
/// Amounts above this are typing mistakes (a thousand million euros).
const MAX_VALUE: f64 = 1e9;

/// What a cell shows, and its number if it is one.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ListCell {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub number: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FromList {
    pub document: Document,
    /// Lines without a price: the user has to write it.
    pub without_price: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Column {
    Description,
    Extra,
    Quantity(Unit),
    UnitName,
    Price,
    Amount,
}

/// Lower case, without accents or signs: «Descripción» → "descripcion".
fn plain(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            'á' | 'à' => Some('a'),
            'é' | 'è' => Some('e'),
            'í' => Some('i'),
            'ó' | 'ò' => Some('o'),
            'ú' | 'ü' => Some('u'),
            '²' => Some('2'),
            c if c.is_alphanumeric() || c == ' ' || c == '€' || c == '/' => Some(c),
            _ => None,
        })
        .collect()
}

fn unit_of(name: &str) -> Option<Unit> {
    match plain(name).as_str() {
        "m2" | "metros cuadrados" | "metro cuadrado" => Some(Unit::M2),
        "ml" | "m" | "metros" | "metro" | "metros lineales" => Some(Unit::Ml),
        "h" | "hora" | "horas" => Some(Unit::H),
        "ud" | "uds" | "u" | "unidad" | "unidades" => Some(Unit::Ud),
        _ => None,
    }
}

/// What a column holds, by its title.
fn column_of(title: &str) -> Option<Column> {
    let title = plain(title);
    let has = |words: &[&str]| words.iter().any(|w| title.contains(w));
    if title.is_empty() {
        None
    } else if has(&["precio", "tarifa", "€/", "coste"]) {
        Some(Column::Price)
    } else if has(&["importe", "total", "euros", "gasto"]) || title == "€" {
        Some(Column::Amount)
    } else if has(&[
        "concepto",
        "descripcion",
        "trabajo",
        "material",
        "articulo",
        "producto",
        "partida",
        "detalle",
    ]) {
        Some(Column::Description)
    } else if has(&["cantidad", "cant "]) || title == "cant" {
        Some(Column::Quantity(Unit::Ud))
    } else if title == "unidad" {
        Some(Column::UnitName)
    } else if let Some(unit) = unit_of(&title) {
        Some(Column::Quantity(unit))
    } else if has(&["fecha", "dia", "obra"]) {
        Some(Column::Extra)
    } else {
        None
    }
}

/// The row of titles and what each column holds.
fn titles(rows: &[Vec<ListCell>]) -> Option<(usize, Vec<Option<Column>>)> {
    rows.iter().take(20).enumerate().find_map(|(index, row)| {
        let columns: Vec<_> = row
            .iter()
            .map(|cell| {
                if cell.number.is_some() {
                    None
                } else {
                    column_of(&cell.text)
                }
            })
            .collect();
        let known = |wanted: fn(&Column) -> bool| columns.iter().flatten().any(wanted);
        (known(|c| matches!(c, Column::Description | Column::Extra))
            && known(|c| matches!(c, Column::Quantity(_) | Column::Price | Column::Amount)))
        .then_some((index, columns))
    })
}

/// Without titles: the first column with words and up to three with numbers
/// (amount; quantity and price; quantity, price and amount).
fn guess(rows: &[Vec<ListCell>]) -> Vec<Option<Column>> {
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let count = |col: usize, numbers: bool| {
        rows.iter()
            .filter_map(|row| row.get(col))
            .filter(|cell| !cell.text.trim().is_empty() && cell.number.is_some() == numbers)
            .count()
    };
    let mut columns = vec![None; width];
    if let Some(words) = (0..width).find(|&col| count(col, false) > count(col, true)) {
        columns[words] = Some(Column::Description);
    }
    let numbers: Vec<usize> = (0..width)
        .filter(|&col| columns[col].is_none() && count(col, true) > 0)
        .collect();
    let kinds: &[Column] = match numbers.len() {
        0 => &[],
        1 => &[Column::Amount],
        2 => &[Column::Quantity(Unit::Ud), Column::Price],
        _ => &[Column::Quantity(Unit::Ud), Column::Price, Column::Amount],
    };
    for (&col, &kind) in numbers.iter().zip(kinds) {
        columns[col] = Some(kind);
    }
    columns
}

/// A number of the sheet in thousandths or cents, rounded; the only place
/// where a decimal of the sheet becomes money.
#[allow(clippy::cast_possible_truncation)]
fn scaled(value: f64, scale: f64) -> Result<i64> {
    if !value.is_finite() || value.abs() > MAX_VALUE {
        return Err(Error::Rule("list_number_too_big"));
    }
    // 1.005 is stored as 1.00499…: the tiny push rounds it as it is written.
    let exact = value * scale;
    Ok((exact + exact.signum() * 1e-6).round() as i64)
}

/// «Total», «IVA (21 %)»…: figures of the list, not works.
fn is_sum(description: &str) -> bool {
    let text = plain(description);
    [
        "total",
        "subtotal",
        "suma",
        "iva",
        "base imponible",
        "irpf",
        "retencion",
    ]
    .iter()
    .any(|word| text == *word || text.starts_with(&format!("{word} ")))
}

/// The lines of a list, and how many of them have no price.
pub fn read(rows: &[Vec<ListCell>]) -> Result<(Vec<LineInput>, u32)> {
    let (first, columns) = match titles(rows) {
        Some((index, columns)) => (index + 1, columns),
        None => (0, guess(rows)),
    };
    let mut lines = Vec::new();
    let mut without_price = 0;
    for row in rows.iter().skip(first) {
        let mut description = String::new();
        let mut extra = Vec::new();
        let (mut unit, mut quantity, mut price, mut amount) = (Unit::Ud, None, None, None);
        for (cell, column) in row.iter().zip(&columns) {
            let text = cell.text.trim();
            match column {
                Some(Column::Description) if description.is_empty() => {
                    description = text.to_owned()
                }
                Some(Column::Description | Column::Extra) if !text.is_empty() => extra.push(text),
                Some(Column::Quantity(kind)) if cell.number.is_some() => {
                    quantity = cell.number;
                    if unit == Unit::Ud {
                        unit = *kind;
                    }
                }
                Some(Column::UnitName) => unit = unit_of(text).unwrap_or(unit),
                Some(Column::Price) => price = cell.number,
                Some(Column::Amount) => amount = cell.number,
                _ => {}
            }
        }
        if is_sum(&description) || (description.is_empty() && quantity.is_none() && price.is_none())
        {
            continue;
        }
        if description.is_empty() {
            description = extra.join(" · ");
        } else if !extra.is_empty() {
            description = format!("{description} ({})", extra.join(" · "));
        }
        let quantity_milli = quantity
            .map(|q| scaled(q, 1000.0))
            .transpose()?
            .filter(|&q| q != 0);
        let price_cents = price.map(|p| scaled(p, 100.0)).transpose()?;
        let amount_cents = amount.map(|a| scaled(a, 100.0)).transpose()?;
        let (quantity_milli, unit, unit_price_cents) =
            match (quantity_milli, price_cents, amount_cents) {
                (Some(q), Some(p), _) => (q, unit, p),
                (None, Some(p), _) => (1000, unit, p),
                // Only the amount: the price if it comes out exact, else one unit of it.
                (Some(q), None, Some(a)) => {
                    let p = (i128::from(a) * 1000 + i128::from(q) / 2) / i128::from(q);
                    match i64::try_from(p)
                        .ok()
                        .filter(|&p| money::line_amount(q, p) == Ok(a))
                    {
                        Some(p) => (q, unit, p),
                        None => (1000, Unit::Ud, a),
                    }
                }
                (None, None, Some(a)) => (1000, Unit::Ud, a),
                (q, None, None) => {
                    without_price += 1;
                    (q.unwrap_or(1000), unit, 0)
                }
            };
        if lines.len() == MAX_LINES {
            return Err(Error::Rule("list_too_long"));
        }
        lines.push(LineInput {
            catalogue_item_id: None,
            description,
            quantity_milli,
            unit,
            unit_price_cents,
        });
    }
    if lines.is_empty() {
        return Err(Error::Rule("list_empty"));
    }
    Ok((lines, without_price))
}

/// A draft of `kind` with the lines of the list and the usual taxes.
pub fn document(tx: &WriteTx<'_>, kind: DocKind, rows: &[Vec<ListCell>]) -> Result<FromList> {
    let (lines, without_price) = read(rows)?;
    let draft = documents::create(tx, kind)?;
    let input = DocumentInput {
        client_id: None,
        issue_date: None,
        operation_date: None,
        due_date: None,
        iva_mode: IvaMode::General,
        irpf_bp: settings::tax(tx)?.irpf_default_bp,
        lines,
        notes: String::new(),
        rectification_reason: None,
        ready_to_issue: false,
    };
    Ok(FromList {
        document: documents::save(tx, &draft.id, &input)?,
        without_price,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row from texts; those that look like numbers are numbers.
    fn row(cells: &[&str]) -> Vec<ListCell> {
        cells
            .iter()
            .map(|text| ListCell {
                text: (*text).to_owned(),
                number: text.replace(',', ".").parse().ok(),
            })
            .collect()
    }

    fn short(rows: &[Vec<ListCell>]) -> Vec<(String, i64, Unit, i64)> {
        read(rows)
            .unwrap()
            .0
            .into_iter()
            .map(|l| (l.description, l.quantity_milli, l.unit, l.unit_price_cents))
            .collect()
    }

    #[test]
    fn reads_a_list_of_materials_by_its_titles() {
        let rows = [
            row(&["Obra de la calle Falsa"]),
            row(&["Material", "m²", "Precio", "Importe"]),
            row(&["Placa de yeso", "12,5", "4,35", "54,38"]),
            row(&["", "", "", ""]),
            row(&["Cinta", "", "2,10", "2,10"]),
            row(&["Total", "", "", "56,48"]),
        ];
        assert_eq!(
            short(&rows),
            [
                ("Placa de yeso".to_owned(), 12_500, Unit::M2, 435),
                ("Cinta".to_owned(), 1_000, Unit::Ud, 210),
            ]
        );
    }

    #[test]
    fn reads_worked_hours_with_the_day_in_the_description() {
        let rows = [
            row(&["Día", "Trabajo", "Horas", "Precio hora", "Importe"]),
            row(&["12/03/2026", "Montaje", "8", "18", "144"]),
        ];
        assert_eq!(
            short(&rows),
            [("Montaje (12/03/2026)".to_owned(), 8_000, Unit::H, 1_800)]
        );
    }

    #[test]
    fn a_list_of_amounts_is_one_unit_of_each() {
        let rows = [
            row(&["Concepto", "Importe"]),
            row(&["Transporte", "1.005"]),
            row(&["Pendiente de ver", ""]),
        ];
        let (lines, without_price) = read(&rows).unwrap();
        assert_eq!(
            (lines[0].quantity_milli, lines[0].unit_price_cents),
            (1_000, 101)
        );
        assert_eq!((lines[1].unit_price_cents, without_price), (0, 1));
        // Without titles it is the same.
        assert_eq!(
            short(&[row(&["Transporte", "20"])]),
            [("Transporte".to_owned(), 1_000, Unit::Ud, 2_000)]
        );
    }

    #[test]
    fn keeps_the_amount_when_the_price_would_not_be_exact() {
        let titles = row(&["Concepto", "Cantidad", "Importe"]);
        assert_eq!(
            short(&[titles.clone(), row(&["Placas", "4", "10"])])[0].3,
            250
        );
        assert_eq!(
            short(&[titles, row(&["Placas", "3", "10"])]),
            [("Placas".to_owned(), 1_000, Unit::Ud, 1_000)]
        );
    }

    #[test]
    fn says_when_there_is_nothing_or_too_much() {
        assert!(matches!(read(&[]), Err(Error::Rule("list_empty"))));
        assert!(matches!(
            read(&[row(&["Concepto", "Importe"])]),
            Err(Error::Rule("list_empty"))
        ));
        let big = [
            row(&["Concepto", "Importe"]),
            row(&["Error", "99999999999"]),
        ];
        assert!(matches!(
            read(&big),
            Err(Error::Rule("list_number_too_big"))
        ));
        let long: Vec<_> = (0..=MAX_LINES)
            .map(|n| row(&["Obra", &n.to_string()]))
            .collect();
        assert!(matches!(read(&long), Err(Error::Rule("list_too_long"))));
    }
}
