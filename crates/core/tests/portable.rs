//! `.opendocx.json` document files: import never overwrites or renumbers an
//! issued invoice (task 5.12). All names, tax ids and amounts are invented.

use opendocx_core::db::Db;
use opendocx_core::documents;
use opendocx_core::error::Error;
use opendocx_core::model::{
    ClientInput, DocKind, DocStatus, Document, DocumentFilter, DocumentInput, Issuer, IvaMode,
    LineInput, Unit,
};
use opendocx_core::portable::{self, ClientLink, Outcome};
use opendocx_core::{clients, privacy, settings};

const TODAY: &str = "2026-03-10";

/// An installation with an issuer and, if `with_client`, one client.
fn setup(with_client: bool) -> (Db, Option<String>) {
    let mut db = Db::open_in_memory().unwrap();
    let client = db
        .write(|tx| {
            settings::initialize_installation(tx, "PC de pruebas")?;
            settings::set_issuer(
                tx,
                &Issuer {
                    legal_name: "Pladur Inventado".into(),
                    nif: "12345678Z".into(),
                    address: "Calle Falsa 1".into(),
                    postal_code: "28001".into(),
                    city: "Madrid".into(),
                    ..Issuer::default()
                },
            )?;
            if !with_client {
                return Ok(None);
            }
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
            Ok(Some(client.id))
        })
        .unwrap();
    (db, client)
}

fn input(client_id: &str) -> DocumentInput {
    DocumentInput {
        client_id: Some(client_id.to_owned()),
        issue_date: None,
        operation_date: None,
        due_date: None,
        iva_mode: IvaMode::General,
        irpf_bp: 1500,
        lines: vec![LineInput {
            catalogue_item_id: None,
            description: "Tabique de pladur".into(),
            quantity_milli: 12_500,
            unit: Unit::M2,
            unit_price_cents: 1550,
        }],
        notes: "Nota inventada".into(),
        rectification_reason: None,
        ready_to_issue: false,
    }
}

fn draft(db: &mut Db, kind: DocKind, client: &str) -> Document {
    db.write(|tx| {
        let doc = documents::create(tx, kind)?;
        documents::save(tx, &doc.id, &input(client))
    })
    .unwrap()
}

fn issued_invoice(db: &mut Db, client: &str) -> Document {
    let doc = draft(db, DocKind::Factura, client);
    db.write(|tx| documents::issue(tx, &doc.id, TODAY)).unwrap()
}

fn count(db: &Db) -> usize {
    let filter = DocumentFilter {
        include_archived: true,
        ..DocumentFilter::default()
    };
    documents::list(db.conn(), &filter).unwrap().len()
}

