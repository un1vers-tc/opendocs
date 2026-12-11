//! Renders invented invoices to PDF and checks the parts that matter for
//! accessibility (language, title, tags). Set OPENDOCX_PDF_OUT to a folder
//! to keep the files and look at them.

use opendocx_core::db::Db;
use opendocx_core::model::{
    ClientInput, DocFont, DocKind, DocumentInput, DocumentStyle, Issuer, IvaMode, LineInput,
    LogoPosition, Unit,
};
use opendocx_core::{clients, documents, settings};
use opendocx_export::pdf::{document_pdf, view_json, PdfExtras};

fn issued(kind: DocKind, iva_mode: IvaMode) -> (Db, opendocx_core::model::Document) {
    let mut db = Db::open_in_memory().unwrap();
    let doc = db
        .write(|tx| {
            settings::initialize_installation(tx, "PC")?;
            settings::set_issuer(
                tx,
                &Issuer {
                    legal_name: "Pladur Inventado".into(),
                    nif: "12345678Z".into(),
                    address: "Calle Falsa 1".into(),
                    postal_code: "28001".into(),
                    city: "Madrid".into(),
                    iban: "ES9121000418450200051332".into(),
                    ..Issuer::default()
                },
            )?;
            let client = clients::save_client(
                tx,
                None,
                &ClientInput {
                    name: "Reformas Ejemplo SL".into(),
                    nif: "B12345674".into(),
                    address: "Avenida Imaginaria 2".into(),
                    postal_code: "28002".into(),
                    city: "Madrid".into(),
                    ..ClientInput::default()
                },
            )?;
            let doc = documents::create(tx, kind)?;
            documents::save(
                tx,
                &doc.id,
                &DocumentInput {
                    client_id: Some(client.id),
                    issue_date: None,
                    operation_date: None,
                    due_date: Some("2026-04-10".into()),
                    iva_mode,
                    irpf_bp: 1500,
                    lines: vec![
                        LineInput {
                            catalogue_item_id: None,
                            description: "Tabique de pladur 15 mm con aislamiento (texto largo para comprobar que la línea se parte bien)".into(),
                            quantity_milli: 12_500,
                            unit: Unit::M2,
                            unit_price_cents: 1550,
                        },
                        LineInput {
                            catalogue_item_id: None,
                            description: "Remates #[sin código] $x$ <script>".into(),
                            quantity_milli: 1_000,
                            unit: Unit::Ud,
                            unit_price_cents: 4750,
                        },
                    ],
                    notes: "Gracias por su confianza.".into(),
                    rectification_reason: None,
                    ready_to_issue: false,
                },
            )?;
            documents::issue(tx, &doc.id, "2026-03-10")
        })
        .unwrap();
    (db, doc)
}

