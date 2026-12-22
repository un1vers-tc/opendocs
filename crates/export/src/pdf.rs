//! Tagged PDF of a document through an embedded Typst compiler.
//!
//! The document is turned into a small JSON "view" (texts already formatted
//! in Spanish) and given to `typst/factura.typ` as `sys.inputs.data`. Only
//! the bundled Liberation Sans fonts are used, so the result is the same on
//! every device and no system font (never Arial) is embedded.

use opendocx_core::dates;
use opendocx_core::model::{
    DocFont, DocKind, DocStatus, Document, DocumentStyle, IvaMode, LogoPosition, Unit,
};
use opendocx_core::money::format_cents;
use serde::Serialize;
use std::sync::LazyLock;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Dict, IntoValue, Str};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;

const TEMPLATE: &str = include_str!("../typst/factura.typ");
const FONT_FILES: [&[u8]; 10] = [
    include_bytes!("../fonts/LiberationSans-Regular.ttf"),
    include_bytes!("../fonts/LiberationSans-Bold.ttf"),
    include_bytes!("../fonts/LiberationSans-Italic.ttf"),
    include_bytes!("../fonts/LiberationSans-BoldItalic.ttf"),
    include_bytes!("../fonts/LiberationSerif-Regular.ttf"),
    include_bytes!("../fonts/LiberationSerif-Bold.ttf"),
    include_bytes!("../fonts/LiberationSerif-Italic.ttf"),
    include_bytes!("../fonts/LiberationSerif-BoldItalic.ttf"),
    include_bytes!("../fonts/LiberationMono-Regular.ttf"),
    include_bytes!("../fonts/LiberationMono-Bold.ttf"),
];

/// The bundled fonts, shared with the editor's PDF (`crate::editor`).
pub(crate) static FONTS: LazyLock<(Vec<Font>, LazyHash<FontBook>)> = LazyLock::new(|| {
    let fonts: Vec<Font> = FONT_FILES
        .iter()
        .flat_map(|data| Font::iter(Bytes::new(*data)))
        .collect();
    let book = LazyHash::new(FontBook::from_fonts(&fonts));
    (fonts, book)
});

/// Settings that are not part of the frozen document.
#[derive(Debug, Clone, Default)]
pub struct PdfExtras {
    /// Footer text from Ajustes (for example the registry data).
    pub footer: String,
    /// The issuer's logo as PNG bytes (from the blob store), if any.
    pub logo: Option<Vec<u8>>,
    /// Accent colour, font and logo position chosen in Ajustes.
    pub style: DocumentStyle,
}

/// Name under which the template reads the logo (the only file it can read).
const LOGO_FILE: &str = "logo.png";

#[derive(Debug)]
pub struct PdfError(pub String);

impl std::fmt::Display for PdfError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PDF: {}", self.0)
    }
}

impl std::error::Error for PdfError {}

#[derive(Serialize)]
pub(crate) struct Party {
    pub(crate) name: String,
    pub(crate) lines: Vec<String>,
}

#[derive(Serialize)]
pub(crate) struct LineView {
    description: String,
    quantity: String,
    price: String,
    amount: String,
}

#[derive(Serialize)]
pub(crate) struct TotalView {
    pub(crate) label: String,
    pub(crate) value: String,
    pub(crate) strong: bool,
}

#[derive(Serialize)]
pub(crate) struct View {
    pub(crate) title: String,
    pub(crate) heading: String,
    pub(crate) number: String,
    pub(crate) draft: bool,
    pub(crate) issue_date: String,
    pub(crate) operation_date: String,
    pub(crate) due_date: String,
    pub(crate) issuer: Party,
    pub(crate) client: Party,
    pub(crate) rectifies: String,
    pub(crate) lines: Vec<LineView>,
    pub(crate) totals: Vec<TotalView>,
    pub(crate) legal: Vec<String>,
    pub(crate) payment: Vec<String>,
    pub(crate) notes: String,
    pub(crate) footer: String,
    pub(crate) logo: bool,
    pub(crate) accent: String,
    pub(crate) font: &'static str,
    pub(crate) logo_position: &'static str,
}

fn euros(cents: i64) -> String {
    format!("{} €", format_cents(cents))
}

