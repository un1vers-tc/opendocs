//! Tagged PDF of an editor document (`.odoc`, src/features/editor/odoc.ts).
//!
//! The TipTap JSON is checked and reduced here to a small "view" (paragraphs,
//! headings, lists, tables, images, text runs) that `typst/documento.typ`
//! reads from `sys.inputs.data`; embedded images are decoded and passed as
//! bytes in `sys.inputs.images`. User text never becomes Typst markup, and the
//! template can read no file. Fonts: the bundled Liberation ones only (never
//! Arial). The PDF is tagged, in Spanish (Spain) and carries the title.
//!
//! In the header and footer, `{página}` is the page number and `{páginas}` the
//! number of pages (also without accent, any case), as in the .docx export.

use crate::pdf::{PdfError, FONTS};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use typst::diag::{FileError, FileResult};
use typst::foundations::{Array, Bytes, Datetime, Dict, IntoValue, Str, Value as TypstValue};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;

const TEMPLATE: &str = include_str!("../typst/documento.typ");
/// Lists, quotes and tables nested deeper than this are flattened (the
/// template renders them recursively and Typst limits the call depth).
const MAX_DEPTH: usize = 8;
/// Largest `.odoc` accepted (same limit as src-tauri/src/odoc.rs).
pub const MAX_DOCUMENT_BYTES: usize = 50 * 1024 * 1024;
/// Header and footer are short texts (the editor limits them to 300).
const MAX_BAND_CHARS: usize = 300;
const MM_TO_PT: f64 = 72.0 / 25.4;
const A4_MM: (f64, f64) = (210.0, 297.0);

// ---------------------------------------------------------------- input

#[derive(Deserialize, Default)]
#[serde(default)]
struct Odoc {
    title: String,
    page: PageIn,
    style: StyleIn,
    header: String,
    footer: String,
    content: Node,
}

/// The document style (`DocStyle` in src/features/editor/odoc.ts).
#[derive(Deserialize)]
#[serde(default)]
struct StyleIn {
    font: String,
    size_pt: f64,
    line_height: String,
    align: String,
}

impl Default for StyleIn {
    fn default() -> Self {
        Self {
            font: "sans".into(),
            size_pt: 12.0,
            line_height: "1.15".into(),
            align: "left".into(),
        }
    }
}

/// The style as the template uses it: a bundled font (never Arial), the
/// size in points, the line spacing multiple and the paragraph alignment.
#[derive(Serialize, Clone, Copy)]
struct Style {
    font: &'static str,
    size: f64,
    #[serde(skip)]
    spacing: f64,
    #[serde(skip)]
    align: &'static str,
}

