//! Data model shared by storage, exports and the UI (as JSON). See docs/PLAN.md §4.

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Declares an enum stored as text in SQLite and in JSON.
macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name {
            $(#[serde(rename = $text)] $variant),+
        }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }

            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some(Self::$variant),)+ _ => None }
            }
        }

        impl ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
                Ok(ToSqlOutput::from(self.as_str()))
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                Self::parse(value.as_str()?).ok_or(FromSqlError::InvalidType)
            }
        }
    };
}

text_enum!(
    /// Kind of document.
    DocKind {
        Factura => "factura",
        Rectificativa => "rectificativa",
        Presupuesto => "presupuesto",
        Albaran => "albaran",
    }
);

impl DocKind {
    /// Invoices and corrective invoices: numbered by the lease holder and
    /// immutable once issued.
    pub fn is_fiscal(self) -> bool {
        matches!(self, DocKind::Factura | DocKind::Rectificativa)
    }
}

text_enum!(
    /// `Emitida` means issued (invoices) or finalised (quotes, delivery notes).
    DocStatus {
        Borrador => "borrador",
        Emitida => "emitida",
    }
);

text_enum!(
    /// VAT treatment of a document.
    IvaMode {
        General => "general",
        Reducido => "reducido",
        Isp => "isp",
    }
);

text_enum!(
    /// Unit of a line: square metre, linear metre, hour, unit.
    Unit {
        M2 => "m2",
        Ml => "ml",
        H => "h",
        Ud => "ud",
    }
);

text_enum!(PaymentStatus {
    Pendiente => "pendiente",
    Pagada => "pagada",
});

/// The contractor's own details (first-run wizard, editable in Ajustes).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Issuer {
    pub legal_name: String,
    pub nif: String,
    pub address: String,
    pub postal_code: String,
    pub city: String,
    pub province: String,
    pub phone: String,
    pub email: String,
    pub iban: String,
    /// Hash of the logo in the blob store, if any.
    pub logo_blob: Option<String>,
}

/// Tax options. They are settings, not constants, because they depend on the
/// contractor's tax situation (docs/COMPLIANCE.md §1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TaxSettings {
    pub iva_general_bp: u32,
    pub iva_reducido_bp: u32,
    pub irpf_options_bp: Vec<u32>,
    pub irpf_default_bp: u32,
    /// Wording printed on reverse-charge invoices.
    pub isp_legend: String,
    /// Optional note printed on reduced-VAT invoices.
    pub reducido_note: String,
}

impl Default for TaxSettings {
    fn default() -> Self {
        TaxSettings {
            iva_general_bp: 2100,
            iva_reducido_bp: 1000,
            irpf_options_bp: vec![0, 100, 700, 1500],
            irpf_default_bp: 0,
            isp_legend: "Inversión del sujeto pasivo (art. 84.Uno.2.º f) Ley 37/1992)".to_owned(),
            reducido_note: String::new(),
        }
    }
}

impl TaxSettings {
    /// VAT rate applied for a mode (reverse charge is always 0 %).
    pub fn iva_bp(&self, mode: IvaMode) -> u32 {
        match mode {
            IvaMode::General => self.iva_general_bp,
            IvaMode::Reducido => self.iva_reducido_bp,
            IvaMode::Isp => 0,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InvoiceSettings {
    /// Days added to the issue date to propose a due date.
    pub payment_terms_days: Option<u32>,
    pub footer_note: String,
}

/// Font family of printed documents (only the bundled Liberation families).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocFont {
    #[default]
    Sans,
    Serif,
}

/// Where the logo sits in the document header.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogoPosition {
    #[default]
    Left,
    Right,
    Center,
}

/// Look of the PDF and .docx documents (synced setting).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocumentStyle {
    /// Colour of headings and rules, `#RRGGBB`.
    pub accent: String,
    pub font: DocFont,
    pub logo_position: LogoPosition,
}

/// Default accent: the purple of the app (`--primary` in theme.css).
pub const DEFAULT_ACCENT: &str = "#6d28d9";

impl Default for DocumentStyle {
    fn default() -> Self {
        DocumentStyle {
            accent: DEFAULT_ACCENT.to_owned(),
            font: DocFont::Sans,
            logo_position: LogoPosition::Left,
        }
    }
}

/// Name and series tag of each device of the installation (synced).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceEntry {
    pub name: String,
    /// Letter(s) added to quote and delivery-note series of that device; empty for the first device.
    pub tag: String,
    /// Device ids this device took over by restoring a backup copy: peers mark
    /// them «Sustituido» and stop syncing with them on their own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaces: Vec<String>,
}

pub type DeviceRegistry = BTreeMap<String, DeviceEntry>;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientInput {
    pub name: String,
    pub nif: String,
    pub address: String,
    pub postal_code: String,
    pub city: String,
    pub province: String,
    pub country: String,
    pub email: String,
    pub phone: String,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Client {
    pub id: String,
    #[serde(flatten)]
    pub data: ClientInput,
    /// Set when the personal data was erased (GDPR).
    pub erased_at: Option<i64>,
}

/// Recipient data frozen into a document.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientSnapshot {
    pub name: String,
    pub nif: String,
    pub address: String,
    pub postal_code: String,
    pub city: String,
    pub province: String,
    pub country: String,
}

