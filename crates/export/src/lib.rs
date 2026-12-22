//! opendocx exporters: tagged PDF through Typst (phase 1), quarterly xlsx
//! report (phase 2), PDF of editor documents (phase 4). See docs/PLAN.md §1 and §8.

pub mod document_xlsx;
pub mod editor;
pub mod office;
pub mod pdf;
pub mod sheet;
pub mod spell;
pub mod xlsx;

/// Language tag written into every exported document (WCAG 3.1.1).
pub const DOCUMENT_LANG: &str = "es-ES";

/// File name for an exported document: "Factura 2026-001 - Reformas Ejemplo SL.pdf".
/// Characters that Windows, Android or Linux refuse in names are removed.
pub fn file_name(doc: &opendocx_core::model::Document, extension: &str) -> String {
    use opendocx_core::model::DocKind;
    let kind = match doc.kind {
        DocKind::Factura => "Factura",
        DocKind::Rectificativa => "Factura rectificativa",
        DocKind::Presupuesto => "Presupuesto",
        DocKind::Albaran => "Albarán",
    };
    let number = doc.display_number.as_deref().unwrap_or("borrador");
    let mut name = format!("{kind} {number}");
    if let Some(client) = doc.client.as_ref().filter(|c| !c.name.trim().is_empty()) {
        name.push_str(" - ");
        name.push_str(client.name.trim());
    }
    let clean: String = name
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        .collect();
    let clean: String = clean
        .trim()
        .trim_end_matches('.')
        .chars()
        .take(120)
        .collect();
    format!("{clean}.{extension}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_is_spanish() {
        assert!(DOCUMENT_LANG.starts_with("es"));
    }
}