impl Style {
    fn from_input(input: &StyleIn) -> Self {
        Self {
            font: match input.font.as_str() {
                "serif" => "Liberation Serif",
                "mono" => "Liberation Mono",
                _ => "Liberation Sans",
            },
            size: if input.size_pt.is_finite() {
                input.size_pt.clamp(6.0, 96.0)
            } else {
                12.0
            },
            spacing: input
                .line_height
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .map_or(1.15, |n| n.clamp(0.8, 3.0)),
            align: if input.align == "justify" {
                "justify"
            } else {
                "left"
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(default)]
struct PageIn {
    orientation: String,
    margins: MarginsIn,
}

impl Default for PageIn {
    fn default() -> Self {
        Self {
            orientation: "portrait".into(),
            margins: MarginsIn::default(),
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(default)]
struct MarginsIn {
    top: f64,
    right: f64,
    bottom: f64,
    left: f64,
}

impl Default for MarginsIn {
    fn default() -> Self {
        Self {
            top: 25.0,
            right: 25.0,
            bottom: 25.0,
            left: 25.0,
        }
    }
}

/// A TipTap (ProseMirror) JSON node.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Node {
    #[serde(rename = "type")]
    kind: String,
    attrs: Map<String, Value>,
    content: Vec<Node>,
    text: Option<String>,
    marks: Vec<Mark>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Mark {
    #[serde(rename = "type")]
    kind: String,
    attrs: Map<String, Value>,
}

// ---------------------------------------------------------------- view

#[derive(Serialize)]
struct View {
    title: String,
    width: f64,
    height: f64,
    margins: [f64; 4],
    style: Style,
    header: Vec<Vec<Segment>>,
    footer: Vec<Vec<Segment>>,
    blocks: Vec<Block>,
}

/// A piece of the header or footer.
#[derive(Serialize, Debug, PartialEq)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Segment {
    Text { s: String },
    Page,
    Pages,
}

#[derive(Serialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Block {
    P {
        align: &'static str,
        spacing: f64,
        indent: u8,
        inlines: Vec<Inline>,
    },
    H {
        level: u8,
        align: &'static str,
        spacing: f64,
        indent: u8,
        inlines: Vec<Inline>,
    },
    Ul {
        items: Vec<Vec<Block>>,
    },
    Ol {
        start: u32,
        items: Vec<Vec<Block>>,
    },
    Quote {
        blocks: Vec<Block>,
    },
    Code {
        text: String,
    },
    Hr,
    Img {
        index: usize,
        alt: String,
        width: Option<f64>,
    },
    /// An image that could not be read: its alternative text is printed.
    Missing {
        alt: String,
    },
    Table {
        columns: usize,
        header_rows: usize,
        rows: Vec<Vec<Cell>>,
    },
}

#[derive(Serialize)]
struct Cell {
    colspan: usize,
    rowspan: usize,
    header: bool,
    blocks: Vec<Block>,
}

#[derive(Serialize)]
#[serde(tag = "t", rename_all = "lowercase")]
enum Inline {
    Text {
        s: String,
        b: bool,
        i: bool,
        u: bool,
        st: bool,
        code: bool,
        link: Option<String>,
        font: Option<&'static str>,
        size: Option<f64>,
    },
    Br,
}

struct Builder {
    images: Vec<Bytes>,
    content_width_pt: f64,
    style: Style,
}

fn attr_str<'a>(attrs: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    attrs.get(key).and_then(Value::as_str)
}

fn attr_num(attrs: &Map<String, Value>, key: &str) -> Option<f64> {
    match attrs.get(key)? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().trim_end_matches("px").parse().ok(),
        _ => None,
    }
    .filter(|n: &f64| n.is_finite())
}

/// The block's own alignment, or `default` (the document style for
/// paragraphs, left for headings) when it has none.
fn align(attrs: &Map<String, Value>, default: &'static str) -> &'static str {
    match attr_str(attrs, "textAlign") {
        Some("left") => "left",
        Some("center") => "center",
        Some("right") => "right",
        Some("justify") => "justify",
        _ => default,
    }
}

/// Line spacing as a multiple of single spacing (the editor's 1, 1.15, 1.5,
/// 2); `default` is the document style's.
fn spacing(attrs: &Map<String, Value>, default: f64) -> f64 {
    attr_num(attrs, "lineHeight").map_or(default, |n| n.clamp(0.8, 3.0))
}

fn indent(attrs: &Map<String, Value>) -> u8 {
    attr_num(attrs, "indent").map_or(0, |n| n.clamp(0.0, 8.0) as u8)
}

/// The bundled font for a CSS `font-family` value (its first family decides).
fn font_of(stack: &str) -> Option<&'static str> {
    let first = stack
        .split(',')
        .next()
        .unwrap_or_default()
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .to_ascii_lowercase();
    match first.as_str() {
        "liberation sans" | "arial" | "helvetica" | "sans-serif" => Some("Liberation Sans"),
        "liberation serif" | "times new roman" | "times" | "serif" => Some("Liberation Serif"),
        "liberation mono" | "courier new" | "courier" | "monospace" => Some("Liberation Mono"),
        _ => None,
    }
}

/// Font size in points from "12pt" or "16px".
fn size_pt(value: &str) -> Option<f64> {
    let value = value.trim();
    let (number, factor) = if let Some(n) = value.strip_suffix("pt") {
        (n, 1.0)
    } else if let Some(n) = value.strip_suffix("px") {
        (n, 0.75)
    } else {
        (value, 1.0)
    };
    let n: f64 = number.trim().parse().ok()?;
    n.is_finite().then(|| (n * factor).clamp(4.0, 200.0))
}

/// Only web and mail links: anything else (javascript:, file:…) is dropped.
fn safe_link(href: &str) -> Option<String> {
    let lower = href.trim().to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:"))
        .then(|| href.trim().to_owned())
}

/// Bytes of an embedded `data:image/…;base64,` image whose content really is
/// PNG, JPEG, GIF or WebP; `None` for anything else.
fn decode_image(src: &str) -> Option<Vec<u8>> {
    let rest = src.strip_prefix("data:image/")?;
    let (_, data) = rest.split_once(";base64,")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .ok()?;
    let known = bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
        || (bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP");
    known.then_some(bytes)
}

/// Splits a header/footer line into text and page-number fields.
fn segments(line: &str) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('{') {
        text.push_str(&rest[..open]);
        let after = &rest[open..];
        let close = after.find('}');
        let token = close.map(|c| after[1..c].to_lowercase());
        let field = match token.as_deref() {
            Some("página" | "pagina") => Some(Segment::Page),
            Some("páginas" | "paginas") => Some(Segment::Pages),
            _ => None,
        };
        match (field, close) {
            (Some(field), Some(close)) => {
                if !text.is_empty() {
                    out.push(Segment::Text {
                        s: std::mem::take(&mut text),
                    });
                }
                out.push(field);
                rest = &after[close + 1..];
            }
            _ => {
                text.push('{');
                rest = &after[1..];
            }
        }
    }
    text.push_str(rest);
    if !text.is_empty() {
        out.push(Segment::Text { s: text });
    }
    out
}

fn band(text: &str) -> Vec<Vec<Segment>> {
    let text: String = text.chars().take(MAX_BAND_CHARS).collect();
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(segments)
        .collect()
}

/// Characters Typst would not draw anyway (controls other than tab/newline).
fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .map(|c| if c == '\t' { ' ' } else { c })
        .collect()
}

