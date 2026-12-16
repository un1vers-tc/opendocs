//! A spreadsheet of «Word y Excel» saved as .xlsx (docs/PLAN.md 5.4).
//!
//! The web view sends what each cell holds (src/features/hoja/io/model.ts):
//! numbers, text, true/false, or a formula already written the English way
//! (`SUM(B2:B4)`, as every .xlsx stores it; Excel and LibreOffice show it in
//! their own language) with the result the sheet computed, so programs that
//! do not recalculate still show it. Number formats become real Excel
//! formats. When the first row is a row of titles it stays visible while
//! scrolling, is printed on every page and is bold.

use rust_xlsxwriter::{DocProperties, Format, FormatBorder, Formula, Workbook, XlsxError};
use serde::Deserialize;

/// Largest request accepted (the sheet itself is at most 50 MB).
pub const MAX_SHEET_JSON: usize = 64 * 1024 * 1024;
/// Rows and columns of an .xlsx worksheet.
const MAX_ROW: u32 = 1_048_575;
const MAX_COL: u16 = 16_383;

/// The number formats of the sheet (src/features/hoja/format.ts).
pub const NUMBER_FORMAT: &str = "#,##0.00";
pub const CURRENCY_FORMAT: &str = crate::xlsx::MONEY_FORMAT;
pub const PERCENT_FORMAT: &str = "0.00%";
pub const DATE_FORMAT: &str = crate::xlsx::DATE_FORMAT;

#[derive(Debug, Deserialize)]
pub struct SheetModel {
    pub title: String,
    pub cells: Vec<SheetCell>,
}

#[derive(Debug, Deserialize)]
pub struct SheetCell {
    pub row: u32,
    pub col: u16,
    #[serde(default)]
    pub format: NumberFormat,
    pub value: CellValue,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NumberFormat {
    #[default]
    Auto,
    Number,
    Currency,
    Percent,
    Date,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum CellValue {
    Number {
        value: f64,
    },
    Text {
        value: String,
    },
    Bool {
        value: bool,
    },
    /// English names, `,` between arguments, no `=`.
    Formula {
        formula: String,
        #[serde(default)]
        result: Option<FormulaResult>,
    },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum FormulaResult {
    Number {
        value: f64,
    },
    Text {
        value: String,
    },
    Bool {
        value: bool,
    },
    /// Excel's code: `#DIV/0!`, `#N/A`…
    Error {
        code: String,
    },
}

#[derive(Debug)]
pub struct SheetError(pub String);

impl std::fmt::Display for SheetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "sheet xlsx: {}", self.0)
    }
}

impl std::error::Error for SheetError {}

impl From<XlsxError> for SheetError {
    fn from(error: XlsxError) -> Self {
        SheetError(error.to_string())
    }
}

const EXCEL_ERRORS: [&str; 7] = [
    "#DIV/0!", "#N/A", "#NAME?", "#NULL!", "#NUM!", "#REF!", "#VALUE!",
];

/// The cached result as rust_xlsxwriter writes it: it decides the type from
/// the text, so a text result that looks like a number, TRUE or an error
/// is left out (Excel computes it again when the file opens).
fn result_text(result: Option<&FormulaResult>) -> String {
    match result {
        Some(FormulaResult::Number { value }) if value.is_finite() => value.to_string(),
        Some(FormulaResult::Bool { value }) => (if *value { "TRUE" } else { "FALSE" }).to_owned(),
        Some(FormulaResult::Error { code }) if EXCEL_ERRORS.contains(&code.as_str()) => {
            code.clone()
        }
        Some(FormulaResult::Text { value })
            if value.trim().parse::<f64>().is_err()
                && !matches!(value.as_str(), "TRUE" | "FALSE")
                && !EXCEL_ERRORS.contains(&value.as_str()) =>
        {
            value.clone()
        }
        _ => String::new(),
    }
}