fn percent(bp: u32) -> String {
    let (whole, fraction) = (bp / 100, bp % 100);
    if fraction == 0 {
        format!("{whole} %")
    } else {
        format!(
            "{whole},{} %",
            format!("{fraction:02}").trim_end_matches('0')
        )
    }
}

fn quantity(milli: i64, unit: Unit) -> String {
    let sign = if milli < 0 { "-" } else { "" };
    let abs = milli.unsigned_abs();
    let fraction = format!("{:03}", abs % 1000);
    let fraction = fraction.trim_end_matches('0');
    let unit = match unit {
        Unit::M2 => "m²",
        Unit::Ml => "ml",
        Unit::H => "h",
        Unit::Ud => "ud",
    };
    if fraction.is_empty() {
        format!("{sign}{} {unit}", abs / 1000)
    } else {
        format!("{sign}{},{fraction} {unit}", abs / 1000)
    }
}

fn date(value: &Option<String>) -> String {
    value.as_deref().map(dates::display).unwrap_or_default()
}

fn address_lines(address: &str, postal_code: &str, city: &str, province: &str) -> Vec<String> {
    let place = [postal_code, city]
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ");
    let place = match (place.is_empty(), province.is_empty()) {
        (false, false) => format!("{place} ({province})"),
        (true, false) => province.to_owned(),
        _ => place,
    };
    vec![address.to_owned(), place]
}

/// Every text of the document, ready to be laid out (PDF and Excel).
pub(crate) fn view(doc: &Document, extras: &PdfExtras) -> View {
    let kind = match doc.kind {
        DocKind::Factura => "Factura",
        DocKind::Rectificativa => "Factura rectificativa",
        DocKind::Presupuesto => "Presupuesto",
        DocKind::Albaran => "Albarán",
    };
    let draft = doc.status == DocStatus::Borrador;
    let number = doc.display_number.clone().unwrap_or_default();
    let title = if number.is_empty() {
        format!("{kind} (borrador)")
    } else {
        format!("{kind} {number}")
    };

    let issuer = doc.issuer.clone().unwrap_or_default();
    let mut issuer_lines = vec![format!("NIF: {}", issuer.nif)];
    issuer_lines.extend(address_lines(
        &issuer.address,
        &issuer.postal_code,
        &issuer.city,
        &issuer.province,
    ));
    issuer_lines.extend(
        [&issuer.phone, &issuer.email]
            .into_iter()
            .filter(|s| !s.is_empty())
            .cloned(),
    );

    let client = doc.client.clone().unwrap_or_default();
    let mut client_lines = Vec::new();
    if !client.nif.is_empty() {
        client_lines.push(format!("NIF: {}", client.nif));
    }
    client_lines.extend(address_lines(
        &client.address,
        &client.postal_code,
        &client.city,
        &client.province,
    ));
    if !client.country.is_empty() && client.country != "ES" {
        client_lines.push(client.country.clone());
    }

    let mut totals = vec![
        TotalView {
            label: "Base imponible".into(),
            value: euros(doc.base_cents),
            strong: false,
        },
        TotalView {
            label: if doc.iva_mode == IvaMode::Isp {
                "IVA (inversión del sujeto pasivo)".into()
            } else {
                format!("IVA ({})", percent(doc.iva_bp))
            },
            value: euros(doc.iva_cents),
            strong: false,
        },
    ];
    if doc.irpf_bp > 0 {
        totals.push(TotalView {
            label: format!("Retención IRPF ({})", percent(doc.irpf_bp)),
            value: euros(-doc.irpf_cents),
            strong: false,
        });
    }
    totals.push(TotalView {
        label: "Total".into(),
        value: euros(doc.total_cents),
        strong: true,
    });

    let mut payment = Vec::new();
    if doc.kind == DocKind::Factura && !issuer.iban.is_empty() {
        payment.push(format!(
            "Transferencia bancaria a la cuenta (IBAN) {}",
            issuer.iban
        ));
    }

    let legal: Vec<String> = doc
        .legal_text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_owned)
        .collect();
    // The reference to the corrected invoice is shown in its own box.
    let (rectifies, legal): (Vec<String>, Vec<String>) = legal
        .into_iter()
        .partition(|l| doc.kind == DocKind::Rectificativa && l.starts_with("Rectifica la factura"));
    let mut legal = legal;
    if draft && doc.kind.is_fiscal() {
        legal.insert(0, "BORRADOR — sin validez como factura.".into());
    }

    View {
        title,
        heading: kind.into(),
        number,
        draft,
        issue_date: date(&doc.issue_date),
        operation_date: if doc.operation_date.is_some() && doc.operation_date != doc.issue_date {
            date(&doc.operation_date)
        } else {
            String::new()
        },
        due_date: date(&doc.due_date),
        issuer: Party {
            name: issuer.legal_name,
            lines: issuer_lines,
        },
        client: Party {
            name: client.name,
            lines: client_lines,
        },
        rectifies: rectifies.join(" "),
        lines: doc
            .lines
            .iter()
            .map(|line| LineView {
                description: line.description.clone(),
                quantity: quantity(line.quantity_milli, line.unit),
                price: euros(line.unit_price_cents),
                amount: euros(line.amount_cents),
            })
            .collect(),
        totals,
        legal,
        payment,
        notes: doc.notes.clone(),
        footer: extras.footer.clone(),
        logo: extras.logo.is_some(),
        accent: extras.style.accent.clone(),
        font: match extras.style.font {
            DocFont::Sans => "Liberation Sans",
            DocFont::Serif => "Liberation Serif",
        },
        logo_position: match extras.style.logo_position {
            LogoPosition::Left => "left",
            LogoPosition::Right => "right",
            LogoPosition::Center => "center",
        },
    }
}