fn keep(name: &str, bytes: &[u8]) {
    if let Ok(dir) = std::env::var("OPENDOCX_PDF_OUT") {
        std::fs::write(std::path::Path::new(&dir).join(name), bytes).unwrap();
    }
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

#[test]
fn invoice_pdf_is_tagged_spanish_and_titled() {
    let (_db, doc) = issued(DocKind::Factura, IvaMode::General);
    let pdf = document_pdf(
        &doc,
        &PdfExtras {
            footer: "Inscrita en un registro inventado".into(),
            logo: None,
            ..PdfExtras::default()
        },
    )
    .unwrap();
    keep("factura.pdf", &pdf);
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(contains(&pdf, "/StructTreeRoot"), "tagged PDF");
    assert!(contains(&pdf, "/Lang"), "document language");
    assert!(
        contains(&pdf, "Factura 2026-001") || contains(&pdf, "/Title"),
        "title"
    );
    assert_eq!(
        opendocx_export::file_name(&doc, "pdf"),
        "Factura 2026-001 - Reformas Ejemplo SL.pdf"
    );
    let mut odd = doc.clone();
    odd.client.as_mut().unwrap().name = "A/B: \"Obras\" <Sur>?.".into();
    odd.display_number = None;
    assert_eq!(
        opendocx_export::file_name(&odd, "pdf"),
        "Factura borrador - AB Obras Sur.pdf"
    );
}

#[test]
fn every_kind_renders_including_user_text_that_looks_like_markup() {
    for (kind, mode) in [
        (DocKind::Factura, IvaMode::Isp),
        (DocKind::Factura, IvaMode::Reducido),
        (DocKind::Presupuesto, IvaMode::General),
        (DocKind::Albaran, IvaMode::General),
    ] {
        let (_db, doc) = issued(kind, mode);
        let pdf = document_pdf(&doc, &PdfExtras::default()).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        keep(&format!("{}-{}.pdf", kind.as_str(), mode.as_str()), &pdf);
    }
}

#[test]
fn corrective_invoice_and_draft_render() {
    let (mut db, original) = issued(DocKind::Factura, IvaMode::General);
    let corrective = db
        .write(|tx| {
            let draft = documents::rectify(tx, &original.id, "Precio mal puesto")?;
            documents::issue(tx, &draft.id, "2026-03-15")
        })
        .unwrap();
    let pdf = document_pdf(&corrective, &PdfExtras::default()).unwrap();
    keep("rectificativa.pdf", &pdf);
    let draft = db
        .write(|tx| documents::create(tx, DocKind::Factura))
        .unwrap();
    let pdf = document_pdf(&draft, &PdfExtras::default()).unwrap();
    keep("borrador.pdf", &pdf);
    assert!(pdf.starts_with(b"%PDF-"));
}

/// A 4×2 purple PNG, invented for the test.
const TINY_PNG: [u8; 73] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x02, 0x08, 0x02, 0x00, 0x00, 0x00, 0xf0, 0xca, 0xea,
    0x34, 0x00, 0x00, 0x00, 0x10, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0xc8, 0xb6, 0x5f, 0x00,
    0x47, 0x0c, 0xc8, 0x1c, 0x00, 0x84, 0x82, 0x0a, 0x51, 0x2e, 0x2a, 0xd7, 0x06, 0x00, 0x00, 0x00,
    0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

#[test]
fn logo_is_drawn_with_alternative_text() {
    let (_db, doc) = issued(DocKind::Factura, IvaMode::General);
    let with_logo = PdfExtras {
        logo: Some(TINY_PNG.to_vec()),
        ..PdfExtras::default()
    };
    let pdf = document_pdf(&doc, &with_logo).unwrap();
    keep("factura-logo.pdf", &pdf);
    assert!(contains(&pdf, "Subtype/Image"), "logo image");
    assert!(contains(&pdf, "/Alt"), "alternative text");
    let without = document_pdf(&doc, &PdfExtras::default()).unwrap();
    assert!(!contains(&without, "Subtype/Image"));
}

#[test]
fn serif_style_with_right_logo_stays_tagged() {
    let (_db, doc) = issued(DocKind::Factura, IvaMode::General);
    let mut pdfs = Vec::new();
    for (font, position, name) in [
        (DocFont::Serif, LogoPosition::Right, "LiberationSerif"),
        (DocFont::Sans, LogoPosition::Center, "LiberationSans"),
    ] {
        let extras = PdfExtras {
            logo: Some(TINY_PNG.to_vec()),
            style: DocumentStyle {
                accent: "#1d4ed8".into(),
                font,
                logo_position: position,
            },
            ..PdfExtras::default()
        };
        let pdf = document_pdf(&doc, &extras).unwrap();
        keep(&format!("factura-{name}.pdf"), &pdf);
        assert!(contains(&pdf, "/StructTreeRoot"), "tagged PDF");
        assert!(contains(&pdf, "/Lang"), "document language");
        assert!(contains(&pdf, "Subtype/Image"), "logo image");
        assert!(contains(&pdf, "/Alt"), "alternative text");
        assert!(contains(&pdf, name), "font {name} embedded");
        pdfs.push(pdf);
    }
    assert!(!contains(&pdfs[0], "LiberationSans"));
}

/// Every field RD 1619/2012 art. 6 asks for is in the data the template prints.
#[test]
fn the_pdf_carries_every_mandatory_field() {
    let has = |json: &str, parts: &[&str]| {
        for part in parts {
            assert!(json.contains(part), "missing {part} in {json}");
        }
    };
    let common = [
        "\"number\":\"2026-001\"",
        "\"issue_date\":\"10/03/2026\"",
        "Pladur Inventado",
        "NIF: 12345678Z",
        "Calle Falsa 1",
        "28001 Madrid",
        "Reformas Ejemplo SL",
        "NIF: B12345674",
        "Avenida Imaginaria 2",
        "28002 Madrid",
        "Tabique de pladur 15 mm",
        "\"quantity\":\"12,5 m²\"",
        "\"price\":\"15,50 €\"",
        "\"amount\":\"193,75 €\"",
        "{\"label\":\"Base imponible\",\"value\":\"241,25 €\"",
        "{\"label\":\"Retención IRPF (15 %)\",\"value\":\"-36,19 €\"",
    ];

    let (mut db, mut invoice) = issued(DocKind::Factura, IvaMode::General);
    let json = view_json(&invoice, &PdfExtras::default());
    has(&json, &common);
    has(
        &json,
        &[
            "{\"label\":\"IVA (21 %)\",\"value\":\"50,66 €\"",
            "{\"label\":\"Total\",\"value\":\"255,72 €\"",
        ],
    );
    assert!(
        json.contains("\"operation_date\":\"\""),
        "same date: not repeated"
    );

    let (_isp_db, isp) = issued(DocKind::Factura, IvaMode::Isp);
    let json = view_json(&isp, &PdfExtras::default());
    has(&json, &common);
    has(
        &json,
        &[
            "IVA (inversión del sujeto pasivo)",
            "Inversión del sujeto pasivo (art. 84.Uno.2.º f) Ley 37/1992)",
            "{\"label\":\"Total\",\"value\":\"205,06 €\"",
        ],
    );

    let corrective = db
        .write(|tx| {
            let draft = documents::rectify(tx, &invoice.id, "Precio equivocado")?;
            documents::issue(tx, &draft.id, "2026-03-15")
        })
        .unwrap();
    let json = view_json(&corrective, &PdfExtras::default());
    has(
        &json,
        &[
            "\"number\":\"R-2026-001\"",
            "Rectifica la factura 2026-001 de fecha 10/03/2026. Motivo: Precio equivocado",
            "\"amount\":\"-193,75 €\"",
        ],
    );

    // A different date of the operation is printed.
    invoice.operation_date = Some("2026-03-01".into());
    let json = view_json(&invoice, &PdfExtras::default());
    has(&json, &["\"operation_date\":\"01/03/2026\""]);

    let pdf = document_pdf(&invoice, &PdfExtras::default()).unwrap();
    assert!(
        contains(&pdf, "/Lang(es-ES)"),
        "document language is Spanish"
    );
}