/// Worksheet name from the title: at most 31 characters, none of `[]:*?/\`.
fn sheet_name(title: &str) -> String {
    let clean: String = title
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\'))
        .collect();
    let clean: String = clean
        .trim()
        .trim_matches('\'')
        .trim()
        .chars()
        .take(31)
        .collect();
    if clean.is_empty() || clean.eq_ignore_ascii_case("history") {
        "Hoja1".to_owned()
    } else {
        clean
    }
}

/// True when row 1 is a row of titles: only text, and there is data below.
fn has_header(cells: &[SheetCell]) -> bool {
    let mut first = cells.iter().filter(|c| c.row == 0).peekable();
    first.peek().is_some()
        && first.all(|c| matches!(&c.value, CellValue::Text { value } if !value.trim().is_empty()))
        && cells.iter().any(|c| c.row > 0)
}

/// Builds the .xlsx of a sheet from its JSON model.
pub fn sheet_xlsx(json: &str) -> Result<Vec<u8>, SheetError> {
    if json.len() > MAX_SHEET_JSON {
        return Err(SheetError("too big".into()));
    }
    let model: SheetModel =
        serde_json::from_str(json).map_err(|e| SheetError(format!("model: {e}")))?;
    build(&model)
}

fn build(model: &SheetModel) -> Result<Vec<u8>, SheetError> {
    let mut workbook = Workbook::new();
    let title = model.title.trim();
    workbook.set_properties(
        &DocProperties::new()
            .set_title(if title.is_empty() {
                "Hoja de cálculo"
            } else {
                title
            })
            .set_comment("Creado con opendocx"),
    );

    let header = has_header(&model.cells);
    let bold = Format::new()
        .set_bold()
        .set_border_bottom(FormatBorder::Thin);
    let formats = [
        (
            NumberFormat::Number,
            Format::new().set_num_format(NUMBER_FORMAT),
        ),
        (
            NumberFormat::Currency,
            Format::new().set_num_format(CURRENCY_FORMAT),
        ),
        (
            NumberFormat::Percent,
            Format::new().set_num_format(PERCENT_FORMAT),
        ),
        (
            NumberFormat::Date,
            Format::new().set_num_format(DATE_FORMAT),
        ),
    ];
    let plain = Format::new();

    let sheet = workbook.add_worksheet();
    sheet.set_name(sheet_name(title))?;
    for cell in &model.cells {
        if cell.row > MAX_ROW || cell.col > MAX_COL {
            return Err(SheetError("cell out of range".into()));
        }
        let format = if header && cell.row == 0 {
            &bold
        } else {
            formats
                .iter()
                .find(|(id, _)| *id == cell.format)
                .map_or(&plain, |(_, format)| format)
        };
        let (row, col) = (cell.row, cell.col);
        match &cell.value {
            CellValue::Number { value } if value.is_finite() => {
                sheet.write_number_with_format(row, col, *value, format)?;
            }
            CellValue::Number { .. } => {}
            CellValue::Text { value } => {
                sheet.write_string_with_format(row, col, value, format)?;
            }
            CellValue::Bool { value } => {
                sheet.write_boolean_with_format(row, col, *value, format)?;
            }
            CellValue::Formula { formula, result } => {
                let formula = Formula::new(formula).set_result(result_text(result.as_ref()));
                sheet.write_formula_with_format(row, col, formula, format)?;
            }
        }
    }
    if header {
        sheet.set_freeze_panes(1, 0)?;
        sheet.set_repeat_rows(0, 0)?;
    }
    sheet.autofit();
    Ok(workbook.save_to_buffer()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn part(xlsx: &[u8], name: &str) -> String {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(xlsx)).unwrap();
        let mut text = String::new();
        zip.by_name(name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    fn fixture(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/hoja")
            .join(name)
    }

    #[test]
    fn writes_formulas_formats_and_the_title_row() {
        let json = std::fs::read_to_string(fixture("gastos-modelo.json")).unwrap();
        let xlsx = sheet_xlsx(&json).unwrap();
        let sheet = part(&xlsx, "xl/worksheets/sheet1.xml");
        // English names, `,` between arguments, decimal point, cached results.
        assert!(sheet.contains("<f>SUM(B2:B5)</f><v>109.75</v>"), "{sheet}");
        assert!(sheet.contains("<f>AVERAGE(B2:B5)</f>"));
        assert!(sheet.contains("<f>IF(B6&gt;100,\"mucho\",\"poco\")</f><v>mucho</v>"));
        assert!(sheet.contains("<f>B6*1.5</f><v>164.625</v>"));
        // Row 1 holds titles: frozen and repeated when printing.
        assert!(sheet.contains(
            r#"<pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/>"#
        ));
        let styles = part(&xlsx, "xl/styles.xml");
        for code in ["#,##0.00 &quot;€&quot;", "0.00%", "dd/mm/yyyy"] {
            assert!(
                styles.contains(&format!("formatCode=\"{code}\"")),
                "{code} in {styles}"
            );
        }
        let core = part(&xlsx, "docProps/core.xml");
        assert!(core.contains("<dc:title>Gastos de septiembre</dc:title>"));
        let workbook = part(&xlsx, "xl/workbook.xml");
        assert!(workbook.contains(r#"<sheet name="Gastos de septiembre""#));
        assert!(workbook.contains("_xlnm.Print_Titles"));

        // The committed file the web view reads back in its own test
        // (src/features/hoja/io/io.test.ts) is this output: refresh it with
        // OPENDOCX_UPDATE_FIXTURES=1 when the export changes on purpose.
        let path = fixture("gastos-exportado.xlsx");
        if std::env::var_os("OPENDOCX_UPDATE_FIXTURES").is_some() {
            std::fs::write(&path, &xlsx).unwrap();
        }
        let committed = std::fs::read(&path).unwrap();
        for name in [
            "xl/worksheets/sheet1.xml",
            "xl/styles.xml",
            "xl/sharedStrings.xml",
        ] {
            assert_eq!(part(&committed, name), part(&xlsx, name), "{name} changed");
        }
    }

    #[test]
    fn results_that_would_change_type_are_left_out() {
        let text = |value: &str| FormulaResult::Text {
            value: value.to_owned(),
        };
        assert_eq!(
            result_text(Some(&FormulaResult::Number { value: 1.5 })),
            "1.5"
        );
        assert_eq!(
            result_text(Some(&FormulaResult::Bool { value: true })),
            "TRUE"
        );
        assert_eq!(
            result_text(Some(&FormulaResult::Error {
                code: "#DIV/0!".into()
            })),
            "#DIV/0!"
        );
        assert_eq!(
            result_text(Some(&FormulaResult::Error {
                code: "#CYCLE!".into()
            })),
            ""
        );
        assert_eq!(result_text(Some(&text("hola"))), "hola");
        for odd in ["12", "inf", "NaN", "TRUE", "#N/A"] {
            assert_eq!(result_text(Some(&text(odd))), "", "{odd}");
        }
        assert_eq!(result_text(None), "");
    }

    #[test]
    fn names_the_worksheet_and_refuses_bad_input() {
        assert_eq!(sheet_name("Cuentas: 2026/09 [v2]"), "Cuentas 202609 v2");
        assert_eq!(sheet_name("  "), "Hoja1");
        assert_eq!(sheet_name("History"), "Hoja1");
        assert_eq!(sheet_name(&"x".repeat(40)).len(), 31);
        assert!(sheet_xlsx("{}").is_err());
        let far =
            r#"{"title":"","cells":[{"row":1048576,"col":0,"value":{"kind":"number","value":1}}]}"#;
        assert!(sheet_xlsx(far).is_err());
        let ok = r#"{"title":"","cells":[{"row":0,"col":0,"format":"number","value":{"kind":"number","value":1}}]}"#;
        let xlsx = sheet_xlsx(ok).unwrap();
        assert!(xlsx.starts_with(b"PK\x03\x04"));
        // «Número 1.234,50».
        assert!(part(&xlsx, "xl/styles.xml").contains(r##"formatCode="#,##0.00""##));
        // A lone number in row 1 is not a title row.
        assert!(!part(&xlsx, "xl/worksheets/sheet1.xml").contains("frozen"));
    }
}
