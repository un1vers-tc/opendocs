//! Settings shared by all devices (issuer, tax options) and settings local to
//! this device. Synced settings are one JSON value per key, last writer wins.

use crate::db::{new_id, WriteTx};
use crate::error::{Error, Result};
use crate::model::{
    DeviceEntry, DeviceRegistry, DocumentStyle, InvoiceSettings, Issuer, TaxSettings,
};
use crate::money::MAX_RATE_BP;
use crate::validate::{validate_iban, validate_tax_id};
use rusqlite::{Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Serialize};

pub const KEY_ISSUER: &str = "issuer";
pub const KEY_TAX: &str = "tax";
pub const KEY_INVOICE: &str = "invoice";
pub const KEY_STYLE: &str = "style";
pub const KEY_INSTALLATION: &str = "installation_id";
pub const KEY_DEVICES: &str = "device_registry";

/// Reads a synced setting.
pub fn get<T: DeserializeOwned>(conn: &Connection, key: &str) -> Result<Option<T>> {
    let json: Option<String> = conn
        .query_row(
            "SELECT value_json FROM settings WHERE key = ?1 AND deleted = 0",
            [key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(json.map(|j| serde_json::from_str(&j)).transpose()?)
}

/// Writes a synced setting.
pub fn set<T: Serialize>(tx: &WriteTx<'_>, key: &str, value: &T) -> Result<()> {
    let stamp = tx.stamp()?;
    tx.execute(
        "INSERT INTO settings (key, value_json, hlc, local_seq, deleted) VALUES (?1, ?2, ?3, ?4, 0)
         ON CONFLICT (key) DO UPDATE SET value_json = excluded.value_json, hlc = excluded.hlc,
                                         local_seq = excluded.local_seq, deleted = 0",
        (key, serde_json::to_string(value)?, &stamp.hlc, stamp.seq),
    )?;
    Ok(())
}

/// Reads a setting that never leaves this device (theme, output folder, PIN hash…).
pub fn get_local<T: DeserializeOwned>(conn: &Connection, key: &str) -> Result<Option<T>> {
    let json: Option<String> = conn
        .query_row(
            "SELECT value_json FROM device_settings WHERE key = ?1",
            [key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(json.map(|j| serde_json::from_str(&j)).transpose()?)
}

/// Writes a setting that never leaves this device.
pub fn set_local<T: Serialize>(conn: &Connection, key: &str, value: &T) -> Result<()> {
    conn.execute(
        "INSERT INTO device_settings (key, value_json) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value_json = excluded.value_json",
        (key, serde_json::to_string(value)?),
    )?;
    Ok(())
}

fn required(field: &'static str, value: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(Error::Invalid {
            field,
            code: "required",
        });
    }
    Ok(value.to_owned())
}

pub fn issuer(conn: &Connection) -> Result<Option<Issuer>> {
    get(conn, KEY_ISSUER)
}

/// Validates and saves the contractor's details. Returns the normalized data.
pub fn set_issuer(tx: &WriteTx<'_>, input: &Issuer) -> Result<Issuer> {
    let nif = validate_tax_id(&input.nif).map_err(|e| Error::Invalid {
        field: "nif",
        code: e.code(),
    })?;
    let iban = if input.iban.trim().is_empty() {
        String::new()
    } else {
        validate_iban(&input.iban).map_err(|e| Error::Invalid {
            field: "iban",
            code: e.code(),
        })?
    };
    let email = input.email.trim().to_owned();
    if !email.is_empty() && !is_email(&email) {
        return Err(Error::Invalid {
            field: "email",
            code: "format",
        });
    }
    let issuer = Issuer {
        legal_name: required("legal_name", &input.legal_name)?,
        nif: nif.normalized,
        address: required("address", &input.address)?,
        postal_code: required("postal_code", &input.postal_code)?,
        city: required("city", &input.city)?,
        province: input.province.trim().to_owned(),
        phone: input.phone.trim().to_owned(),
        email,
        iban,
        logo_blob: match input.logo_blob.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(hash) if crate::blobs::exists(tx, hash)? => Some(hash.to_owned()),
            Some(_) => {
                return Err(Error::Invalid {
                    field: "logo",
                    code: "format",
                })
            }
        },
    };
    set(tx, KEY_ISSUER, &issuer)?;
    Ok(issuer)
}

