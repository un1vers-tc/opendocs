//! Word templates imported by the user (docs/PLANTILLAS.md).
//!
//! The user prepares a .docx with tags such as `{numero}` or
//! `{#lineas}…{/lineas}`. The UI reads the tags with the same engine that
//! later fills them (docxtemplater, src/lib/export/template.ts) and sends
//! their paths here (`"numero"`, `"lineas.descripcion"`). This module says
//! which tags are unknown, misplaced or still missing for an invoice, and
//! stores the file (content-addressed blob) with its `templates` row.

use crate::blobs;
use crate::db::{new_id, WriteTx};
use crate::error::{Error, Result};
use crate::model::{DocFont, DocumentStyle};
use crate::settings;
use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

/// Largest template accepted (a template with a logo is far smaller).
pub const MAX_TEMPLATE_BYTES: usize = 20 * 1024 * 1024;
/// Longest template name, in characters.
pub const MAX_NAME_CHARS: usize = 80;
pub const DOCX_MIME: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const ZIP_SIGNATURE: &[u8] = b"PK\x03\x04";
const KIND_IMPORT: &str = "docx_import";

/// The loop that repeats once per invoice line.
pub const LOOP_TAG: &str = "lineas";

/// Tags filled from the issued document (src/lib/export/template.ts
/// `templateData` builds exactly these keys; a Vitest checks it).
pub const TAGS: &[&str] = &[
    "tipo",
    "numero",
    "fecha",
    "fecha_operacion",
    "vencimiento",
    "emisor_nombre",
    "emisor_nif",
    "emisor_direccion",
    "emisor_poblacion",
    "emisor_telefono",
    "emisor_email",
    "iban",
    "cliente_nombre",
    "cliente_nif",
    "cliente_direccion",
    "cliente_poblacion",
    "cliente_pais",
    "lineas",
    "base",
    "iva_porcentaje",
    "iva",
    "con_irpf",
    "irpf_porcentaje",
    "irpf",
    "total",
    "texto_legal",
    "notas",
    "motivo_rectificacion",
    "pie",
];

/// Tags that only have a value inside `{#lineas}…{/lineas}`.
pub const LINE_TAGS: &[&str] = &["descripcion", "cantidad", "unidad", "precio", "importe"];

/// What an invoice must show (RD 1619/2012, art. 6): number, dates, both
/// parties with NIF and address, the lines with quantity and unit price,
/// base, rate, tax, withholding, total and the legal mentions (ISP, the
/// invoice a corrective one rectifies).
pub const REQUIRED_TAGS: &[&str] = &[
    "tipo",
    "numero",
    "fecha",
    "fecha_operacion",
    "emisor_nombre",
    "emisor_nif",
    "emisor_direccion",
    "emisor_poblacion",
    "cliente_nombre",
    "cliente_nif",
    "cliente_direccion",
    "cliente_poblacion",
    "lineas",
    "base",
    "iva_porcentaje",
    "iva",
    "irpf",
    "total",
    "texto_legal",
];
pub const REQUIRED_LINE_TAGS: &[&str] = &["descripcion", "cantidad", "precio", "importe"];

/// Look of an imported template, read from its .docx by the UI
/// (src/lib/export/templateLook.ts): used by «PDF con mi plantilla», which is
/// opendocx's own layout in the template's colour and font (task 5.13).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TemplateStyle {
    /// `#rrggbb`, kept only if it reads well on white (4.5:1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<DocFont>,
}

impl TemplateStyle {
    /// Drops a colour that is not `#rrggbb` or is too light to read on paper.
    pub fn cleaned(&self) -> TemplateStyle {
        let accent = self
            .accent
            .as_deref()
            .map(|hex| hex.trim().to_ascii_lowercase())
            .filter(|hex| settings::contrast_on_white(hex).is_some_and(|ratio| ratio >= 4.5));
        TemplateStyle {
            accent,
            font: self.font,
        }
    }

    /// The look of the PDF: the user's style with the template's colour and font.
    pub fn over(&self, base: &DocumentStyle) -> DocumentStyle {
        let own = self.cleaned();
        DocumentStyle {
            accent: own.accent.unwrap_or_else(|| base.accent.clone()),
            font: own.font.unwrap_or(base.font),
            logo_position: base.logo_position,
        }
    }
}

