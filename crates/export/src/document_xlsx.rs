//! An invoice, quote or delivery note as an Excel file («Guardar en Excel»).
//!
//! It shows the same data as the PDF (`pdf::view`), with real formulas: change
//! a quantity or a price and the amounts and totals follow. Every formula also
//! carries the amount opendocx computed (integer cents), so programs that do
//! not recalculate show the exact figures of the document.

use crate::pdf::{view, PdfExtras};
use crate::xlsx::{euros, euros_text, parse_date, ReportError, DATE_FORMAT, MONEY_FORMAT};
use opendocx_core::model::{DocFont, Document, LogoPosition, Unit};
use rust_xlsxwriter::{
    Color, DocProperties, ExcelDateTime, Format, FormatAlign, FormatBorder, Formula, Image,
    Workbook, Worksheet,
};

/// Description, quantity, unit, price, amount (widths in characters).
const WIDTHS: [f64; 5] = [46.0, 11.0, 9.0, 15.0, 15.0];
const LAST: u16 = 4;
const LOGO_HEIGHT: f64 = 64.0;

struct Styles {
    text: Format,
    wrap: Format,
    strong: Format,
    title: Format,
    heading: Format,
    header: Format,
    header_right: Format,
    line: Format,
    quantity: Format,
    unit: Format,
    money: Format,
    label: Format,
    sum: Format,
    total_label: Format,
    total: Format,
    date: Format,
}

impl Styles {
    fn new(accent: Color, font: &str) -> Styles {
        let text = Format::new()
            .set_font_name(font)
            .set_font_size(10)
            .set_align(FormatAlign::Top);
        let rule = text
            .clone()
            .set_border_bottom(FormatBorder::Hair)
            .set_border_color(Color::RGB(0x00AA_AAAA));
        let header = text
            .clone()
            .set_bold()
            .set_background_color(accent)
            .set_font_color(Color::White)
            .set_align(FormatAlign::VerticalCenter);
        let label = text.clone().set_align(FormatAlign::Right);
        let sum = text.clone().set_num_format(MONEY_FORMAT);
        let total = |format: &Format| {
            format
                .clone()
                .set_bold()
                .set_font_size(13)
                .set_border_top(FormatBorder::Medium)
                .set_border_color(accent)
        };
        Styles {
            wrap: text.clone().set_text_wrap(),
            strong: text.clone().set_bold().set_font_size(12),
            title: text
                .clone()
                .set_bold()
                .set_font_size(18)
                .set_font_color(accent),
            heading: text
                .clone()
                .set_bold()
                .set_font_size(12)
                .set_font_color(accent),
            header_right: header.clone().set_align(FormatAlign::Right),
            header,
            line: rule.clone().set_text_wrap(),
            quantity: rule.clone().set_num_format("#,##0.###"),
            unit: rule.clone(),
            money: rule.set_num_format(MONEY_FORMAT),
            total_label: total(&label),
            total: total(&sum),
            label,
            sum,
            date: text
                .clone()
                .set_num_format(DATE_FORMAT)
                .set_align(FormatAlign::Left),
            text,
        }
    }
}

/// `#RRGGBB` as a colour; the purple of the app if it is not one.
fn colour(hex: &str) -> Color {
    hex.strip_prefix('#')
        .filter(|digits| digits.len() == 6)
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .map_or(Color::RGB(0x006D_28D9), Color::RGB)
}

fn unit(unit: Unit) -> &'static str {
    match unit {
        Unit::M2 => "m²",
        Unit::Ml => "ml",
        Unit::H => "h",
        Unit::Ud => "ud",
    }
}

/// Exact decimal text of a rate in basis points: 2100 → `0.2100`.
fn rate(bp: u32) -> String {
    format!("{}.{:04}", bp / 10_000, bp % 10_000)
}

/// Rows a text needs in `width` characters, so nothing is cut in print.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn row_height(text: &str, width: f64) -> f64 {
    let rows: usize = text
        .lines()
        .map(|line| ((line.chars().count() as f64 / width).ceil() as usize).max(1))
        .sum();
    (rows.max(1) as f64) * 13.5 + 3.0
}

