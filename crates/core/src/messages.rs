//! Ready-made texts to send a document or to remind a client of an unpaid
//! invoice, and the addresses that open the e-mail program or WhatsApp with
//! them. opendocx sends nothing: the user reads the text, changes it and
//! presses send in the other program.

use crate::error::{Error, Result};
use crate::model::{DocKind, DocStatus, Document, PaymentStatus};
use crate::{clients, dates, money, settings};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

/// Longest text accepted: Windows cuts longer addresses.
pub const MAX_BODY_CHARS: usize = 1500;

/// Windows does not reliably open addresses longer than about 2,000 characters
/// (accents and spaces take several each): the text is copied by hand then.
pub const MAX_WINDOWS_LINK: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Purpose {
    /// «Te mando la factura…», with the PDF.
    Send,
    /// «…no me consta el pago».
    Reminder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Message {
    pub subject: String,
    pub body: String,
    /// The client's current e-mail and telephone ("" if unknown).
    pub email: String,
    pub phone: String,
}

fn article(kind: DocKind) -> &'static str {
    match kind {
        DocKind::Factura => "la factura",
        DocKind::Rectificativa => "la factura rectificativa",
        DocKind::Presupuesto => "el presupuesto",
        DocKind::Albaran => "el albarán",
    }
}

fn name(kind: DocKind) -> &'static str {
    match kind {
        DocKind::Factura => "Factura",
        DocKind::Rectificativa => "Factura rectificativa",
        DocKind::Presupuesto => "Presupuesto",
        DocKind::Albaran => "Albarán",
    }
}