/// One row of `templates`.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Template {
    pub id: String,
    pub name: String,
    /// `builtin` or `docx_import`.
    pub kind: String,
    pub source_blob: Option<String>,
    pub tagged_blob: Option<String>,
    /// The Word template used by «Guardar con mi plantilla».
    pub is_default: bool,
    /// Tag paths found when it was imported; `None` if imported before they
    /// were stored (the UI then reads them from the file).
    pub tags: Option<Vec<String>>,
    /// Required data the template does not show (empty if `tags` is `None`).
    pub missing: Vec<String>,
    /// Colour and font for its PDF (empty for templates imported before 5.13).
    pub style: TemplateStyle,
}

/// Problems found in the tags of an imported template. Tag names without braces.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct TagReport {
    /// Data an invoice needs that the template does not show.
    pub missing: Vec<String>,
    /// Tags opendocx does not know: they stay empty.
    pub unknown: Vec<String>,
    /// Line tags used outside `{#lineas}…{/lineas}`: they stay empty.
    pub misplaced: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Imported {
    pub template: Template,
    pub report: TagReport,
    /// The same file was already a template with this name: nothing was added.
    pub already_present: bool,
}

/// Compares the tag paths found in a template with the known tags.
pub fn check_tags(paths: &[String]) -> TagReport {
    let mut unknown = BTreeSet::new();
    let mut misplaced = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut seen_in_lines = BTreeSet::new();
    for path in paths {
        let mut in_lines = false;
        for segment in path.split('.') {
            let tag = segment.trim().to_lowercase();
            if tag.is_empty() {
                continue;
            }
            if TAGS.contains(&tag.as_str()) {
                seen.insert(tag.clone());
            } else if LINE_TAGS.contains(&tag.as_str()) {
                if in_lines {
                    seen_in_lines.insert(tag.clone());
                } else {
                    misplaced.insert(tag.clone());
                }
            } else {
                unknown.insert(tag.clone());
            }
            if tag == LOOP_TAG {
                in_lines = true;
            }
        }
    }
    let mut missing: Vec<String> = REQUIRED_TAGS
        .iter()
        .filter(|tag| !seen.contains(**tag))
        .map(|tag| (*tag).to_owned())
        .collect();
    missing.extend(
        REQUIRED_LINE_TAGS
            .iter()
            .filter(|tag| !seen_in_lines.contains(**tag))
            .map(|tag| (*tag).to_owned()),
    );
    TagReport {
        missing,
        unknown: unknown.into_iter().collect(),
        misplaced: misplaced.into_iter().collect(),
    }
}

fn clean_name(name: &str) -> Result<String> {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid {
            field: "template_name",
            code: "required",
        });
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(Error::Invalid {
            field: "template_name",
            code: "too_long",
        });
    }
    Ok(name.to_owned())
}

const COLUMNS: &str = "id, name, kind, source_blob, tagged_blob, is_default, tags_json, style_json";

fn from_row(row: &Row<'_>) -> rusqlite::Result<Template> {
    let tags: Option<Vec<String>> = row
        .get::<_, Option<String>>(6)?
        .and_then(|json| serde_json::from_str(&json).ok());
    let missing = tags
        .as_deref()
        .map(|tags| check_tags(tags).missing)
        .unwrap_or_default();
    Ok(Template {
        id: row.get(0)?,
        name: row.get(1)?,
        kind: row.get(2)?,
        source_blob: row.get(3)?,
        tagged_blob: row.get(4)?,
        is_default: row.get(5)?,
        tags,
        missing,
        style: row
            .get::<_, Option<String>>(7)?
            .and_then(|json| serde_json::from_str::<TemplateStyle>(&json).ok())
            .map(|style| style.cleaned())
            .unwrap_or_default(),
    })
}

/// Templates that were not deleted, the default ones first.
pub fn list(conn: &Connection) -> Result<Vec<Template>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM templates WHERE deleted = 0
         ORDER BY is_default DESC, name COLLATE NOCASE, id"
    ))?;
    let rows = stmt.query_map([], from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn get(conn: &Connection, id: &str) -> Result<Template> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM templates WHERE id = ?1 AND deleted = 0"),
        [id],
        from_row,
    )
    .optional()?
    .ok_or(Error::NotFound("template"))
}

/// The imported Word template used by «Guardar con mi plantilla»: the
/// default one, or the newest if two devices chose different defaults.
pub fn default_docx(conn: &Connection) -> Result<Option<Template>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT {COLUMNS} FROM templates WHERE kind = ?1 AND deleted = 0
                 ORDER BY is_default DESC, hlc DESC, id DESC LIMIT 1"
            ),
            [KIND_IMPORT],
            from_row,
        )
        .optional()?)
}