impl Builder {
    fn inlines(&self, nodes: &[Node]) -> Vec<Inline> {
        let mut out = Vec::new();
        for node in nodes {
            match node.kind.as_str() {
                "text" => {
                    let Some(text) = node.text.as_deref() else {
                        continue;
                    };
                    let mut run = (false, false, false, false, false, None, None, None);
                    for mark in &node.marks {
                        match mark.kind.as_str() {
                            "bold" => run.0 = true,
                            "italic" => run.1 = true,
                            "underline" => run.2 = true,
                            "strike" => run.3 = true,
                            "code" => run.4 = true,
                            "link" => run.5 = attr_str(&mark.attrs, "href").and_then(safe_link),
                            "textStyle" => {
                                run.6 = attr_str(&mark.attrs, "fontFamily").and_then(font_of);
                                run.7 = attr_str(&mark.attrs, "fontSize").and_then(size_pt);
                            }
                            _ => {}
                        }
                    }
                    let (b, i, u, st, code, link, font, size) = run;
                    out.push(Inline::Text {
                        s: clean(text),
                        b,
                        i,
                        u,
                        st,
                        code,
                        link,
                        font,
                        size,
                    });
                }
                "hardBreak" => out.push(Inline::Br),
                // Unknown inline content keeps its text.
                _ if !node.content.is_empty() => out.extend(self.inlines(&node.content)),
                _ => {}
            }
        }
        out
    }

    fn blocks(&mut self, nodes: &[Node], depth: usize) -> Vec<Block> {
        nodes
            .iter()
            .flat_map(|node| self.block(node, depth))
            .collect()
    }

    fn items(&mut self, node: &Node, depth: usize) -> Vec<Vec<Block>> {
        node.content
            .iter()
            .map(|item| self.blocks(&item.content, depth + 1))
            .collect()
    }

