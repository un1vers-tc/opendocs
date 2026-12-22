//! Quarterly report of issued invoices (.xlsx) for the gestor (docs/PLAN.md 2.9).
//!
//! Only data frozen when each invoice was issued is used (number, date, client
//! snapshot, amounts). Corrective invoices keep their own sign: one that
//! cancels an invoice has negative amounts, so the totals row nets them out.

use opendocx_core::model::{DocKind, DocStatus, Document, IvaMode, PaymentStatus};
use rust_xlsxwriter::{
    DocProperties, ExcelDateTime, Format, FormatBorder, Formula, Workbook, XlsxError,
};

/// Money cells: euros with two decimals ("1.234,56 €" with Spanish settings).
pub const MONEY_FORMAT: &str = "#,##0.00 \"€\"";
/// Date cells: real Excel dates shown as dd/mm/aaaa.
pub const DATE_FORMAT: &str = "dd/mm/yyyy";

/// Column titles and widths (in characters).
/// «Tipo de IVA» lets the gestor split the bases by rate (modelo 303);
/// «Retención IRPF» is shown positive and subtracted: Total = Base + IVA − IRPF.
const COLUMNS: [(&str, f64); 10] = [
    ("Número", 14.0),
    ("Fecha", 12.0),
    ("Cliente", 38.0),
    ("NIF", 14.0),
    ("Tipo de IVA", 12.0),
    ("Base", 14.0),
    ("IVA", 13.0),
    ("Retención IRPF", 16.0),
    ("Total", 14.0),
    ("Estado", 12.0),
];
/// Letters of the money columns (Base, IVA, IRPF, Total) for the SUM formulas.
const MONEY_LETTERS: [&str; 4] = ["F", "G", "H", "I"];
const IVA_TYPE_COLUMN: u16 = 4;
const FIRST_MONEY_COLUMN: u16 = 5;
const STATE_COLUMN: u16 = 9;

/// «21 %», «10 %» or «ISP» (inversión del sujeto pasivo).
fn iva_type(doc: &Document) -> String {
    match doc.iva_mode {
        IvaMode::Isp => "ISP".to_owned(),
        IvaMode::General | IvaMode::Reducido => {
            let whole = doc.iva_bp / 100;
            match doc.iva_bp % 100 {
                0 => format!("{whole} %"),
                rest => format!("{whole},{rest:02} %").replace("0 %", " %"),
            }
        }
    }
}

#[derive(Debug)]
pub struct ReportError(pub String);

impl std::fmt::Display for ReportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "quarterly report: {}", self.0)
    }
}

impl std::error::Error for ReportError {}

impl From<XlsxError> for ReportError {
    fn from(error: XlsxError) -> Self {
        ReportError(error.to_string())
    }
}

/// "T1 2026": sheet name and part of the file name.
pub fn quarter_label(year: i32, quarter: u8) -> String {
    format!("T{quarter} {year}")
}

/// File name of the report: "Facturas T1 2026.xlsx".
pub fn quarter_file_name(year: i32, quarter: u8) -> String {
    format!("Facturas {}.xlsx", quarter_label(year, quarter))
}

/// `YYYY-MM-DD` → (year, month, day).
pub(crate) fn parse_date(date: &str) -> Option<(u16, u8, u8)> {
    let mut parts = date.trim().splitn(3, '-');
    let year: u16 = parts.next()?.parse().ok()?;
    let month: u8 = parts.next()?.parse().ok()?;
    let day: u8 = parts.next()?.parse().ok()?;
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then_some((year, month, day))
}

/// True when `date` (`YYYY-MM-DD`) falls in that quarter of that year.
pub fn in_quarter(date: &str, year: i32, quarter: u8) -> bool {
    parse_date(date)
        .is_some_and(|(y, month, _)| i32::from(y) == year && (month - 1) / 3 + 1 == quarter)
}