fn set_flag(tx: &WriteTx<'_>, id: &str, is_default: bool) -> Result<()> {
    let stamp = tx.stamp()?;
    tx.execute(
        "UPDATE templates SET is_default = ?2, hlc = ?3, local_seq = ?4 WHERE id = ?1",
        (id, is_default, &stamp.hlc, stamp.seq),
    )?;
    Ok(())
}

/// Stores a pre-tagged .docx (already checked and converted by the UI) as a
/// new template. The first imported template becomes the default one. The
/// same file under the same name is not added twice (a template file opened
/// again, for example).
pub fn import_docx(
    tx: &WriteTx<'_>,
    blobs_dir: &Path,
    name: &str,
    bytes: &[u8],
    tags: &[String],
    style: &TemplateStyle,
) -> Result<Imported> {
    let name = clean_name(name)?;
    if bytes.len() > MAX_TEMPLATE_BYTES {
        return Err(Error::Invalid {
            field: "template_file",
            code: "too_big",
        });
    }
    if !bytes.starts_with(ZIP_SIGNATURE) {
        return Err(Error::Invalid {
            field: "template_file",
            code: "format",
        });
    }
    let hash = blobs::put(tx, blobs_dir, bytes, DOCX_MIME)?;
    let twin: Option<String> = tx
        .query_row(
            "SELECT id FROM templates WHERE kind = ?1 AND tagged_blob = ?2 AND name = ?3
             AND deleted = 0 LIMIT 1",
            (KIND_IMPORT, &hash, &name),
            |row| row.get(0),
        )
        .optional()?;
    if let Some(id) = twin {
        return Ok(Imported {
            template: get(tx, &id)?,
            report: check_tags(tags),
            already_present: true,
        });
    }
    let is_default = default_docx(tx)?.is_none();
    let stamp = tx.stamp()?;
    let id = new_id();
    tx.execute(
        "INSERT INTO templates (id, name, kind, source_blob, tagged_blob, is_default, hlc, local_seq,
                                tags_json, style_json)
         VALUES (?1, ?2, ?3, ?4, ?4, ?5, ?6, ?7, ?8, ?9)",
        (
            &id,
            &name,
            KIND_IMPORT,
            &hash,
            is_default,
            &stamp.hlc,
            stamp.seq,
            serde_json::to_string(tags)?,
            serde_json::to_string(&style.cleaned())?,
        ),
    )?;
    Ok(Imported {
        template: get(tx, &id)?,
        report: check_tags(tags),
        already_present: false,
    })
}