/// Loose check that catches typing mistakes: something@something.tld, no spaces.
pub fn is_email(value: &str) -> bool {
    match value.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && !value.contains(char::is_whitespace)
                && !domain.contains('@')
                && domain.split('.').count() >= 2
                && domain.split('.').all(|part| !part.is_empty())
        }
        None => false,
    }
}

pub fn tax(conn: &Connection) -> Result<TaxSettings> {
    Ok(get(conn, KEY_TAX)?.unwrap_or_default())
}

pub fn set_tax(tx: &WriteTx<'_>, input: &TaxSettings) -> Result<TaxSettings> {
    let mut tax = input.clone();
    tax.irpf_options_bp.sort_unstable();
    tax.irpf_options_bp.dedup();
    let rates = [tax.iva_general_bp, tax.iva_reducido_bp, tax.irpf_default_bp];
    if rates
        .iter()
        .chain(&tax.irpf_options_bp)
        .any(|rate| *rate > MAX_RATE_BP)
    {
        return Err(Error::Invalid {
            field: "rate",
            code: "invalid_rate",
        });
    }
    if !tax.irpf_options_bp.contains(&tax.irpf_default_bp) {
        tax.irpf_options_bp.push(tax.irpf_default_bp);
        tax.irpf_options_bp.sort_unstable();
    }
    tax.isp_legend = required("isp_legend", &tax.isp_legend)?;
    tax.reducido_note = tax.reducido_note.trim().to_owned();
    set(tx, KEY_TAX, &tax)?;
    Ok(tax)
}

pub fn invoice(conn: &Connection) -> Result<InvoiceSettings> {
    Ok(get(conn, KEY_INVOICE)?.unwrap_or_default())
}

pub fn set_invoice(tx: &WriteTx<'_>, input: &InvoiceSettings) -> Result<InvoiceSettings> {
    let invoice = InvoiceSettings {
        payment_terms_days: input.payment_terms_days.filter(|days| *days <= 365),
        footer_note: input.footer_note.trim().to_owned(),
    };
    set(tx, KEY_INVOICE, &invoice)?;
    Ok(invoice)
}

/// Contrast ratio (WCAG 2.x) of a `#RRGGBB` colour against white, or `None`
/// if the text is not exactly that format.
pub fn contrast_on_white(hex: &str) -> Option<f64> {
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| {
        let v = f64::from(u8::from_str_radix(&digits[i..i + 2], 16).ok()?) / 255.0;
        Some(if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        })
    };
    let luminance = 0.2126 * channel(0)? + 0.7152 * channel(2)? + 0.0722 * channel(4)?;
    Some(1.05 / (luminance + 0.05))
}

pub fn style(conn: &Connection) -> Result<DocumentStyle> {
    let style: DocumentStyle = get(conn, KEY_STYLE)?.unwrap_or_default();
    // A stored accent that is not valid (a manual edit, a future sync) would
    // make every PDF fail: fall back to the default look instead.
    match contrast_on_white(&style.accent) {
        Some(ratio) if ratio >= 4.5 => Ok(style),
        _ => Ok(DocumentStyle::default()),
    }
}

/// Validates and saves the document look. The accent is used as text colour
/// on white paper, so it must reach 4.5:1 contrast (WCAG AA).
pub fn set_style(tx: &WriteTx<'_>, input: &DocumentStyle) -> Result<DocumentStyle> {
    let accent = input.accent.trim().to_ascii_lowercase();
    let Some(ratio) = contrast_on_white(&accent) else {
        return Err(Error::Invalid {
            field: "accent",
            code: "format",
        });
    };
    if ratio < 4.5 {
        return Err(Error::Invalid {
            field: "accent",
            code: "low_contrast",
        });
    }
    let style = DocumentStyle {
        accent,
        ..input.clone()
    };
    set(tx, KEY_STYLE, &style)?;
    Ok(style)
}