impl From<&ClientInput> for ClientSnapshot {
    fn from(client: &ClientInput) -> Self {
        ClientSnapshot {
            name: client.name.clone(),
            nif: client.nif.clone(),
            address: client.address.clone(),
            postal_code: client.postal_code.clone(),
            city: client.city.clone(),
            province: client.province.clone(),
            country: client.country.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogueInput {
    pub description: String,
    pub unit: Unit,
    pub unit_price_cents: i64,
    #[serde(default = "yes")]
    pub active: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogueItem {
    pub id: String,
    #[serde(flatten)]
    pub data: CatalogueInput,
}

/// A line as typed by the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineInput {
    #[serde(default)]
    pub catalogue_item_id: Option<String>,
    pub description: String,
    pub quantity_milli: i64,
    pub unit: Unit,
    pub unit_price_cents: i64,
}

/// A stored line, with its computed amount.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub position: u32,
    #[serde(default)]
    pub catalogue_item_id: Option<String>,
    pub description: String,
    pub quantity_milli: i64,
    pub unit: Unit,
    pub unit_price_cents: i64,
    pub amount_cents: i64,
}

/// Editable fields of a draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentInput {
    #[serde(default)]
    pub client_id: Option<String>,
    /// `YYYY-MM-DD`; empty means "today, when it is issued".
    #[serde(default)]
    pub issue_date: Option<String>,
    #[serde(default)]
    pub operation_date: Option<String>,
    #[serde(default)]
    pub due_date: Option<String>,
    pub iva_mode: IvaMode,
    pub irpf_bp: u32,
    pub lines: Vec<LineInput>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub rectification_reason: Option<String>,
    #[serde(default)]
    pub ready_to_issue: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    pub id: String,
    pub kind: DocKind,
    pub status: DocStatus,
    pub series_code: Option<String>,
    pub year: Option<i32>,
    pub number: Option<i64>,
    pub display_number: Option<String>,
    pub issue_date: Option<String>,
    pub operation_date: Option<String>,
    pub due_date: Option<String>,
    pub client_id: Option<String>,
    pub client: Option<ClientSnapshot>,
    pub issuer: Option<Issuer>,
    pub iva_mode: IvaMode,
    pub iva_bp: u32,
    pub irpf_bp: u32,
    pub lines: Vec<Line>,
    pub base_cents: i64,
    pub iva_cents: i64,
    pub irpf_cents: i64,
    pub total_cents: i64,
    pub legal_text: String,
    pub notes: String,
    pub payment_status: PaymentStatus,
    pub paid_at: Option<String>,
    pub rectifies_id: Option<String>,
    pub rectification_reason: Option<String>,
    /// Document it was copied from or made from (several ids separated by a
    /// space: an invoice of several delivery notes).
    pub source_id: Option<String>,
    pub template_id: Option<String>,
    pub ready_to_issue: bool,
    pub archived: bool,
    pub issued_at: Option<i64>,
    pub issued_by_device: Option<String>,
    pub content_hash: Option<String>,
    /// Footer frozen when the document was issued; None before.
    #[serde(default)]
    pub footer_text: Option<String>,
    /// Number of the issued rectificativa of this document. Read-only: it is
    /// looked up when the document is read, never stored.
    #[serde(default)]
    pub rectified_by: Option<String>,
    /// Invoice made from this quote or delivery note. Read-only, like
    /// `rectified_by`.
    #[serde(default)]
    pub invoiced_in: Option<InvoicedIn>,
}

/// The invoice made from a quote or delivery note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvoicedIn {
    pub id: String,
    /// `None` while that invoice is a draft.
    pub display_number: Option<String>,
}

/// One row of the documents list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentSummary {
    pub id: String,
    pub kind: DocKind,
    pub status: DocStatus,
    pub display_number: Option<String>,
    pub issue_date: Option<String>,
    pub due_date: Option<String>,
    pub client_name: String,
    pub total_cents: i64,
    pub payment_status: PaymentStatus,
    pub archived: bool,
    pub ready_to_issue: bool,
    /// Number of the corrective invoice that rectifies this one, if any.
    pub rectified_by: Option<String>,
    /// An invoice (even a draft) was already made from this quote or delivery note.
    pub invoiced: bool,
}

/// Filters of the documents list. `None` means "any".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DocumentFilter {
    pub kind: Option<DocKind>,
    pub status: Option<DocStatus>,
    pub payment: Option<PaymentStatus>,
    pub include_archived: bool,
}

/// Who holds the invoice numbering (the "talonario"). See docs/PLAN.md §5.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lease {
    pub holder_device: String,
    pub epoch: i64,
    /// Empty, or the recovery code that opens a new series.
    pub series_suffix: String,
}
