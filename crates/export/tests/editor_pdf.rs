//! PDF of an editor document (tests/fixtures/editor-sample.json, invented
//! text). Set OPENDOCX_PDF_OUT to a folder to keep the files and look at them.

use opendocx_export::editor::{editor_page_texts, editor_pdf};
use serde_json::{json, Value};

const SAMPLE: &str = include_str!("../../../tests/fixtures/editor-sample.json");

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

fn keep(name: &str, bytes: &[u8]) {
    if let Ok(dir) = std::env::var("OPENDOCX_PDF_OUT") {
        std::fs::write(std::path::Path::new(&dir).join(name), bytes).unwrap();
    }
}

/// The sample with enough paragraphs to fill three pages or more.
fn long_sample() -> String {
    let mut doc: Value = serde_json::from_str(SAMPLE).unwrap();
    let blocks = doc["content"]["content"].as_array_mut().unwrap();
    for n in 1..=90 {
        blocks.push(json!({
            "type": "paragraph",
            "attrs": { "textAlign": "justify", "lineHeight": "1.5" },
            "content": [{ "type": "text", "text": format!("Párrafo {n} de relleno para que el trabajo ocupe varias páginas y se vea la numeración.") }]
        }));
    }
    doc.to_string()
}

#[test]
fn editor_pdf_is_tagged_spanish_titled_with_image_alt() {
    let pdf = editor_pdf(SAMPLE).unwrap();
    keep("documento-muestra.pdf", &pdf);
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(contains(&pdf, "/StructTreeRoot"), "tagged PDF");
    assert!(contains(&pdf, "/Lang(es-ES)"), "document language");
    assert!(contains(&pdf, "/Title"), "document title");
    assert!(contains(&pdf, "Subtype/Image"), "embedded image");
    assert!(contains(&pdf, "/Alt"), "alternative text");
    assert!(contains(&pdf, "LiberationSans"), "Liberation Sans embedded");
    assert!(!contains(&pdf, "Arial"), "Arial is never embedded");
}

#[test]
fn class_style_in_serif_embeds_liberation_serif_only() {
    let mut doc: Value = serde_json::from_str(SAMPLE).unwrap();
    doc["style"] =
        json!({ "font": "serif", "size_pt": 12, "line_height": "1.5", "align": "justify" });
    let pdf = editor_pdf(&doc.to_string()).unwrap();
    keep("documento-serif.pdf", &pdf);
    assert!(
        contains(&pdf, "LiberationSerif"),
        "body text in Liberation Serif"
    );
    assert!(!contains(&pdf, "Arial"), "Arial is never embedded");
    assert!(contains(&pdf, "/StructTreeRoot"), "still tagged");
}

#[test]
fn footer_numbers_every_page_as_x_of_y() {
    let texts = editor_page_texts(&long_sample()).unwrap();
    let pages = texts.len();
    assert!(pages >= 3, "expected several pages, got {pages}");
    for (n, text) in texts.iter().enumerate() {
        let joined: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let footer = format!("Página {} de {pages}", n + 1);
        assert!(joined.contains(&footer), "page {}: {joined}", n + 1);
        assert!(
            joined.contains("Alumna Inventada"),
            "header on page {}",
            n + 1
        );
    }
    // User text that looks like Typst markup is printed as it is.
    let first: String = texts[0].split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(first.contains("#let x = 1 *no* $a$"), "{first}");
    keep("documento-largo.pdf", &editor_pdf(&long_sample()).unwrap());
}

#[test]
fn landscape_deep_nesting_bad_images_and_spans_still_compile() {
    let mut deep = json!({ "type": "paragraph", "content": [{ "type": "text", "text": "hondo" }] });
    for _ in 0..30 {
        deep =
            json!({ "type": "bulletList", "content": [{ "type": "listItem", "content": [deep] }] });
    }
    let doc = json!({
        "title": "",
        "page": { "orientation": "landscape", "margins": { "top": 0, "right": 500, "bottom": -3, "left": 2000.5 } },
        "header": "{página}",
        "footer": "",
        "content": { "type": "doc", "content": [
            deep,
            { "type": "image", "attrs": { "src": "https://example.org/a.png", "alt": "remota" } },
            { "type": "image", "attrs": { "src": "data:image/png;base64,bm9wZQ==", "alt": "rota" } },
            { "type": "table", "content": [
                { "type": "tableRow", "content": [
                    { "type": "tableHeader", "attrs": { "colspan": 9, "rowspan": 5 }, "content": [] }
                ]},
                { "type": "tableRow", "content": [
                    { "type": "tableCell", "attrs": { "rowspan": 40 }, "content": [{ "type": "paragraph" }] },
                    { "type": "tableCell", "content": [{ "type": "paragraph" }] }
                ]}
            ]},
            { "type": "desconocido", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "dentro" }] }] }
        ]}
    });
    let text = editor_page_texts(&doc.to_string()).unwrap().join(" ");
    assert!(text.contains("hondo") && text.contains("dentro") && text.contains("[rota]"));
    assert!(editor_pdf(&doc.to_string()).unwrap().starts_with(b"%PDF-"));
    assert!(editor_pdf("{\"content\":{\"type\":\"paragraph\"}}").is_err());
    assert!(editor_pdf("no es json").is_err());
}

#[test]
fn an_image_without_alt_text_is_a_decorative_artifact() {
    const PIXEL: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let with_alt = |alt: &str| {
        json!({
            "title": "Imagen",
            "content": { "type": "doc", "content": [
                { "type": "paragraph", "content": [{ "type": "text", "text": "Antes" }] },
                { "type": "image", "attrs": { "src": PIXEL, "alt": alt, "width": 40 } },
            ]}
        })
        .to_string()
    };
    let described = editor_pdf(&with_alt("Logotipo del instituto")).unwrap();
    assert!(contains(&described, "/Figure") && contains(&described, "/Alt"));
    let decorative = editor_pdf(&with_alt("")).unwrap();
    keep("imagen-decorativa.pdf", &decorative);
    assert!(contains(&decorative, "Subtype/Image"), "the image is drawn");
    assert!(
        !contains(&decorative, "/Figure"),
        "but it is no figure for screen readers"
    );
}