/// Issued invoices and corrective invoices of the quarter (by issue date),
/// oldest first. Drafts, quotes and delivery notes are left out.
pub fn report_rows(docs: &[Document], year: i32, quarter: u8) -> Vec<&Document> {
    let mut rows: Vec<&Document> = docs
        .iter()
        .filter(|doc| doc.kind.is_fiscal() && doc.status == DocStatus::Emitida)
        .filter(|doc| {
            doc.issue_date
                .as_deref()
                .is_some_and(|date| in_quarter(date, year, quarter))
        })
        .collect();
    rows.sort_by(|a, b| {
        (&a.issue_date, a.kind == DocKind::Rectificativa, a.number).cmp(&(
            &b.issue_date,
            b.kind == DocKind::Rectificativa,
            b.number,
        ))
    });
    rows
}

/// Exact decimal text of an amount in cents ("-1234.50"), used as the cached
/// value of the total formulas.
pub(crate) fn euros_text(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

#[allow(clippy::cast_precision_loss)] // invoice amounts are far below 2^53 cents
pub(crate) fn euros(cents: i64) -> f64 {
    cents as f64 / 100.0
}

/// Builds the report: one row per issued invoice or corrective invoice of the
/// quarter, then a totals row with SUM formulas (and their computed values,
/// so viewers that do not recalculate still show them).
pub fn quarter_report(docs: &[Document], year: i32, quarter: u8) -> Result<Vec<u8>, ReportError> {
    if !(1..=4).contains(&quarter) || !(1900..=9999).contains(&year) {
        return Err(ReportError(format!("no such quarter: {quarter} {year}")));
    }
    let rows = report_rows(docs, year, quarter);
    let label = quarter_label(year, quarter);

    let mut workbook = Workbook::new();
    let author = rows
        .iter()
        .rev()
        .filter_map(|doc| doc.issuer.as_ref())
        .map(|issuer| issuer.legal_name.trim())
        .find(|name| !name.is_empty())
        .unwrap_or("opendocx");
    workbook.set_properties(
        &DocProperties::new()
            .set_title(format!("Facturas {label}"))
            .set_subject(format!(
                "Facturas y facturas rectificativas emitidas en el trimestre {label}"
            ))
            .set_author(author)
            .set_comment("Creado con opendocx"),
    );

    let header = Format::new()
        .set_bold()
        .set_border_bottom(FormatBorder::Thin);
    let money = Format::new().set_num_format(MONEY_FORMAT);
    let date = Format::new().set_num_format(DATE_FORMAT);
    let bold = Format::new().set_bold().set_border_top(FormatBorder::Thin);
    let bold_money = money.clone().set_bold().set_border_top(FormatBorder::Thin);

    let sheet = workbook.add_worksheet();
    sheet.set_name(&label)?;
    for (column, (title, width)) in (0u16..).zip(COLUMNS) {
        sheet.write_string_with_format(0, column, title, &header)?;
        sheet.set_column_width(column, width)?;
    }
    sheet.set_freeze_panes(1, 0)?;
    sheet.set_repeat_rows(0, 0)?;
    sheet.set_landscape();
    sheet.set_print_fit_to_pages(1, 0);

    let mut sums = [0i64; 4];
    for (row, doc) in (1u32..).zip(&rows) {
        let client = doc.client.as_ref();
        sheet.write_string(row, 0, doc.display_number.as_deref().unwrap_or_default())?;
        let issue_date = doc.issue_date.as_deref().unwrap_or_default();
        match parse_date(issue_date) {
            Some((y, m, d)) => sheet.write_datetime_with_format(
                row,
                1,
                ExcelDateTime::from_ymd(y, m, d)?,
                &date,
            )?,
            None => sheet.write_string(row, 1, issue_date)?,
        };
        sheet.write_string(row, 2, client.map_or("", |c| c.name.trim()))?;
        sheet.write_string(row, 3, client.map_or("", |c| c.nif.trim()))?;
        sheet.write_string(row, IVA_TYPE_COLUMN, iva_type(doc))?;
        let amounts = [
            doc.base_cents,
            doc.iva_cents,
            doc.irpf_cents,
            doc.total_cents,
        ];
        for ((column, amount), sum) in (FIRST_MONEY_COLUMN..).zip(amounts).zip(&mut sums) {
            sheet.write_number_with_format(row, column, euros(amount), &money)?;
            *sum += amount;
        }
        // A rectificativa is not paid or collected by itself.
        let state = match (doc.kind, doc.payment_status) {
            (DocKind::Rectificativa, _) => "—",
            (_, PaymentStatus::Pagada) => "Pagada",
            (_, PaymentStatus::Pendiente) => "Pendiente",
        };
        sheet.write_string(row, STATE_COLUMN, state)?;
    }

    // Excel row numbers (1-based) of the first and last data rows; with no
    // invoices a note takes the only data row so the formulas stay valid.
    let last_data =
        u32::try_from(rows.len().max(1)).map_err(|_| ReportError("too many rows".to_owned()))? + 1;
    if rows.is_empty() {
        sheet.write_string(1, 0, "No hay facturas emitidas en este trimestre.")?;
    } else {
        sheet.autofilter(0, 0, last_data - 1, STATE_COLUMN)?;
    }
    let totals_row = last_data;
    sheet.write_string_with_format(totals_row, 0, "Total", &bold)?;
    for column in 1..FIRST_MONEY_COLUMN {
        sheet.write_blank(totals_row, column, &bold)?;
    }
    for ((column, letter), sum) in (FIRST_MONEY_COLUMN..).zip(MONEY_LETTERS).zip(sums) {
        let formula = Formula::new(format!("=SUM({letter}2:{letter}{last_data})"))
            .set_result(euros_text(sum));
        sheet.write_formula_with_format(totals_row, column, formula, &bold_money)?;
    }
    sheet.write_blank(totals_row, STATE_COLUMN, &bold)?;

    Ok(workbook.save_to_buffer()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use opendocx_core::model::{ClientSnapshot, Issuer, IvaMode};
    use std::io::Read;

    fn doc(number: &str, date: &str, kind: DocKind, cents: [i64; 4], iva: IvaMode) -> Document {
        let [base_cents, iva_cents, irpf_cents, total_cents] = cents;
        Document {
            id: format!("id-{number}"),
            kind,
            status: DocStatus::Emitida,
            series_code: None,
            year: Some(2026),
            number: number.rsplit('-').next().and_then(|n| n.parse().ok()),
            display_number: Some(number.to_owned()),
            issue_date: Some(date.to_owned()),
            operation_date: None,
            due_date: None,
            client_id: Some("c1".to_owned()),
            client: Some(ClientSnapshot {
                name: "Reformas Ejemplo SL".to_owned(),
                nif: "B00000000".to_owned(),
                ..ClientSnapshot::default()
            }),
            issuer: Some(Issuer {
                legal_name: "Pladur Inventado".to_owned(),
                ..Issuer::default()
            }),
            iva_mode: iva,
            iva_bp: if iva == IvaMode::Isp { 0 } else { 2100 },
            irpf_bp: 0,
            lines: Vec::new(),
            base_cents,
            iva_cents,
            irpf_cents,
            total_cents,
            legal_text: String::new(),
            notes: String::new(),
            payment_status: PaymentStatus::Pendiente,
            paid_at: None,
            rectifies_id: None,
            rectification_reason: None,
            source_id: None,
            template_id: None,
            ready_to_issue: false,
            archived: false,
            issued_at: Some(1),
            issued_by_device: None,
            content_hash: None,
            footer_text: None,
            rectified_by: None,
            invoiced_in: None,
        }
    }

    fn part(zip: &mut zip::ZipArchive<std::io::Cursor<Vec<u8>>>, name: &str) -> String {
        let mut text = String::new();
        zip.by_name(name)
            .unwrap_or_else(|_| panic!("{name} missing"))
            .read_to_string(&mut text)
            .unwrap();
        text.replace("&quot;", "\"").replace("&amp;", "&")
    }

    /// The `<c r="…">…</c>` element of a cell, or "" if it is not written.
    fn cell<'a>(sheet: &'a str, reference: &str) -> &'a str {
        let open = format!("<c r=\"{reference}\"");
        let Some(start) = sheet.find(&open) else {
            return "";
        };
        let rest = &sheet[start..];
        let end = match (rest.find("/>"), rest.find("</c>")) {
            (Some(short), Some(long)) if short < long && !rest[..short].contains('>') => short + 2,
            (_, Some(long)) => long + 4,
            (Some(short), None) => short + 2,
            (None, None) => rest.len(),
        };
        &rest[..end]
    }

    fn between<'a>(text: &'a str, open: &str, close: &str) -> &'a str {
        text.split_once(open)
            .and_then(|(_, rest)| rest.split_once(close))
            .map_or("", |(inside, _)| inside)
    }

    /// Text of a shared-string cell.
    fn text(sheet: &str, strings: &[String], reference: &str) -> String {
        let index: usize = between(cell(sheet, reference), "<v>", "</v>")
            .parse()
            .unwrap_or_else(|_| panic!("{reference} is not text"));
        strings[index].clone()
    }

    #[test]
    fn builds_the_quarter_report() {
        let mut paid = doc(
            "2026-002",
            "2026-02-03",
            DocKind::Factura,
            [50_000, 10_500, 7_500, 53_000],
            IvaMode::General,
        );
        paid.payment_status = PaymentStatus::Pagada;
        paid.irpf_bp = 1500;
        let mut draft = doc(
            "x",
            "2026-01-20",
            DocKind::Factura,
            [1, 0, 0, 1],
            IvaMode::General,
        );
        draft.status = DocStatus::Borrador;
        let docs = vec![
            doc(
                "2026-001",
                "2026-01-15",
                DocKind::Factura,
                [100_000, 21_000, 0, 121_000],
                IvaMode::General,
            ),
            // Rectificativa cancelling 2026-001: stored with negative amounts.
            doc(
                "R-2026-001",
                "2026-03-31",
                DocKind::Rectificativa,
                [-100_000, -21_000, 0, -121_000],
                IvaMode::General,
            ),
            paid,
            doc(
                "2026-003",
                "2026-03-10",
                DocKind::Factura,
                [80_050, 0, 0, 80_050],
                IvaMode::Isp,
            ),
            // Out of the report: other quarter, other year, draft, quote, delivery note.
            doc(
                "2026-004",
                "2026-04-01",
                DocKind::Factura,
                [9, 0, 0, 9],
                IvaMode::General,
            ),
            doc(
                "2025-050",
                "2025-02-01",
                DocKind::Factura,
                [9, 0, 0, 9],
                IvaMode::General,
            ),
            draft,
            doc(
                "P-2026-001",
                "2026-01-05",
                DocKind::Presupuesto,
                [9, 0, 0, 9],
                IvaMode::General,
            ),
            doc(
                "A-2026-001",
                "2026-01-05",
                DocKind::Albaran,
                [9, 0, 0, 9],
                IvaMode::General,
            ),
        ];

        let bytes = quarter_report(&docs, 2026, 1).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let workbook = part(&mut zip, "xl/workbook.xml");
        let sheet = part(&mut zip, "xl/worksheets/sheet1.xml");
        let styles = part(&mut zip, "xl/styles.xml");
        let core = part(&mut zip, "docProps/core.xml");
        let shared = part(&mut zip, "xl/sharedStrings.xml");
        let strings: Vec<String> = shared
            .split("<si>")
            .skip(1)
            .map(|si| between(si, ">", "</t>").to_owned())
            .collect();

        assert!(workbook.contains("<sheet name=\"T1 2026\""));
        assert!(core.contains("<dc:title>Facturas T1 2026</dc:title>"));
        assert!(core.contains("<dc:creator>Pladur Inventado</dc:creator>"));
        // Bold header row, frozen.
        assert!(sheet.contains("<pane ySplit=\"1\" topLeftCell=\"A2\""));
        assert!(styles.contains("<b/>"));
        let headers: Vec<String> = ["A1", "B1", "C1", "D1", "E1", "F1", "G1", "H1", "I1", "J1"]
            .iter()
            .map(|r| text(&sheet, &strings, r))
            .collect();
        assert_eq!(
            headers,
            [
                "Número",
                "Fecha",
                "Cliente",
                "NIF",
                "Tipo de IVA",
                "Base",
                "IVA",
                "Retención IRPF",
                "Total",
                "Estado"
            ]
        );
        assert!(sheet.contains("<cols>"));

        // Rows by date: 001, 002, 003 (ISP), R-001 (negative).
        let numbers: Vec<String> = (2..=5)
            .map(|row| text(&sheet, &strings, &format!("A{row}")))
            .collect();
        assert_eq!(numbers, ["2026-001", "2026-002", "2026-003", "R-2026-001"]);
        assert_eq!(text(&sheet, &strings, "C2"), "Reformas Ejemplo SL");
        assert_eq!(text(&sheet, &strings, "D2"), "B00000000");
        assert_eq!(text(&sheet, &strings, "J2"), "Pendiente");
        assert_eq!(text(&sheet, &strings, "J3"), "Pagada");
        assert_eq!(
            text(&sheet, &strings, "J5"),
            "—",
            "a rectificativa has no payment state"
        );
        assert_eq!(text(&sheet, &strings, "E2"), "21 %");
        assert_eq!(text(&sheet, &strings, "E4"), "ISP");
        assert_eq!(between(cell(&sheet, "H3"), "<v>", "</v>"), "75");
        assert_eq!(
            between(cell(&sheet, "G4"), "<v>", "</v>"),
            "0",
            "ISP: no VAT"
        );
        assert_eq!(between(cell(&sheet, "F4"), "<v>", "</v>"), "800.5");
        assert_eq!(between(cell(&sheet, "F5"), "<v>", "</v>"), "-1000");
        assert_eq!(between(cell(&sheet, "I5"), "<v>", "</v>"), "-1210");
        assert_eq!(cell(&sheet, "A7"), "", "excluded documents are not listed");

        // Real dates: 15/01/2026 is serial 46037, shown as dd/mm/yyyy.
        assert_eq!(between(cell(&sheet, "B2"), "<v>", "</v>"), "46037");
        assert!(styles.contains(&format!("formatCode=\"{DATE_FORMAT}\"")));
        assert!(styles.contains(&format!("formatCode=\"{MONEY_FORMAT}\"")));
        // Date and money cells use those formats (style ids differ from plain cells).
        assert!(cell(&sheet, "B2").contains(" s=\""));
        assert!(cell(&sheet, "F2").contains(" s=\""));

        // Totals row with formulas and cached values.
        assert_eq!(text(&sheet, &strings, "A6"), "Total");
        let total = |r: &str| {
            let c = cell(&sheet, r);
            (
                between(c, "<f>", "</f>").to_owned(),
                between(c, "<v>", "</v>").to_owned(),
            )
        };
        assert_eq!(total("F6"), ("SUM(F2:F5)".to_owned(), "1300.50".to_owned()));
        assert_eq!(total("G6"), ("SUM(G2:G5)".to_owned(), "105.00".to_owned()));
        assert_eq!(total("H6"), ("SUM(H2:H5)".to_owned(), "75.00".to_owned()));
        assert_eq!(total("I6"), ("SUM(I2:I5)".to_owned(), "1330.50".to_owned()));
    }

    #[test]
    fn empty_quarter_and_helpers() {
        let bytes = quarter_report(&[], 2026, 4).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let sheet = part(&mut zip, "xl/worksheets/sheet1.xml");
        assert!(between(cell(&sheet, "F3"), "<f>", "</f>") == "SUM(F2:F2)");
        assert!(quarter_report(&[], 2026, 5).is_err());
        assert_eq!(quarter_file_name(2026, 1), "Facturas T1 2026.xlsx");
        assert!(in_quarter("2026-03-31", 2026, 1));
        assert!(!in_quarter("2026-04-01", 2026, 1));
        assert!(in_quarter("2026-12-31", 2026, 4));
        assert!(!in_quarter("", 2026, 1));
        assert_eq!(euros_text(-5), "-0.05");
    }
}