/// A paragraph across the whole width; returns the next row.
fn paragraph(
    sheet: &mut Worksheet,
    row: u32,
    text: &str,
    format: &Format,
) -> Result<u32, ReportError> {
    sheet.merge_range(row, 0, row, LAST, text, format)?;
    sheet.set_row_height(row, row_height(text, WIDTHS.iter().sum::<f64>() * 0.95))?;
    Ok(row + 1)
}

/// The .xlsx of a document. `extras` as for the PDF.
pub fn document_xlsx(doc: &Document, extras: &PdfExtras) -> Result<Vec<u8>, ReportError> {
    let v = view(doc, extras);
    let font = match extras.style.font {
        DocFont::Sans => "Arial",
        DocFont::Serif => "Times New Roman",
    };
    let f = Styles::new(colour(&extras.style.accent), font);

    let mut workbook = Workbook::new();
    let author = v.issuer.name.trim();
    workbook.set_properties(
        &DocProperties::new()
            .set_title(&v.title)
            .set_author(if author.is_empty() {
                "opendocx"
            } else {
                author
            })
            .set_comment("Creado con opendocx"),
    );
    let sheet = workbook.add_worksheet();
    // Sheet names have at most 31 characters and none of []:*?/\.
    let name: String = v
        .title
        .chars()
        .filter(|c| !"[]:*?/\\'".contains(*c))
        .take(31)
        .collect();
    sheet.set_name(name)?;
    for (column, width) in (0u16..).zip(WIDTHS) {
        sheet.set_column_width(column, width)?;
    }

    let mut row = 0;
    if let Some(bytes) = &extras.logo {
        let logo = Image::new_from_buffer(bytes)?;
        let scale = LOGO_HEIGHT / logo.height().max(1.0);
        let logo = logo
            .set_scale_height(scale)
            .set_scale_width(scale)
            .set_alt_text(format!("Logotipo de {author}"));
        let column = match extras.style.logo_position {
            LogoPosition::Left => 0,
            LogoPosition::Center => 1,
            LogoPosition::Right => 3,
        };
        sheet.set_row_height(row, 54)?;
        sheet.insert_image(row, column, &logo)?;
        row += 1;
    }

    // Issuer on the left; kind, number and dates on the right.
    let top = row;
    sheet.write_with_format(row, 0, author, &f.strong)?;
    let mut left = row + 1;
    for line in v.issuer.lines.iter().filter(|l| !l.is_empty()) {
        sheet.write_with_format(left, 0, line, &f.wrap)?;
        left += 1;
    }
    let heading = if v.draft {
        format!("{} (borrador)", v.heading)
    } else {
        v.heading.clone()
    };
    sheet.write_with_format(top, 1, heading, &f.title)?;
    sheet.set_row_height(top, 26)?;
    let mut right = top + 1;
    if !v.number.is_empty() {
        sheet.write_with_format(right, 1, "Número", &f.text)?;
        sheet.write_with_format(right, 3, &v.number, &f.strong)?;
        right += 1;
    }
    for (label, date) in [
        ("Fecha", &doc.issue_date),
        ("Fecha de la operación", &doc.operation_date),
        ("Vencimiento", &doc.due_date),
    ] {
        let Some((y, m, d)) = date.as_deref().and_then(parse_date) else {
            continue;
        };
        sheet.write_with_format(right, 1, label, &f.text)?;
        sheet.write_datetime_with_format(right, 3, ExcelDateTime::from_ymd(y, m, d)?, &f.date)?;
        right += 1;
    }
    row = left.max(right) + 1;

    sheet.write_with_format(row, 0, "Cliente", &f.heading)?;
    row += 1;
    sheet.write_with_format(row, 0, &v.client.name, &f.strong)?;
    row += 1;
    for line in v.client.lines.iter().filter(|l| !l.is_empty()) {
        sheet.write_with_format(row, 0, line, &f.wrap)?;
        row += 1;
    }
    if !v.rectifies.is_empty() {
        row = paragraph(sheet, row + 1, &v.rectifies, &f.wrap)?;
    }
    row += 1;

    // The works.
    let header = row;
    for (column, title) in (0u16..).zip([
        "Descripción",
        "Cantidad",
        "Unidad",
        "Precio sin IVA",
        "Importe",
    ]) {
        let format = if matches!(column, 0 | 2) {
            &f.header
        } else {
            &f.header_right
        };
        sheet.write_with_format(row, column, title, format)?;
    }
    sheet.set_row_height(row, 20)?;
    sheet.set_repeat_rows(row, row)?;
    row += 1;
    for line in &doc.lines {
        let n = row + 1;
        sheet.write_with_format(row, 0, &line.description, &f.line)?;
        #[allow(clippy::cast_precision_loss)] // quantities are far below 2^53
        sheet.write_with_format(row, 1, line.quantity_milli as f64 / 1000.0, &f.quantity)?;
        sheet.write_with_format(row, 2, unit(line.unit), &f.unit)?;
        sheet.write_with_format(row, 3, euros(line.unit_price_cents), &f.money)?;
        let amount =
            Formula::new(format!("=ROUND(B{n}*D{n},2)")).set_result(euros_text(line.amount_cents));
        sheet.write_formula_with_format(row, 4, amount, &f.money)?;
        sheet.set_row_height(row, row_height(&line.description, WIDTHS[0]))?;
        row += 1;
    }
    let last = row; // 1-based number of the last line
    row += 1;

    // The totals, with the same labels as the PDF.
    let base = row + 1;
    let iva = base + 1;
    let has_irpf = doc.irpf_bp > 0;
    let mut formulas = vec![
        (
            if doc.lines.is_empty() {
                "=0".to_owned()
            } else {
                format!("=SUM(E{}:E{last})", header + 2)
            },
            doc.base_cents,
        ),
        (
            format!("=ROUND(E{base}*{},2)", rate(doc.iva_bp)),
            doc.iva_cents,
        ),
    ];
    if has_irpf {
        formulas.push((
            format!("=-ROUND(E{base}*{},2)", rate(doc.irpf_bp)),
            -doc.irpf_cents,
        ));
    }
    formulas.push((
        format!("=SUM(E{base}:E{})", iva + u32::from(has_irpf)),
        doc.total_cents,
    ));
    for (total, (formula, cents)) in v.totals.iter().zip(formulas) {
        let (label, value) = if total.strong {
            (&f.total_label, &f.total)
        } else {
            (&f.label, &f.sum)
        };
        sheet.merge_range(row, 1, row, 3, &total.label, label)?;
        let formula = Formula::new(formula).set_result(euros_text(cents));
        sheet.write_formula_with_format(row, 4, formula, value)?;
        if total.strong {
            sheet.set_row_height(row, 21)?;
        }
        row += 1;
    }

    for (title, lines) in [
        ("", v.legal.join("\n")),
        ("Forma de pago", v.payment.join("\n")),
        ("Notas", v.notes.clone()),
        ("", v.footer.clone()),
    ] {
        if lines.trim().is_empty() {
            continue;
        }
        row += 1;
        if !title.is_empty() {
            sheet.write_with_format(row, 0, title, &f.heading)?;
            row += 1;
        }
        row = paragraph(sheet, row, &lines, &f.wrap)?;
    }

    sheet.set_paper_size(9); // A4
    sheet.set_print_fit_to_pages(1, 0);
    sheet.set_margins(0.6, 0.6, 0.7, 0.8, 0.3, 0.4);
    sheet.set_footer("&R&8Página &P de &N");
    sheet.set_print_area(0, 0, row, LAST)?;
    sheet.set_screen_gridlines(false);
    Ok(workbook.save_to_buffer()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use opendocx_core::model::{
        ClientSnapshot, DocKind, DocStatus, DocumentStyle, Issuer, IvaMode, Line, PaymentStatus,
    };
    use std::io::Read;

    /// An invented invoice: 12,5 m² × 15,50 € + 1 ud × 47,50 €.
    fn invoice() -> Document {
        let line = |position, description: &str, quantity_milli, unit, price, amount_cents| Line {
            position,
            catalogue_item_id: None,
            description: description.to_owned(),
            quantity_milli,
            unit,
            unit_price_cents: price,
            amount_cents,
        };
        Document {
            id: "id-1".into(),
            kind: DocKind::Factura,
            status: DocStatus::Emitida,
            series_code: Some("F".into()),
            year: Some(2026),
            number: Some(1),
            display_number: Some("2026-001".into()),
            issue_date: Some("2026-03-10".into()),
            operation_date: None,
            due_date: Some("2026-04-09".into()),
            client_id: None,
            client: Some(ClientSnapshot {
                name: "Reformas Ejemplo SL".into(),
                nif: "B12345674".into(),
                address: "Avenida Imaginaria 2".into(),
                postal_code: "28002".into(),
                city: "Madrid".into(),
                ..ClientSnapshot::default()
            }),
            issuer: Some(Issuer {
                legal_name: "Pladur Inventado".into(),
                nif: "12345678Z".into(),
                address: "Calle Falsa 1".into(),
                postal_code: "28001".into(),
                city: "Madrid".into(),
                iban: "ES9121000418450200051332".into(),
                ..Issuer::default()
            }),
            iva_mode: IvaMode::General,
            iva_bp: 2100,
            irpf_bp: 1500,
            lines: vec![
                line(
                    1,
                    "=1+1 Tabique de pladur con aislamiento de lana de roca de 48 mm a dos caras",
                    12_500,
                    Unit::M2,
                    1_550,
                    19_375,
                ),
                line(2, "Remates", 1_000, Unit::Ud, 4_750, 4_750),
            ],
            base_cents: 24_125,
            iva_cents: 5_066,
            irpf_cents: 3_619,
            total_cents: 25_572,
            legal_text: String::new(),
            notes: "Acceso por el garaje.".into(),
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

    fn extras() -> PdfExtras {
        PdfExtras {
            footer: "Gracias por su confianza.".into(),
            logo: None,
            style: DocumentStyle::default(),
        }
    }

    fn part(bytes: &[u8], name: &str) -> String {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut text = String::new();
        zip.by_name(name)
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        text
    }

    #[test]
    fn has_every_datum_and_formulas_with_the_exact_amounts() {
        let bytes = document_xlsx(&invoice(), &extras()).unwrap();
        if let Ok(path) = std::env::var("OPENDOCX_WRITE_XLSX") {
            std::fs::write(path, &bytes).unwrap();
        }
        let strings = part(&bytes, "xl/sharedStrings.xml");
        for text in [
            "Pladur Inventado",
            "NIF: 12345678Z",
            "Calle Falsa 1",
            "2026-001",
            "Reformas Ejemplo SL",
            "NIF: B12345674",
            "Base imponible",
            "IVA (21 %)",
            "Retención IRPF (15 %)",
            "Total",
            "ES9121000418450200051332",
            "Acceso por el garaje.",
            "Gracias por su confianza.",
        ] {
            assert!(strings.contains(text), "{text}");
        }
        // User text is text, never a formula.
        assert!(strings.contains("=1+1 Tabique"));
        let sheet = part(&bytes, "xl/worksheets/sheet1.xml");
        for (formula, value) in [
            ("ROUND(B", "193.75"),
            ("SUM(E", "241.25"),
            ("*0.2100,2)", "50.66"),
            ("-ROUND(E", "-36.19"),
        ] {
            let at = sheet.find(formula).unwrap_or_else(|| panic!("{formula}"));
            let after = &sheet[at..];
            let shown = &after[after.find("<v>").unwrap() + 3..after.find("</v>").unwrap()];
            assert_eq!(shown, value, "{formula}");
        }
        assert!(sheet.contains("<v>255.72</v>"));
        assert!(part(&bytes, "xl/workbook.xml").contains("Factura 2026-001"));
    }

    #[test]
    fn a_draft_quote_without_lines_or_data_is_still_a_file() {
        let mut doc = invoice();
        doc.kind = DocKind::Presupuesto;
        doc.status = DocStatus::Borrador;
        doc.display_number = None;
        doc.client = None;
        doc.lines.clear();
        (
            doc.base_cents,
            doc.iva_cents,
            doc.irpf_cents,
            doc.total_cents,
        ) = (0, 0, 0, 0);
        doc.irpf_bp = 0;
        let bytes = document_xlsx(&doc, &extras()).unwrap();
        let strings = part(&bytes, "xl/sharedStrings.xml");
        assert!(strings.contains("(borrador)"));
        assert!(!strings.contains("Retención IRPF"));
    }

    #[test]
    fn rates_are_written_exactly() {
        assert_eq!(rate(2100), "0.2100");
        assert_eq!(rate(150), "0.0150");
        assert_eq!(rate(10_000), "1.0000");
    }
}