/// Makes `id` the default template of its kind.
pub fn set_default(tx: &WriteTx<'_>, id: &str) -> Result<Template> {
    let template = get(tx, id)?;
    let others: Vec<String> = {
        let mut stmt = tx.prepare(
            "SELECT id FROM templates
             WHERE kind = ?1 AND is_default = 1 AND deleted = 0 AND id <> ?2",
        )?;
        let rows = stmt.query_map((&template.kind, id), |row| row.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for other in others {
        set_flag(tx, &other, false)?;
    }
    if !template.is_default {
        set_flag(tx, id, true)?;
    }
    get(tx, id)
}

/// Deletes a template (tombstone; the file stays for documents that used
/// it). If it was the default, the newest one left of its kind takes over.
pub fn delete(tx: &WriteTx<'_>, id: &str) -> Result<()> {
    let template = get(tx, id)?;
    let stamp = tx.stamp()?;
    tx.execute(
        "UPDATE templates SET deleted = 1, is_default = 0, hlc = ?2, local_seq = ?3 WHERE id = ?1",
        (id, &stamp.hlc, stamp.seq),
    )?;
    if template.is_default {
        let next: Option<String> = tx
            .query_row(
                "SELECT id FROM templates WHERE kind = ?1 AND deleted = 0 ORDER BY id DESC LIMIT 1",
                [&template.kind],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(next) = next {
            set_flag(tx, &next, true)?;
        }
    }
    Ok(())
}

/// File name of a template saved as .dotx (`None`: the example template).
/// Characters that Windows, Android or Linux refuse in names are removed.
pub fn dotx_file_name(template: Option<&Template>) -> String {
    let stem = template.map_or("Plantilla de opendocx", |t| t.name.as_str());
    let clean: String = stem
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        .collect();
    let clean = clean.trim().trim_end_matches('.').trim();
    let clean = if clean.is_empty() { "Plantilla" } else { clean };
    // Windows refuses device names as file names, even with an extension.
    let device = clean
        .split('.')
        .next()
        .unwrap_or(clean)
        .trim()
        .to_ascii_uppercase();
    let is_device = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (device.len() == 4
            && (device.starts_with("COM") || device.starts_with("LPT"))
            && device.as_bytes()[3].is_ascii_digit());
    if is_device {
        format!("{clean} (plantilla).dotx")
    } else {
        format!("{clean}.dotx")
    }
}

/// `name`, «name (2)», «name (3)»… in `dir`.
fn file_name_candidates<'a>(
    dir: &'a std::path::Path,
    name: &'a str,
) -> impl Iterator<Item = std::path::PathBuf> + 'a {
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    let dot = if ext.is_empty() { "" } else { "." };
    std::iter::once(name.to_owned())
        .chain((2..100).map(move |n| format!("{stem} ({n}){dot}{ext}")))
        .map(|candidate| dir.join(candidate))
}

/// `name` in `dir`, or «name (2)», «name (3)»… when the file already exists.
pub fn free_file_name(dir: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    file_name_candidates(dir, name).find(|path| !path.exists())
}

/// Writes `bytes` to a NEW file `name` in `dir` («name (2)»… when it exists)
/// and returns its path. An existing file is never replaced, even one that
/// appears while this runs (`create_new`).
pub fn write_new_file(
    dir: &std::path::Path,
    name: &str,
    bytes: &[u8],
) -> std::io::Result<std::path::PathBuf> {
    use std::io::Write;
    for path in file_name_candidates(dir, name) {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                if let Err(e) = file.write_all(bytes).and_then(|()| file.sync_all()) {
                    drop(file);
                    let _ = std::fs::remove_file(&path); // never leave half a file
                    return Err(e);
                }
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn paths(list: &[&str]) -> Vec<String> {
        list.iter().map(|p| (*p).to_owned()).collect()
    }

    fn complete() -> Vec<String> {
        let mut all: Vec<String> = REQUIRED_TAGS.iter().map(|t| (*t).to_owned()).collect();
        all.extend(REQUIRED_LINE_TAGS.iter().map(|t| format!("lineas.{t}")));
        all
    }

    #[test]
    fn reports_missing_unknown_and_misplaced_tags() {
        assert_eq!(check_tags(&complete()), TagReport::default());

        let report = check_tags(&paths(&[
            "numero",
            "Cliente_Nombre",
            "color_favorito",
            "descripcion",
            "lineas.descripcion",
            "lineas.numero",
            "con_irpf.irpf",
            "notas.notas",
        ]));
        assert_eq!(report.unknown, ["color_favorito"]);
        assert_eq!(report.misplaced, ["descripcion"]);
        assert!(report.missing.contains(&"fecha".to_owned()));
        assert!(report.missing.contains(&"cantidad".to_owned()));
        for present in ["numero", "cliente_nombre", "lineas", "irpf", "descripcion"] {
            assert!(!report.missing.contains(&present.to_owned()), "{present}");
        }
    }

    #[test]
    fn imports_lists_defaults_and_deletes() {
        let dir = std::env::temp_dir().join(format!("opendocx-templates-{}", new_id()));
        let mut db = Db::open_in_memory().unwrap();
        let docx = [ZIP_SIGNATURE, b"invented template"].concat();

        let first = db
            .write(|tx| {
                import_docx(
                    tx,
                    &dir,
                    "  Mi plantilla  ",
                    &docx,
                    &complete(),
                    &TemplateStyle::default(),
                )
            })
            .unwrap();
        assert_eq!(first.template.name, "Mi plantilla");
        assert_eq!(first.template.kind, KIND_IMPORT);
        assert!(first.template.is_default, "the first one is the default");
        assert_eq!(first.report, TagReport::default());
        let hash = first.template.tagged_blob.clone().unwrap();
        assert_eq!(blobs::read(&dir, &hash).unwrap(), docx);

        let second = db
            .write(|tx| {
                import_docx(
                    tx,
                    &dir,
                    "Otra",
                    &docx,
                    &paths(&["numero"]),
                    &TemplateStyle::default(),
                )
            })
            .unwrap();
        assert!(!second.template.is_default);
        assert!(second.report.missing.contains(&"total".to_owned()));
        // The template remembers what it lacks.
        assert_eq!(second.template.missing, second.report.missing);
        assert!(first.template.missing.is_empty());

        db.write(|tx| set_default(tx, &second.template.id)).unwrap();
        let all = list(db.conn()).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all.iter().filter(|t| t.is_default).count(), 1);
        assert_eq!(
            default_docx(db.conn()).unwrap().unwrap().id,
            second.template.id
        );

        db.write(|tx| delete(tx, &second.template.id)).unwrap();
        let left = default_docx(db.conn()).unwrap().unwrap();
        assert_eq!(left.id, first.template.id);
        assert!(left.is_default, "the default passes to the one left");
        assert!(matches!(
            get(db.conn(), &second.template.id),
            Err(Error::NotFound("template"))
        ));
        db.write(|tx| delete(tx, &first.template.id)).unwrap();
        assert!(default_docx(db.conn()).unwrap().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn keeps_a_readable_style_and_does_not_add_the_same_file_twice() {
        let dir = std::env::temp_dir().join(format!("opendocx-templates-{}", new_id()));
        let mut db = Db::open_in_memory().unwrap();
        let docx = [ZIP_SIGNATURE, b"invented styled template"].concat();
        let style = TemplateStyle {
            accent: Some("#1D4ED8".into()),
            font: Some(DocFont::Serif),
        };
        let first = db
            .write(|tx| import_docx(tx, &dir, "Azul", &docx, &complete(), &style))
            .unwrap();
        assert!(!first.already_present);
        assert_eq!(first.template.style.accent.as_deref(), Some("#1d4ed8"));
        let base = DocumentStyle::default();
        let look = first.template.style.over(&base);
        assert_eq!(
            (look.accent.as_str(), look.font),
            ("#1d4ed8", DocFont::Serif)
        );
        assert_eq!(look.logo_position, base.logo_position);

        let again = db
            .write(|tx| import_docx(tx, &dir, "Azul", &docx, &complete(), &style))
            .unwrap();
        assert!(again.already_present);
        assert_eq!(again.template.id, first.template.id);
        assert_eq!(list(db.conn()).unwrap().len(), 1);

        // Too light to read on paper: the user's own colour is used instead.
        let pale = TemplateStyle {
            accent: Some("#ffff00".into()),
            font: None,
        };
        let light = db
            .write(|tx| import_docx(tx, &dir, "Amarilla", &docx, &complete(), &pale))
            .unwrap();
        assert_eq!(light.template.style, TemplateStyle::default());
        assert_eq!(light.template.style.over(&base), base);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn refuses_bad_names_and_files() {
        let dir = std::env::temp_dir().join(format!("opendocx-templates-{}", new_id()));
        let mut db = Db::open_in_memory().unwrap();
        let docx = [ZIP_SIGNATURE, b"x"].concat();
        let cases: [(&str, &[u8], &str, &str); 3] = [
            ("  ", &docx, "template_name", "required"),
            (&"a".repeat(81), &docx, "template_name", "too_long"),
            ("Bien", b"%PDF-1.7", "template_file", "format"),
        ];
        for (name, bytes, field, code) in cases {
            let result =
                db.write(|tx| import_docx(tx, &dir, name, bytes, &[], &TemplateStyle::default()));
            assert!(
                matches!(result, Err(Error::Invalid { field: f, code: c }) if f == field && c == code),
                "{field} {code}"
            );
        }
        assert!(list(db.conn()).unwrap().is_empty());
    }

    #[test]
    fn dotx_names_are_safe() {
        assert_eq!(dotx_file_name(None), "Plantilla de opendocx.dotx");
        let template = Template {
            id: "1".into(),
            name: "Mi/plantilla: 2026?".into(),
            kind: KIND_IMPORT.into(),
            source_blob: None,
            tagged_blob: None,
            is_default: false,
            tags: None,
            missing: Vec::new(),
            style: TemplateStyle::default(),
        };
        assert_eq!(dotx_file_name(Some(&template)), "Miplantilla 2026.dotx");
        for device in ["CON", "nul", "Com1", "LPT9.x"] {
            let named = Template {
                name: device.into(),
                ..template.clone()
            };
            assert_eq!(
                dotx_file_name(Some(&named)),
                format!("{device} (plantilla).dotx")
            );
        }
        let dir = std::env::temp_dir().join(format!("opendocx-dotx-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Mía.dotx"), b"x").unwrap();
        std::fs::write(dir.join("Mía (2).dotx"), b"x").unwrap();
        assert_eq!(
            free_file_name(&dir, "Mía.dotx"),
            Some(dir.join("Mía (3).dotx"))
        );
        assert_eq!(
            free_file_name(&dir, "Otra.dotx"),
            Some(dir.join("Otra.dotx"))
        );
        // Writing never replaces a file: the old one keeps its bytes.
        let path = write_new_file(&dir, "Mía.dotx", b"nuevo").unwrap();
        assert_eq!(path, dir.join("Mía (3).dotx"));
        assert_eq!(std::fs::read(dir.join("Mía.dotx")).unwrap(), b"x");
        assert_eq!(std::fs::read(&path).unwrap(), b"nuevo");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