pub fn installation_id(conn: &Connection) -> Result<Option<String>> {
    get(conn, KEY_INSTALLATION)
}

/// First run on the first device: creates the installation and gives this
/// device the invoice numbering (lease, epoch 1). Does nothing if the
/// installation already exists (for example after pairing).
pub fn initialize_installation(tx: &WriteTx<'_>, device_name: &str) -> Result<()> {
    if installation_id(tx)?.is_some() {
        return Ok(());
    }
    set(tx, KEY_INSTALLATION, &new_id())?;
    let mut registry = DeviceRegistry::new();
    registry.insert(
        tx.device_id().to_owned(),
        DeviceEntry {
            name: device_name.trim().to_owned(),
            ..DeviceEntry::default()
        },
    );
    set(tx, KEY_DEVICES, &registry)?;
    let stamp = tx.stamp()?;
    tx.execute(
        "INSERT INTO lease (id, holder_device, epoch, series_suffix, hlc, local_seq)
         VALUES ('fiscal', ?1, 1, '', ?2, ?3)",
        (tx.device_id(), &stamp.hlc, stamp.seq),
    )?;
    Ok(())
}

pub fn device_registry(conn: &Connection) -> Result<DeviceRegistry> {
    Ok(get(conn, KEY_DEVICES)?.unwrap_or_default())
}

/// Letters of device tags. A, P and R are skipped: they already start series
/// codes (albaranes, presupuestos, rectificativas).
const TAG_LETTERS: &[u8] = b"BCDEFGHIJKLMNOQSTUVWXYZ";

/// Tags in allocation order: B, C, … Z, then BB, BC, … ZZ.
fn candidate_tags() -> impl Iterator<Item = String> {
    let letter = |byte: &u8| char::from(*byte);
    let single = TAG_LETTERS.iter().map(move |a| letter(a).to_string());
    let double = TAG_LETTERS.iter().flat_map(move |a| {
        TAG_LETTERS
            .iter()
            .map(move |b| format!("{}{}", letter(a), letter(b)))
    });
    single.chain(double)
}

/// Registry ids that start with this hold a tag reserved for a device not
/// known yet (see [`reserve_device_tags`]); they are not devices.
pub const RESERVED_PREFIX: &str = "reserved:";

/// True for a registry entry that only reserves a tag.
pub fn is_reserved(device_id: &str) -> bool {
    device_id.starts_with(RESERVED_PREFIX)
}

/// The first tag no entry of `registry` has ever used.
fn free_tag(registry: &DeviceRegistry) -> Result<String> {
    let used: std::collections::BTreeSet<&str> =
        registry.values().map(|entry| entry.tag.as_str()).collect();
    candidate_tags()
        .find(|tag| !used.contains(tag.as_str()))
        .ok_or(Error::Rule("no_free_device_tag"))
}

/// The tag `device_id` has, or the one [`register_device`] would give it now
/// (nothing is written).
pub fn next_device_tag(conn: &Connection, device_id: &str) -> Result<String> {
    let registry = device_registry(conn)?;
    match registry.get(device_id) {
        Some(entry) => Ok(entry.tag.clone()),
        None => free_tag(&registry),
    }
}

/// Adds a device to the installation and returns its series tag. A device
/// already registered keeps its tag; a new one gets the first tag no entry
/// has ever used, so quote and delivery-note numbers never repeat (tags are
/// never reused, docs/PLAN.md §5).
pub fn register_device(tx: &WriteTx<'_>, device_id: &str, name: &str) -> Result<String> {
    let mut registry = device_registry(tx)?;
    if let Some(entry) = registry.get(device_id) {
        return Ok(entry.tag.clone());
    }
    let tag = free_tag(&registry)?;
    registry.insert(
        device_id.to_owned(),
        DeviceEntry {
            name: name.trim().to_owned(),
            tag: tag.clone(),
            ..DeviceEntry::default()
        },
    );
    set(tx, KEY_DEVICES, &registry)?;
    Ok(tag)
}