struct DocWorld {
    library: LazyHash<Library>,
    main: Source,
    logo: Option<Bytes>,
}

impl World for DocWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &FONTS.1
    }

    fn main(&self) -> FileId {
        self.main.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main.id() {
            Ok(self.main.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let path = id.get();
        match &self.logo {
            Some(logo)
                if *path.root() == VirtualRoot::Project
                    && path.vpath().get_without_slash() == LOGO_FILE =>
            {
                Ok(logo.clone())
            }
            _ => Err(FileError::AccessDenied),
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        FONTS.0.get(index).cloned()
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        None
    }
}

/// Renders `doc` as a tagged PDF (Spanish language, document title set).
/// The data the template prints, as JSON. Tests use it to check every
/// mandatory field without parsing the compressed PDF.
#[doc(hidden)]
pub fn view_json(doc: &Document, extras: &PdfExtras) -> String {
    serde_json::to_string(&view(doc, extras)).unwrap_or_default()
}

pub fn document_pdf(doc: &Document, extras: &PdfExtras) -> Result<Vec<u8>, PdfError> {
    let data = serde_json::to_string(&view(doc, extras)).map_err(|e| PdfError(e.to_string()))?;
    let inputs: Dict = [(Str::from("data"), data.as_str().into_value())]
        .into_iter()
        .collect();
    let path = VirtualPath::new("factura.typ").map_err(|e| PdfError(format!("{e:?}")))?;
    let id = FileId::new(RootedPath::new(VirtualRoot::Project, path));
    let world = DocWorld {
        library: LazyHash::new(Library::builder().with_inputs(inputs).build()),
        main: Source::new(id, TEMPLATE.to_owned()),
        logo: extras.logo.clone().map(Bytes::new),
    };
    let compiled: PagedDocument = typst::compile(&world).output.map_err(|errors| {
        PdfError(
            errors
                .iter()
                .map(|e| e.message.to_string())
                .collect::<Vec<_>>()
                .join("; "),
        )
    })?;
    typst_pdf::pdf(&compiled, &PdfOptions::default()).map_err(|errors| {
        PdfError(
            errors
                .iter()
                .map(|e| e.message.to_string())
                .collect::<Vec<_>>()
                .join("; "),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_quantities_rates_and_addresses() {
        assert_eq!(quantity(12_500, Unit::M2), "12,5 m²");
        assert_eq!(quantity(-1_000, Unit::Ud), "-1 ud");
        assert_eq!(quantity(125, Unit::H), "0,125 h");
        assert_eq!(percent(2100), "21 %");
        assert_eq!(percent(1050), "10,5 %");
        assert_eq!(
            address_lines("Calle Falsa 1", "28001", "Madrid", "Madrid"),
            ["Calle Falsa 1", "28001 Madrid (Madrid)"]
        );
    }
}
