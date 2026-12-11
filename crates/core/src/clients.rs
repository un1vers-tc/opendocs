//! Client book and catalogue of usual jobs.

use crate::db::{new_id, WriteTx};
use crate::error::{Error, Result};
use crate::model::{CatalogueInput, CatalogueItem, Client, ClientInput, Unit};
use crate::money::MAX_AMOUNT;
use crate::settings::is_email;
use crate::validate::validate_tax_id;
use rusqlite::{Connection, OptionalExtension, Row};

const CLIENT_COLUMNS: &str =
    "id, name, nif, address, postal_code, city, province, country, email, phone, notes, erased_at";

fn text(row: &Row<'_>, index: usize) -> rusqlite::Result<String> {
    Ok(row.get::<_, Option<String>>(index)?.unwrap_or_default())
}

fn client_from_row(row: &Row<'_>) -> rusqlite::Result<Client> {
    Ok(Client {
        id: row.get(0)?,
        data: ClientInput {
            name: text(row, 1)?,
            nif: text(row, 2)?,
            address: text(row, 3)?,
            postal_code: text(row, 4)?,
            city: text(row, 5)?,
            province: text(row, 6)?,
            country: text(row, 7)?,
            email: text(row, 8)?,
            phone: text(row, 9)?,
            notes: text(row, 10)?,
        },
        erased_at: row.get(11)?,
    })
}

/// Clients in alphabetical order (erased and deleted clients are left out).
pub fn list_clients(conn: &Connection) -> Result<Vec<Client>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {CLIENT_COLUMNS} FROM clients WHERE deleted = 0 AND erased_at IS NULL
         ORDER BY name COLLATE NOCASE, id"
    ))?;
    let rows = statement.query_map([], client_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn get_client(conn: &Connection, id: &str) -> Result<Client> {
    conn.query_row(
        &format!("SELECT {CLIENT_COLUMNS} FROM clients WHERE id = ?1 AND deleted = 0"),
        [id],
        client_from_row,
    )
    .optional()?
    .ok_or(Error::NotFound("client"))
}

/// Creates (`id` = `None`) or updates a client. Spanish NIFs are checked and
/// normalized; identifiers of other countries are kept as typed.
pub fn save_client(tx: &WriteTx<'_>, id: Option<&str>, input: &ClientInput) -> Result<Client> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err(Error::Invalid {
            field: "name",
            code: "required",
        });
    }
    let country = match input.country.trim() {
        "" => "ES".to_owned(),
        other => other.to_uppercase(),
    };
    let mut nif = input.nif.trim().to_uppercase();
    if !nif.is_empty() && country == "ES" {
        nif = validate_tax_id(&nif)
            .map_err(|e| Error::Invalid {
                field: "nif",
                code: e.code(),
            })?
            .normalized;
    }
    let email = input.email.trim();
    if !email.is_empty() && !is_email(email) {
        return Err(Error::Invalid {
            field: "email",
            code: "format",
        });
    }
    let data = ClientInput {
        name: name.to_owned(),
        nif,
        address: input.address.trim().to_owned(),
        postal_code: input.postal_code.trim().to_owned(),
        city: input.city.trim().to_owned(),
        province: input.province.trim().to_owned(),
        country,
        email: email.to_owned(),
        phone: input.phone.trim().to_owned(),
        notes: input.notes.trim().to_owned(),
    };

    let id = match id {
        Some(id) => {
            if get_client(tx, id)?.erased_at.is_some() {
                return Err(Error::Rule("client_erased"));
            }
            id.to_owned()
        }
        None => new_id(),
    };
    let stamp = tx.stamp()?;
    tx.execute(
        "INSERT INTO clients (id, name, nif, address, postal_code, city, province, country, email,
                              phone, notes, hlc, local_seq, deleted)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 0)
         ON CONFLICT (id) DO UPDATE SET
           name = excluded.name, nif = excluded.nif, address = excluded.address,
           postal_code = excluded.postal_code, city = excluded.city, province = excluded.province,
           country = excluded.country, email = excluded.email, phone = excluded.phone,
           notes = excluded.notes, hlc = excluded.hlc, local_seq = excluded.local_seq",
        rusqlite::params![
            id,
            data.name,
            data.nif,
            data.address,
            data.postal_code,
            data.city,
            data.province,
            data.country,
            data.email,
            data.phone,
            data.notes,
            stamp.hlc,
            stamp.seq
        ],
    )?;
    Ok(Client {
        id,
        data,
        erased_at: None,
    })
}

/// Removes a client from the book and erases their personal data (GDPR
/// art. 17, see [`crate::privacy::erase_client`]): no hidden copy is left.
/// Issued invoices keep theirs, as the law requires.
pub fn delete_client(tx: &WriteTx<'_>, id: &str) -> Result<crate::privacy::ErasureReport> {
    get_client(tx, id)?;
    let report = crate::privacy::erase_client(tx, id)?;
    let stamp = tx.stamp()?;
    tx.execute(
        "UPDATE clients SET deleted = 1, hlc = ?2, local_seq = ?3 WHERE id = ?1",
        (id, &stamp.hlc, stamp.seq),
    )?;
    Ok(report)
}

fn item_from_row(row: &Row<'_>) -> rusqlite::Result<CatalogueItem> {
    Ok(CatalogueItem {
        id: row.get(0)?,
        data: CatalogueInput {
            description: row.get(1)?,
            unit: row.get::<_, Unit>(2)?,
            unit_price_cents: row.get(3)?,
            active: row.get(4)?,
        },
    })
}