fn rule(result: Result<portable::DocumentImport, Error>) -> &'static str {
    match result {
        Err(Error::Rule(code)) => code,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn an_issued_invoice_is_never_overwritten_or_renumbered() {
    let (mut here, client) = setup(true);
    let invoice = issued_invoice(&mut here, client.as_deref().unwrap());
    let file = portable::export_document(here.conn(), &invoice.id).unwrap();
    let text = String::from_utf8(file.clone()).unwrap();
    assert!(text.contains("\"format\": \"opendocx-document\""));
    assert!(text.contains("\"version\": 1"));

    // Opened where it already is: nothing changes.
    let again = here
        .write(|tx| portable::import_document(tx, &file))
        .unwrap();
    assert_eq!(again.outcome, Outcome::AlreadyPresent);
    assert_eq!(again.id, invoice.id);
    assert_eq!(count(&here), 1);
    assert_eq!(documents::get(here.conn(), &invoice.id).unwrap(), invoice);

    // Opened in another installation: a draft with its data, without its number.
    let (mut other, other_client) = setup(true);
    let copy = other
        .write(|tx| portable::import_document(tx, &file))
        .unwrap();
    assert_eq!(copy.outcome, Outcome::CopiedAsDraft);
    assert_eq!(copy.number.as_deref(), Some("2026-001"));
    assert_eq!(copy.client, ClientLink::Linked, "same NIF, other id");
    assert_ne!(copy.id, invoice.id);
    let draft = documents::get(other.conn(), &copy.id).unwrap();
    assert_eq!(draft.status, DocStatus::Borrador);
    assert_eq!(
        (draft.number, draft.display_number, draft.issue_date),
        (None, None, None)
    );
    assert_eq!(draft.client_id, other_client);
    assert_eq!(draft.lines, invoice.lines);
    assert_eq!(draft.total_cents, invoice.total_cents);
    assert!(settings::installation_id(other.conn()).unwrap().is_some());
    // The same file again finds that draft instead of adding another one.
    let twice = other
        .write(|tx| portable::import_document(tx, &file))
        .unwrap();
    assert_eq!(
        (twice.outcome, twice.id.as_str()),
        (Outcome::AlreadyPresent, copy.id.as_str())
    );
    assert_eq!(count(&other), 1);
}

#[test]
fn files_edited_by_hand_or_from_a_newer_version_are_refused() {
    let (mut db, client) = setup(true);
    let invoice = issued_invoice(&mut db, client.as_deref().unwrap());
    let file = portable::export_document(db.conn(), &invoice.id).unwrap();
    let mut json: serde_json::Value = serde_json::from_slice(&file).unwrap();
    let (fresh, _) = setup(false);
    let mut fresh = fresh;
    let mut try_with = |edit: &dyn Fn(&mut serde_json::Value)| {
        let mut changed = json.clone();
        edit(&mut changed);
        let bytes = serde_json::to_vec(&changed).unwrap();
        rule(fresh.write(|tx| portable::import_document(tx, &bytes)))
    };
    assert_eq!(
        try_with(&|j| j["document"]["total_cents"] = 1.into()),
        "opendocx_file_damaged"
    );
    assert_eq!(
        try_with(&|j| j["document"]["lines"][0]["description"] = "Otra cosa".into()),
        "opendocx_file_damaged",
        "an issued invoice must match its content hash"
    );
    assert_eq!(
        try_with(&|j| j["version"] = 2.into()),
        "opendocx_file_too_new"
    );
    assert_eq!(
        try_with(&|j| j["format"] = "opendocx-template".into()),
        "opendocx_file_is_template"
    );
    assert_eq!(
        try_with(&|j| j["document"]["kind"] = "recibo".into()),
        "opendocx_file_invalid"
    );
    json["document"]["id"] = "../../x".into();
    let bytes = serde_json::to_vec(&json).unwrap();
    assert_eq!(
        rule(fresh.write(|tx| portable::import_document(tx, &bytes))),
        "opendocx_file_invalid"
    );
    assert_eq!(
        rule(fresh.write(|tx| portable::import_document(tx, b"no es json"))),
        "opendocx_file_invalid"
    );
    assert_eq!(count(&fresh), 0);
}

#[test]
fn drafts_keep_their_id_and_erased_clients_are_not_brought_back() {
    let (mut here, client) = setup(true);
    let client = client.unwrap();
    let quote = draft(&mut here, DocKind::Presupuesto, &client);
    let file = portable::export_document(here.conn(), &quote.id).unwrap();

    let (mut other, _) = setup(false);
    let added = other
        .write(|tx| portable::import_document(tx, &file))
        .unwrap();
    assert_eq!(
        (added.outcome, added.client, added.id.as_str()),
        (Outcome::Added, ClientLink::Added, quote.id.as_str())
    );
    let copy = documents::get(other.conn(), &added.id).unwrap();
    assert_eq!(copy.client.unwrap().nif, "B12345674");
    assert_eq!(copy.notes, "Nota inventada");
    assert_eq!(
        other
            .write(|tx| portable::import_document(tx, &file))
            .unwrap()
            .outcome,
        Outcome::AlreadyPresent
    );

    // Here the client is erased: the old file must not bring its data back.
    here.write(|tx| privacy::erase_client(tx, &client).map(|_| ()))
        .unwrap();
    let revived = here
        .write(|tx| portable::import_document(tx, &file))
        .unwrap();
    assert_eq!(revived.client, ClientLink::Erased);
    assert_ne!(revived.id, quote.id, "the id is taken: a new draft");
    let copy = documents::get(here.conn(), &revived.id).unwrap();
    assert_eq!((copy.client_id, copy.client), (None, None));
}

#[test]
fn a_corrective_invoice_needs_the_invoice_it_corrects() {
    let (mut here, client) = setup(true);
    let invoice = issued_invoice(&mut here, client.as_deref().unwrap());
    let corrective = here
        .write(|tx| {
            let doc = documents::rectify(tx, &invoice.id, "Error en la medición")?;
            documents::issue(tx, &doc.id, TODAY)
        })
        .unwrap();
    let file = portable::export_document(here.conn(), &corrective.id).unwrap();
    let (mut other, _) = setup(true);
    assert_eq!(
        rule(other.write(|tx| portable::import_document(tx, &file))),
        "rectified_invoice_missing"
    );
    let same = here
        .write(|tx| portable::import_document(tx, &file))
        .unwrap();
    assert_eq!(same.outcome, Outcome::AlreadyPresent);
}

#[test]
fn an_irpf_rate_not_offered_in_ajustes_becomes_the_default() {
    let (mut here, client) = setup(true);
    let quote = draft(&mut here, DocKind::Presupuesto, &client.unwrap());
    assert_eq!(quote.irpf_bp, 1500);
    let file = portable::export_document(here.conn(), &quote.id).unwrap();

    let (mut other, _) = setup(false);
    other
        .write(|tx| {
            let mut tax = settings::tax(tx)?;
            tax.irpf_options_bp = vec![0, 700];
            tax.irpf_default_bp = 700;
            settings::set_tax(tx, &tax).map(|_| ())
        })
        .unwrap();
    let added = other
        .write(|tx| portable::import_document(tx, &file))
        .unwrap();
    assert!(added.irpf_changed);
    assert_eq!(
        documents::get(other.conn(), &added.id).unwrap().irpf_bp,
        700
    );

    // A rate that Ajustes offers is kept as it is.
    let kept = setup(false)
        .0
        .write(|tx| portable::import_document(tx, &file));
    assert!(!kept.unwrap().irpf_changed);
}