/// `ES9121000418450200051332` → `ES91 2100 0418 4502 0005 1332`.
fn spaced_iban(iban: &str) -> String {
    let plain: Vec<char> = iban.chars().filter(|c| !c.is_whitespace()).collect();
    plain
        .chunks(4)
        .map(|group| group.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The text for document `id`. A reminder is only for an issued, unpaid invoice.
pub fn message(conn: &Connection, id: &str, purpose: Purpose, today: &str) -> Result<Message> {
    let doc = crate::documents::get(conn, id)?;
    if doc.status != DocStatus::Emitida {
        return Err(Error::Rule("message_needs_issued"));
    }
    if purpose == Purpose::Reminder
        && (doc.kind != DocKind::Factura || doc.payment_status != PaymentStatus::Pendiente)
    {
        return Err(Error::Rule("not_an_issued_invoice"));
    }
    let issuer = match &doc.issuer {
        Some(issuer) => Some(issuer.clone()),
        None => settings::issuer(conn)?,
    }
    .unwrap_or_default();
    // Only from the client book: an erased client has no address any more.
    let (email, phone) = match doc
        .client_id
        .as_deref()
        .map(|c| clients::get_client(conn, c))
    {
        Some(Ok(client)) if client.erased_at.is_none() => (client.data.email, client.data.phone),
        Some(Err(Error::NotFound(_))) | Some(Ok(_)) | None => Default::default(),
        Some(Err(other)) => return Err(other),
    };
    let number = doc.display_number.as_deref().unwrap_or_default();
    let subject = match purpose {
        Purpose::Send => format!("{} {number}", name(doc.kind)),
        Purpose::Reminder => format!("Recordatorio: factura {number}"),
    };
    Ok(Message {
        body: body(
            &doc,
            purpose,
            today,
            &issuer.iban,
            &issuer.legal_name,
            &issuer.phone,
        ),
        subject,
        email: email.trim().to_owned(),
        phone: phone.trim().to_owned(),
    })
}

fn body(
    doc: &Document,
    purpose: Purpose,
    today: &str,
    iban: &str,
    me: &str,
    my_phone: &str,
) -> String {
    let number = doc.display_number.as_deref().unwrap_or_default();
    let total = format!("{} €", money::format_cents(doc.total_cents));
    let date = dates::display(doc.issue_date.as_deref().unwrap_or_default());
    let what = article(doc.kind);
    let mut parts = vec!["Hola:".to_owned()];
    match purpose {
        Purpose::Send => parts.push(format!(
            "Te mando {what} {number}, del {date}, por un total de {total}."
        )),
        Purpose::Reminder => {
            let due = match doc.due_date.as_deref() {
                Some(due) if due < today => {
                    format!(" Venció el {} y no me consta el pago.", dates::display(due))
                }
                Some(due) => format!(" Vence el {}.", dates::display(due)),
                None => " No me consta el pago.".to_owned(),
            };
            parts.push(format!(
                "Te escribo por {what} {number}, del {date}, por un total de {total}.{due}"
            ));
        }
    }
    let to_pay = doc.kind == DocKind::Factura && doc.payment_status == PaymentStatus::Pendiente;
    if to_pay && !iban.trim().is_empty() {
        parts.push(format!(
            "Puedes pagarla por transferencia a esta cuenta: {}. Pon «Factura {number}» en el concepto.",
            spaced_iban(iban)
        ));
    }
    if purpose == Purpose::Reminder {
        parts.push("Si ya la has pagado, no hagas caso de este mensaje.".to_owned());
    }
    let sign = [me.trim(), my_phone.trim()]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    parts.push(format!("Gracias.\n{sign}").trim().to_owned());
    parts.join("\n\n")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Email,
    Whatsapp,
}

/// Percent-encodes everything but letters, digits and `-_.~`.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// A telephone as WhatsApp wants it: digits only, with the country code
/// (Spain's 34 when a nine-digit Spanish number has none). `None` if it is not one.
pub fn whatsapp_number(phone: &str) -> Option<String> {
    let trimmed = phone.trim();
    if trimmed
        .chars()
        .any(|c| !(c.is_ascii_digit() || " +-.()/".contains(c)))
    {
        return None;
    }
    let digits: String = trimmed.chars().filter(char::is_ascii_digit).collect();
    let digits = if trimmed.starts_with('+') {
        digits
    } else if let Some(rest) = digits.strip_prefix("00") {
        rest.to_owned()
    } else if digits.len() == 9 && digits.starts_with(['6', '7', '8', '9']) {
        format!("34{digits}")
    } else {
        digits
    };
    (10..=15).contains(&digits.len()).then_some(digits)
}

/// The address that opens the e-mail program or WhatsApp with this text. `to`
/// may be empty: the user then picks the person there.
pub fn link(channel: Channel, to: &str, subject: &str, body: &str) -> Result<String> {
    if body.trim().is_empty() || body.chars().count() > MAX_BODY_CHARS {
        return Err(Error::Invalid {
            field: "message",
            code: if body.trim().is_empty() {
                "required"
            } else {
                "too_long"
            },
        });
    }
    let to = to.trim();
    match channel {
        Channel::Email => {
            if !to.is_empty() && !settings::is_email(to) {
                return Err(Error::Invalid {
                    field: "email",
                    code: "format",
                });
            }
            Ok(format!(
                "mailto:{}?subject={}&body={}",
                encode(to).replace("%40", "@"),
                encode(subject),
                encode(&body.replace('\n', "\r\n"))
            ))
        }
        Channel::Whatsapp => {
            let number = if to.is_empty() {
                String::new()
            } else {
                whatsapp_number(to).ok_or(Error::Invalid {
                    field: "phone",
                    code: "format",
                })?
            };
            Ok(format!("https://wa.me/{number}?text={}", encode(body)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telephones_get_the_spanish_prefix_only_when_they_need_it() {
        for (typed, wanted) in [
            ("600 12 34 56", Some("34600123456")),
            ("+34 600-123-456", Some("34600123456")),
            ("0034600123456", Some("34600123456")),
            ("+33 6 12 34 56 78", Some("33612345678")),
            ("912345678", Some("34912345678")),
            ("12345", None),
            ("llamar tarde", None),
            ("", None),
        ] {
            assert_eq!(whatsapp_number(typed).as_deref(), wanted, "{typed}");
        }
    }

    #[test]
    fn links_carry_the_text_and_cannot_be_broken_out_of() {
        let mail = link(
            Channel::Email,
            "ana@ejemplo.test",
            "Factura 2026-001",
            "Hola & adiós\n¿Sí?",
        )
        .unwrap();
        assert_eq!(
            mail,
            "mailto:ana@ejemplo.test?subject=Factura%202026-001&body=Hola%20%26%20adi%C3%B3s%0D%0A%C2%BFS%C3%AD%3F"
        );
        assert!(link(Channel::Email, "ana@ejemplo.test?bcc=otro@x.test", "a", "b").is_err());
        assert_eq!(
            link(Channel::Whatsapp, "", "", "Hola").unwrap(),
            "https://wa.me/?text=Hola"
        );
        assert!(link(Channel::Whatsapp, "no", "", "Hola").is_err());
        assert!(link(Channel::Whatsapp, "", "", " ").is_err());
        assert!(link(Channel::Whatsapp, "", "", &"a".repeat(MAX_BODY_CHARS + 1)).is_err());
    }

    #[test]
    fn the_iban_is_easy_to_read() {
        assert_eq!(
            spaced_iban("ES9121000418450200051332"),
            "ES91 2100 0418 4502 0005 1332"
        );
    }
}