/// Catalogue of usual jobs in alphabetical order.
pub fn list_catalogue(conn: &Connection) -> Result<Vec<CatalogueItem>> {
    let mut statement = conn.prepare(
        "SELECT id, description, unit, unit_price_cents, active FROM catalogue_items
         WHERE deleted = 0 ORDER BY description COLLATE NOCASE, id",
    )?;
    let rows = statement.query_map([], item_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Creates (`id` = `None`) or updates a catalogue item.
pub fn save_catalogue_item(
    tx: &WriteTx<'_>,
    id: Option<&str>,
    input: &CatalogueInput,
) -> Result<CatalogueItem> {
    let description = input.description.trim();
    if description.is_empty() {
        return Err(Error::Invalid {
            field: "description",
            code: "required",
        });
    }
    if !(0..=MAX_AMOUNT).contains(&input.unit_price_cents) {
        return Err(Error::Invalid {
            field: "unit_price",
            code: "amount_out_of_range",
        });
    }
    let id = id.map_or_else(new_id, str::to_owned);
    let stamp = tx.stamp()?;
    tx.execute(
        "INSERT INTO catalogue_items (id, description, unit, unit_price_cents, active, hlc, local_seq, deleted)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0)
         ON CONFLICT (id) DO UPDATE SET
           description = excluded.description, unit = excluded.unit,
           unit_price_cents = excluded.unit_price_cents, active = excluded.active,
           hlc = excluded.hlc, local_seq = excluded.local_seq, deleted = 0",
        rusqlite::params![
            id,
            description,
            input.unit,
            input.unit_price_cents,
            input.active,
            stamp.hlc,
            stamp.seq
        ],
    )?;
    Ok(CatalogueItem {
        id,
        data: CatalogueInput {
            description: description.to_owned(),
            ..input.clone()
        },
    })
}

pub fn delete_catalogue_item(tx: &WriteTx<'_>, id: &str) -> Result<()> {
    let stamp = tx.stamp()?;
    let changed = tx.execute(
        "UPDATE catalogue_items SET deleted = 1, hlc = ?2, local_seq = ?3 WHERE id = ?1 AND deleted = 0",
        (id, &stamp.hlc, stamp.seq),
    )?;
    if changed == 0 {
        return Err(Error::NotFound("catalogue_item"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    #[test]
    fn clients_are_validated_listed_and_deleted() {
        let mut db = Db::open_in_memory().unwrap();
        let input = ClientInput {
            name: " Zoila Ejemplo ".into(),
            nif: "x1234567l".into(),
            ..ClientInput::default()
        };
        let zoila = db.write(|tx| save_client(tx, None, &input)).unwrap();
        assert_eq!(zoila.data.name, "Zoila Ejemplo");
        assert_eq!(zoila.data.nif, "X1234567L");
        assert_eq!(zoila.data.country, "ES");

        let ana = ClientInput {
            name: "ana Inventada".into(),
            ..ClientInput::default()
        };
        db.write(|tx| save_client(tx, None, &ana)).unwrap();
        let names: Vec<String> = list_clients(db.conn())
            .unwrap()
            .into_iter()
            .map(|c| c.data.name)
            .collect();
        assert_eq!(names, ["ana Inventada", "Zoila Ejemplo"]);

        let bad = ClientInput {
            name: "Mal NIF".into(),
            nif: "12345678A".into(),
            ..ClientInput::default()
        };
        assert!(db.write(|tx| save_client(tx, None, &bad)).is_err());
        let foreign = ClientInput {
            name: "Cliente Francés".into(),
            nif: "fr12345678901".into(),
            country: "fr".into(),
            ..ClientInput::default()
        };
        let foreign = db.write(|tx| save_client(tx, None, &foreign)).unwrap();
        assert_eq!(
            (foreign.data.nif.as_str(), foreign.data.country.as_str()),
            ("FR12345678901", "FR")
        );

        let renamed = ClientInput {
            name: "Zoila Renombrada".into(),
            ..zoila.data.clone()
        };
        db.write(|tx| save_client(tx, Some(&zoila.id), &renamed))
            .unwrap();
        assert_eq!(
            get_client(db.conn(), &zoila.id).unwrap().data.name,
            "Zoila Renombrada"
        );

        db.write(|tx| delete_client(tx, &zoila.id)).unwrap();
        assert!(matches!(
            get_client(db.conn(), &zoila.id),
            Err(Error::NotFound(_))
        ));
        assert_eq!(list_clients(db.conn()).unwrap().len(), 2);
    }

    #[test]
    fn catalogue_items_are_saved_and_deleted() {
        let mut db = Db::open_in_memory().unwrap();
        let input = CatalogueInput {
            description: "Tabique pladur 15 mm".into(),
            unit: Unit::M2,
            unit_price_cents: 1850,
            active: true,
        };
        let item = db
            .write(|tx| save_catalogue_item(tx, None, &input))
            .unwrap();
        assert_eq!(list_catalogue(db.conn()).unwrap(), vec![item.clone()]);

        let negative = CatalogueInput {
            unit_price_cents: -1,
            ..input.clone()
        };
        assert!(db
            .write(|tx| save_catalogue_item(tx, None, &negative))
            .is_err());

        db.write(|tx| delete_catalogue_item(tx, &item.id)).unwrap();
        assert!(list_catalogue(db.conn()).unwrap().is_empty());
        assert!(db.write(|tx| delete_catalogue_item(tx, &item.id)).is_err());
    }
}