    fn block(&mut self, node: &Node, depth: usize) -> Vec<Block> {
        let a = &node.attrs;
        let nested = matches!(
            node.kind.as_str(),
            "bulletList" | "orderedList" | "blockquote" | "table"
        );
        if nested && depth >= MAX_DEPTH {
            // Too deep: keep the text as plain paragraphs.
            return self.flatten(node);
        }
        match node.kind.as_str() {
            "paragraph" => vec![Block::P {
                align: align(a, self.style.align),
                spacing: spacing(a, self.style.spacing),
                indent: indent(a),
                inlines: self.inlines(&node.content),
            }],
            "heading" => vec![Block::H {
                level: attr_num(a, "level").map_or(1, |n| n.clamp(1.0, 6.0) as u8),
                align: align(a, "left"),
                spacing: spacing(a, self.style.spacing),
                indent: indent(a),
                inlines: self.inlines(&node.content),
            }],
            "bulletList" => vec![Block::Ul {
                items: self.items(node, depth),
            }],
            "orderedList" => vec![Block::Ol {
                start: attr_num(a, "start").map_or(1, |n| n.clamp(0.0, 1e6) as u32),
                items: self.items(node, depth),
            }],
            "blockquote" => vec![Block::Quote {
                blocks: self.blocks(&node.content, depth + 1),
            }],
            "codeBlock" => vec![Block::Code {
                text: clean(&text_of(node)),
            }],
            "horizontalRule" => vec![Block::Hr],
            "image" => {
                let alt = clean(attr_str(a, "alt").unwrap_or_default());
                match attr_str(a, "src").and_then(decode_image) {
                    Some(bytes) => {
                        self.images.push(Bytes::new(bytes));
                        let width = attr_num(a, "width")
                            .map(|px| (px * 0.75).clamp(8.0, self.content_width_pt));
                        vec![Block::Img {
                            index: self.images.len() - 1,
                            alt,
                            width,
                        }]
                    }
                    None => vec![Block::Missing { alt }],
                }
            }
            "table" => self.table(node, depth),
            _ if !node.content.is_empty() => self.blocks(&node.content, depth),
            _ => Vec::new(),
        }
    }

    fn table(&mut self, node: &Node, depth: usize) -> Vec<Block> {
        let mut rows: Vec<Vec<Cell>> = Vec::new();
        for row in node.content.iter().filter(|r| r.kind == "tableRow") {
            let cells = row
                .content
                .iter()
                .filter(|c| c.kind == "tableCell" || c.kind == "tableHeader")
                .map(|c| Cell {
                    colspan: attr_num(&c.attrs, "colspan")
                        .map_or(1, |n| n.clamp(1.0, 63.0) as usize),
                    rowspan: attr_num(&c.attrs, "rowspan")
                        .map_or(1, |n| n.clamp(1.0, 1000.0) as usize),
                    header: c.kind == "tableHeader",
                    blocks: self.blocks(&c.content, depth + 1),
                })
                .collect::<Vec<_>>();
            if !cells.is_empty() {
                rows.push(cells);
            }
        }
        if rows.is_empty() {
            return Vec::new();
        }
        let columns = rows
            .iter()
            .map(|r| r.iter().map(|c| c.colspan).sum::<usize>())
            .max()
            .unwrap_or(1)
            .max(1);
        // Leading rows made only of header cells repeat on every page.
        let header_rows = rows
            .iter()
            .take_while(|r| r.iter().all(|c| c.header))
            .count()
            .min(rows.len().saturating_sub(1).max(1));
        let total = rows.len();
        for (y, row) in rows.iter_mut().enumerate() {
            // A cell may not span out of the header nor past the last row.
            let limit = if y < header_rows {
                header_rows - y
            } else {
                total - y
            };
            for cell in row.iter_mut() {
                cell.colspan = cell.colspan.min(columns);
                cell.rowspan = cell.rowspan.min(limit);
            }
        }
        vec![Block::Table {
            columns,
            header_rows,
            rows,
        }]
    }

    /// The text of a too-deep node as plain paragraphs.
    fn flatten(&mut self, node: &Node) -> Vec<Block> {
        let mut out = Vec::new();
        collect_paragraphs(node, &mut out);
        out.into_iter()
            .map(|nodes| Block::P {
                align: self.style.align,
                spacing: self.style.spacing,
                indent: 0,
                inlines: self.inlines(&nodes),
            })
            .collect()
    }
}