/// Reserves the next `count` free tags under `reserved:<tag>` entries, for
/// devices this registry does not know yet (paired after a backup copy was
/// made). They are never handed out to anyone else; the device that already
/// has one keeps it when it pairs again. Returns the reserved tags.
pub fn reserve_device_tags(tx: &WriteTx<'_>, count: usize) -> Result<Vec<String>> {
    let mut registry = device_registry(tx)?;
    let mut reserved = Vec::with_capacity(count);
    for _ in 0..count {
        let tag = free_tag(&registry)?;
        registry.insert(
            format!("{RESERVED_PREFIX}{tag}"),
            DeviceEntry {
                tag: tag.clone(),
                ..DeviceEntry::default()
            },
        );
        reserved.push(tag);
    }
    if !reserved.is_empty() {
        set(tx, KEY_DEVICES, &registry)?;
    }
    Ok(reserved)
}

/// Series tag of a device ("" for the first device of the installation).
pub fn device_tag(conn: &Connection, device_id: &str) -> Result<String> {
    Ok(device_registry(conn)?
        .get(device_id)
        .map(|entry| entry.tag.clone())
        .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    fn valid_issuer() -> Issuer {
        Issuer {
            legal_name: " Reformas Ejemplo ".into(),
            nif: "12.345.678-z".into(),
            address: "Calle Inventada 1".into(),
            postal_code: "28001".into(),
            city: "Madrid".into(),
            iban: "es91 2100 0418 4502 0005 1332".into(),
            email: "hola@ejemplo.es".into(),
            ..Issuer::default()
        }
    }

    #[test]
    fn issuer_is_validated_and_normalized() {
        let mut db = Db::open_in_memory().unwrap();
        let saved = db.write(|tx| set_issuer(tx, &valid_issuer())).unwrap();
        assert_eq!(saved.legal_name, "Reformas Ejemplo");
        assert_eq!(saved.nif, "12345678Z");
        assert_eq!(saved.iban, "ES9121000418450200051332");
        assert_eq!(issuer(db.conn()).unwrap(), Some(saved));

        let bad_nif = Issuer {
            nif: "12345678A".into(),
            ..valid_issuer()
        };
        let error = db.write(|tx| set_issuer(tx, &bad_nif)).unwrap_err();
        assert!(matches!(
            error,
            Error::Invalid {
                field: "nif",
                code: "check"
            }
        ));
        let bad_mail = Issuer {
            email: "hola@ejemplo".into(),
            ..valid_issuer()
        };
        assert!(db.write(|tx| set_issuer(tx, &bad_mail)).is_err());
    }

    #[test]
    fn style_is_validated() {
        use crate::model::{DocFont, LogoPosition, DEFAULT_ACCENT};
        let mut db = Db::open_in_memory().unwrap();
        assert_eq!(style(db.conn()).unwrap().accent, DEFAULT_ACCENT);
        assert!(contrast_on_white(DEFAULT_ACCENT).unwrap() >= 4.5);

        let good = DocumentStyle {
            accent: " #1D4ED8 ".into(),
            font: DocFont::Serif,
            logo_position: LogoPosition::Right,
        };
        let saved = db.write(|tx| set_style(tx, &good)).unwrap();
        assert_eq!(saved.accent, "#1d4ed8");
        assert_eq!(style(db.conn()).unwrap(), saved);

        for (accent, expected) in [
            ("#ffff00", "low_contrast"),
            ("#777777", "low_contrast"),
            ("rojo", "format"),
            ("#12345", "format"),
            ("#gggggg", "format"),
        ] {
            let bad = DocumentStyle {
                accent: accent.into(),
                ..good.clone()
            };
            match db.write(|tx| set_style(tx, &bad)).unwrap_err() {
                Error::Invalid { field, code } => assert_eq!((field, code), ("accent", expected)),
                other => panic!("unexpected {other:?}"),
            }
        }
        // Black is the extreme valid case.
        assert!(contrast_on_white("#000000").unwrap() > 20.0);

        // A bad value stored without `set_style` falls back to the default look.
        let stored = DocumentStyle {
            accent: "#ffff00".into(),
            ..good.clone()
        };
        db.write(|tx| set(tx, KEY_STYLE, &stored)).unwrap();
        assert_eq!(style(db.conn()).unwrap(), DocumentStyle::default());
    }

    #[test]
    fn tax_defaults_and_first_run() {
        let mut db = Db::open_in_memory().unwrap();
        let defaults = tax(db.conn()).unwrap();
        assert_eq!(
            (defaults.iva_general_bp, defaults.irpf_default_bp),
            (2100, 0)
        );
        assert_eq!(defaults.irpf_options_bp, vec![0, 100, 700, 1500]);

        db.write(|tx| initialize_installation(tx, "PC de casa"))
            .unwrap();
        let first = installation_id(db.conn()).unwrap().unwrap();
        db.write(|tx| initialize_installation(tx, "otro")).unwrap();
        assert_eq!(installation_id(db.conn()).unwrap().unwrap(), first);
        assert_eq!(device_tag(db.conn(), db.device_id()).unwrap(), "");
        let holder: String = db
            .conn()
            .query_row("SELECT holder_device FROM lease", [], |row| row.get(0))
            .unwrap();
        assert_eq!(holder, db.device_id());

        set_local(db.conn(), "theme", &"dark").unwrap();
        assert_eq!(
            get_local::<String>(db.conn(), "theme").unwrap().as_deref(),
            Some("dark")
        );
    }

    #[test]
    fn device_tags_are_new_letters_and_never_reused() {
        let mut db = Db::open_in_memory().unwrap();
        db.write(|tx| initialize_installation(tx, "PC de casa"))
            .unwrap();
        // Later devices get B, C, … (never A, P or R), then two letters.
        let tags: Vec<String> = db
            .write(|tx| {
                (0..25)
                    .map(|n| register_device(tx, &format!("device-{n}"), "Móvil"))
                    .collect()
            })
            .unwrap();
        assert_eq!(&tags[..3], ["B", "C", "D"]);
        assert!(!tags
            .iter()
            .any(|t| ["", "A", "P", "R"].contains(&t.as_str())));
        assert_eq!(&tags[22..], ["Z", "BB", "BC"]);
        let again = db
            .write(|tx| register_device(tx, "device-1", "otro nombre"))
            .unwrap();
        assert_eq!(again, "C");
        let me = db.device_id().to_owned();
        let first = db.write(|tx| register_device(tx, &me, "PC")).unwrap();
        assert_eq!(first, "");
    }

    #[test]
    fn reserved_tags_are_never_handed_out() {
        let mut db = Db::open_in_memory().unwrap();
        db.write(|tx| initialize_installation(tx, "PC de casa"))
            .unwrap();
        let reserved = db.write(|tx| reserve_device_tags(tx, 3)).unwrap();
        assert_eq!(reserved, ["B", "C", "D"]);
        assert_eq!(next_device_tag(db.conn(), "nuevo").unwrap(), "E");
        let tag = db
            .write(|tx| register_device(tx, "nuevo", "Tableta"))
            .unwrap();
        assert_eq!(tag, "E");
        assert_eq!(next_device_tag(db.conn(), "nuevo").unwrap(), "E");
        let registry = device_registry(db.conn()).unwrap();
        assert!(is_reserved("reserved:C") && !is_reserved("nuevo"));
        assert_eq!(registry["reserved:C"].tag, "C");
        assert_eq!(registry["reserved:C"].name, "");
    }
}
