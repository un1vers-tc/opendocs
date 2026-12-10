//! opendocx exporters: tagged PDF through Typst (phase 1), quarterly xlsx
//! report (phase 2). See docs/PLAN.md §1 and §8.

/// Language tag written into every exported document (WCAG 3.1.1).
pub const DOCUMENT_LANG: &str = "es-ES";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_is_spanish() {
        assert!(DOCUMENT_LANG.starts_with("es"));
    }
}