fn collect_paragraphs(node: &Node, out: &mut Vec<Vec<Node>>) {
    if matches!(node.kind.as_str(), "paragraph" | "heading" | "codeBlock") {
        out.push(vec![Node {
            kind: "text".into(),
            text: Some(text_of(node)),
            ..Node::default()
        }]);
    } else {
        for child in &node.content {
            collect_paragraphs(child, out);
        }
    }
}

fn text_of(node: &Node) -> String {
    let mut out = node.text.clone().unwrap_or_default();
    for child in &node.content {
        if child.kind == "hardBreak" {
            out.push('\n');
        }
        out.push_str(&text_of(child));
    }
    out
}

fn margin(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 100.0)
    } else {
        25.0
    }
}

/// The view for the template and the decoded images.
fn view(json: &str) -> Result<(View, Vec<Bytes>), PdfError> {
    if json.len() > MAX_DOCUMENT_BYTES {
        return Err(PdfError("document too big".into()));
    }
    let doc: Odoc = serde_json::from_str(json).map_err(|e| PdfError(e.to_string()))?;
    if doc.content.kind != "doc" {
        return Err(PdfError("not a document".into()));
    }
    let (width, height) = if doc.page.orientation == "landscape" {
        (A4_MM.1, A4_MM.0)
    } else {
        A4_MM
    };
    let m = doc.page.margins;
    let margins = [
        margin(m.top),
        margin(m.right),
        margin(m.bottom),
        margin(m.left),
    ];
    let content_width_pt = ((width - margins[1] - margins[3]) * MM_TO_PT).max(20.0);
    let style = Style::from_input(&doc.style);
    let mut builder = Builder {
        images: Vec::new(),
        content_width_pt,
        style,
    };
    let blocks = builder.blocks(&doc.content.content, 0);
    let title = clean(doc.title.trim());
    let view = View {
        title: if title.is_empty() {
            "Documento".into()
        } else {
            title.chars().take(200).collect()
        },
        width,
        height,
        margins,
        style,
        header: band(&doc.header),
        footer: band(&doc.footer),
        blocks,
    };
    Ok((view, builder.images))
}

struct EditorWorld {
    library: LazyHash<Library>,
    main: Source,
}

impl World for EditorWorld {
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

    /// No file can be read: images come as bytes in `sys.inputs`.
    fn file(&self, _id: FileId) -> FileResult<Bytes> {
        Err(FileError::AccessDenied)
    }

    fn font(&self, index: usize) -> Option<Font> {
        FONTS.0.get(index).cloned()
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        None
    }
}

fn messages<T: std::fmt::Debug>(errors: impl IntoIterator<Item = T>) -> PdfError {
    PdfError(
        errors
            .into_iter()
            .map(|e| format!("{e:?}"))
            .collect::<Vec<_>>()
            .join("; "),
    )
}

fn layout(json: &str) -> Result<PagedDocument, PdfError> {
    let (view, images) = view(json)?;
    let data = serde_json::to_string(&view).map_err(|e| PdfError(e.to_string()))?;
    let images: Array = images.into_iter().map(IntoValue::into_value).collect();
    let inputs: Dict = [
        (Str::from("data"), data.as_str().into_value()),
        (Str::from("images"), TypstValue::Array(images)),
    ]
    .into_iter()
    .collect();
    let path = VirtualPath::new("documento.typ").map_err(|e| PdfError(format!("{e:?}")))?;
    let world = EditorWorld {
        library: LazyHash::new(Library::builder().with_inputs(inputs).build()),
        main: Source::new(
            FileId::new(RootedPath::new(VirtualRoot::Project, path)),
            TEMPLATE.to_owned(),
        ),
    };
    typst::compile(&world).output.map_err(|errors| {
        messages(errors.iter().map(|e| {
            // The line of the template helps when the template is changed.
            let line = typst::WorldExt::range(&world, e.span)
                .filter(|r| e.span.id() == Some(world.main.id()) && r.start <= TEMPLATE.len())
                .map_or(0, |r| TEMPLATE[..r.start].matches('\n').count() + 1);
            format!("{} (documento.typ:{line})", e.message)
        }))
    })
}

/// Renders the JSON text of a `.odoc` document as a tagged PDF (A4, its
/// margins and orientation, header and footer with page numbers).
pub fn editor_pdf(odoc_json: &str) -> Result<Vec<u8>, PdfError> {
    let compiled = layout(odoc_json)?;
    typst_pdf::pdf(&compiled, &PdfOptions::default())
        .map_err(|errors| messages(errors.iter().map(|e| e.message.to_string())))
}

/// The text drawn on each page, in reading order of the frames. Tests use it
/// to check the page numbers without parsing the compressed PDF.
#[doc(hidden)]
pub fn editor_page_texts(odoc_json: &str) -> Result<Vec<String>, PdfError> {
    fn walk(frame: &typst::layout::Frame, out: &mut String) {
        for (_, item) in frame.items() {
            match item {
                typst::layout::FrameItem::Group(group) => walk(&group.frame, out),
                typst::layout::FrameItem::Text(text) => {
                    out.push_str(&text.text);
                    out.push(' ');
                }
                _ => {}
            }
        }
    }
    let compiled = layout(odoc_json)?;
    Ok(compiled
        .pages()
        .iter()
        .map(|page| {
            let mut text = String::new();
            walk(&page.frame, &mut text);
            text
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_fields_in_header_and_footer() {
        assert_eq!(
            segments("Página {página} de {PAGINAS}"),
            vec![
                Segment::Text {
                    s: "Página ".into()
                },
                Segment::Page,
                Segment::Text { s: " de ".into() },
                Segment::Pages,
            ]
        );
        assert_eq!(
            segments("{otra} {pagina"),
            vec![Segment::Text {
                s: "{otra} {pagina".into()
            }]
        );
    }

    #[test]
    fn document_style_sets_font_size_spacing_and_paragraph_alignment() {
        let json = r#"{"title":"T","style":{"font":"serif","size_pt":14,"line_height":"1.5","align":"justify"},
            "content":{"type":"doc","content":[
              {"type":"heading","attrs":{"level":1,"textAlign":null},"content":[{"type":"text","text":"Tema"}]},
              {"type":"paragraph","attrs":{"textAlign":null,"lineHeight":null},"content":[{"type":"text","text":"a"}]},
              {"type":"paragraph","attrs":{"textAlign":"left","lineHeight":"2"},"content":[{"type":"text","text":"b"}]}]}}"#;
        let (styled, _) = view(json).unwrap();
        let out = serde_json::to_value(&styled).unwrap();
        assert_eq!(out["style"]["font"], "Liberation Serif");
        assert_eq!(out["style"]["size"], 14.0);
        let blocks = &out["blocks"];
        assert_eq!(blocks[0]["align"], "left", "headings stay left");
        assert_eq!(blocks[0]["spacing"], 1.5);
        assert_eq!(blocks[1]["align"], "justify");
        assert_eq!(blocks[1]["spacing"], 1.5);
        assert_eq!(blocks[2]["align"], "left");
        assert_eq!(blocks[2]["spacing"], 2.0);
        // Without a style: the editor's default (sans, 12 pt, 1.15, left).
        let (plain, _) =
            view(r#"{"content":{"type":"doc","content":[{"type":"paragraph"}]}}"#).unwrap();
        let plain = serde_json::to_value(&plain).unwrap();
        assert_eq!(plain["style"]["font"], "Liberation Sans");
        assert_eq!(plain["blocks"][0]["align"], "left");
        assert_eq!(plain["blocks"][0]["spacing"], 1.15);
    }

    #[test]
    fn fonts_links_sizes_and_images_are_checked() {
        assert_eq!(
            font_of("\"Liberation Serif\", serif"),
            Some("Liberation Serif")
        );
        assert_eq!(font_of("Arial"), Some("Liberation Sans"));
        assert_eq!(font_of("Comic Sans MS"), None);
        assert_eq!(size_pt("16px"), Some(12.0));
        assert_eq!(size_pt("14pt"), Some(14.0));
        assert_eq!(safe_link("javascript:alert(1)"), None);
        assert!(safe_link("https://example.org").is_some());
        // Not an image, though it says so.
        assert!(decode_image("data:image/png;base64,aGVsbG8=").is_none());
        assert!(decode_image("https://example.org/a.png").is_none());
    }
}
