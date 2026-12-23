//! Numbering, issuing and immutability of invoices (RD 1619/2012 rules that
//! the app enforces). All names, tax ids and amounts are invented.

use opendocx_core::db::{Db, WriteTx};
use opendocx_core::documents::{self, IssueHook};
use opendocx_core::error::{Error, Result};
use opendocx_core::messages::{self, Purpose};
use opendocx_core::model::{
    ClientInput, DocKind, DocStatus, Document, DocumentFilter, DocumentInput, Issuer, IvaMode,
    LineInput, PaymentStatus, Unit,
};
use opendocx_core::{billing, clients, numbering, settings};

const TODAY: &str = "2026-03-10";

/// A database with the installation created, an issuer and one client.
fn setup() -> (Db, String) {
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
            clients::save_client(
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
            )
        })
        .unwrap();
    (db, client.id)
}

fn line(description: &str, quantity_milli: i64, unit_price_cents: i64) -> LineInput {
    LineInput {
        catalogue_item_id: None,
        description: description.into(),
        quantity_milli,
        unit: Unit::M2,
        unit_price_cents,
    }
}

/// 12,5 m² × 15,50 € + 1 × 47,50 € = 241,25 € base.
fn input(client_id: &str) -> DocumentInput {
    DocumentInput {
        client_id: Some(client_id.to_owned()),
        issue_date: None,
        operation_date: None,
        due_date: None,
        iva_mode: IvaMode::General,
        irpf_bp: 1500,
        lines: vec![
            line("Tabique de pladur", 12_500, 1550),
            line("Remates", 1_000, 4750),
        ],
        notes: String::new(),
        rectification_reason: None,
        ready_to_issue: false,
    }
}

fn draft(db: &mut Db, kind: DocKind, input: &DocumentInput) -> Document {
    db.write(|tx| {
        let doc = documents::create(tx, kind)?;
        documents::save(tx, &doc.id, input)
    })
    .unwrap()
}

fn issue(db: &mut Db, id: &str, today: &str) -> Result<Document> {
    db.write(|tx| documents::issue(tx, id, today))
}

fn issued(db: &mut Db, kind: DocKind, input: &DocumentInput, today: &str) -> Document {
    let doc = draft(db, kind, input);
    issue(db, &doc.id, today).unwrap()
}

fn number(doc: &Document) -> &str {
    doc.display_number.as_deref().unwrap()
}

fn invalid(result: Result<Document>) -> (&'static str, &'static str) {
    match result {
        Err(Error::Invalid { field, code }) => (field, code),
        other => panic!("expected a validation error, got {other:?}"),
    }
}

#[test]
fn invoices_are_correlative_and_frozen_with_their_totals() {
    let (mut db, client) = setup();
    let preview = draft(&mut db, DocKind::Factura, &input(&client));
    assert_eq!(
        documents::preview_number(db.conn(), &preview, TODAY).unwrap(),
        Some("2026-001".to_owned())
    );
    db.write(|tx| documents::delete(tx, &preview.id)).unwrap();
    let first = issued(&mut db, DocKind::Factura, &input(&client), TODAY);
    let second = issued(&mut db, DocKind::Factura, &input(&client), TODAY);
    let third = issued(&mut db, DocKind::Factura, &input(&client), "2026-03-11");
    assert_eq!(number(&first), "2026-001");
    assert_eq!(number(&second), "2026-002");
    assert_eq!(number(&third), "2026-003");

    assert_eq!(first.status, DocStatus::Emitida);
    assert_eq!(first.issue_date.as_deref(), Some(TODAY));
    assert_eq!(
        (
            first.base_cents,
            first.iva_cents,
            first.irpf_cents,
            first.total_cents
        ),
        (24125, 5066, 3619, 25572)
    );
    assert_eq!(first.iva_bp, 2100);
    assert_eq!(first.issuer.as_ref().unwrap().nif, "12345678Z");
    assert_eq!(first.client.as_ref().unwrap().nif, "B12345674");
    assert_eq!(first.content_hash.as_ref().unwrap().len(), 64);
    assert_ne!(first.content_hash, second.content_hash);
}

#[test]
fn a_new_year_starts_a_new_count() {
    let (mut db, client) = setup();
    issued(&mut db, DocKind::Factura, &input(&client), "2026-12-30");
    let next = issued(&mut db, DocKind::Factura, &input(&client), "2027-01-02");
    assert_eq!(number(&next), "2027-001");
}

#[test]
fn issue_dates_keep_the_order_of_the_numbers() {
    let (mut db, client) = setup();
    issued(&mut db, DocKind::Factura, &input(&client), TODAY);

    let mut earlier = input(&client);
    earlier.issue_date = Some("2026-03-05".into());
    let doc = draft(&mut db, DocKind::Factura, &earlier);
    assert_eq!(
        invalid(issue(&mut db, &doc.id, "2026-03-12")),
        ("issue_date", "before_last_issue")
    );

    let mut future = input(&client);
    future.issue_date = Some("2026-03-20".into());
    let doc = draft(&mut db, DocKind::Factura, &future);
    assert_eq!(
        invalid(issue(&mut db, &doc.id, "2026-03-12")),
        ("issue_date", "future_date")
    );

    // Neither failed attempt used a number.
    let next = issued(&mut db, DocKind::Factura, &input(&client), "2026-03-12");
    assert_eq!(number(&next), "2026-002");
}

#[test]
fn a_failed_issue_does_not_use_a_number() {
    struct Fails;
    impl IssueHook for Fails {
        fn on_issue(&self, _tx: &WriteTx<'_>, _document: &Document) -> Result<()> {
            Err(Error::Rule("hook_failed"))
        }
    }
    let (mut db, client) = setup();
    let doc = draft(&mut db, DocKind::Factura, &input(&client));
    let failed = db.write(|tx| documents::issue_with_hook(tx, &doc.id, TODAY, &Fails));
    assert!(matches!(failed, Err(Error::Rule("hook_failed"))));
    assert_eq!(
        documents::get(db.conn(), &doc.id).unwrap().status,
        DocStatus::Borrador
    );
    assert_eq!(number(&issue(&mut db, &doc.id, TODAY).unwrap()), "2026-001");
}

#[test]
fn mandatory_fields_are_required_to_issue() {
    let (mut db, client) = setup();

    let mut no_client = input(&client);
    no_client.client_id = None;
    let doc = draft(&mut db, DocKind::Factura, &no_client);
    assert_eq!(
        invalid(issue(&mut db, &doc.id, TODAY)),
        ("client", "required")
    );

    let mut no_lines = input(&client);
    no_lines.lines.clear();
    let doc = draft(&mut db, DocKind::Factura, &no_lines);
    assert_eq!(
        invalid(issue(&mut db, &doc.id, TODAY)),
        ("lines", "required")
    );

    let mut blank_line = input(&client);
    blank_line.lines[0].description = "  ".into();
    let doc = draft(&mut db, DocKind::Factura, &blank_line);
    assert_eq!(
        invalid(issue(&mut db, &doc.id, TODAY)),
        ("lines", "description_required")
    );

    // An invoice needs the client's NIF and address; a quote does not.
    let anonymous = db
        .write(|tx| {
            clients::save_client(
                tx,
                None,
                &ClientInput {
                    name: "Vecina Inventada".into(),
                    ..ClientInput::default()
                },
            )
        })
        .unwrap();
    let doc = draft(&mut db, DocKind::Factura, &input(&anonymous.id));
    assert_eq!(
        invalid(issue(&mut db, &doc.id, TODAY)),
        ("client_nif", "required")
    );
    let problems = documents::issue_problems(db.conn(), &doc, TODAY).unwrap();
    let fields: Vec<&str> = problems.iter().map(|p| p.field).collect();
    assert_eq!(fields, ["client_nif", "client_address"]);
    let quote = issued(&mut db, DocKind::Presupuesto, &input(&anonymous.id), TODAY);
    assert_eq!(number(&quote), "P-2026-001");

    // Without issuer details nothing can be issued.
    let mut empty = Db::open_in_memory().unwrap();
    empty
        .write(|tx| settings::initialize_installation(tx, "PC"))
        .unwrap();
    let doc = draft(&mut empty, DocKind::Presupuesto, &no_client);
    assert_eq!(
        invalid(issue(&mut empty, &doc.id, TODAY)),
        ("issuer", "required")
    );
}

#[test]
fn a_series_started_outside_opendocx_continues_without_repeats() {
    let (mut db, client) = setup();
    let device = db.device_id().to_owned();
    let starts = numbering::series_starts(db.conn(), &device, 2026).unwrap();
    assert_eq!(starts[0].next, "2026-001");
    assert!(starts[0].can_set);

    let start = |db: &mut Db, kind, last, date: &str| {
        db.write(|tx| numbering::set_series_start(tx, kind, last, date, TODAY))
    };
    assert!(matches!(
        start(&mut db, DocKind::Factura, 0, "2026-03-01"),
        Err(Error::Invalid {
            field: "last_number",
            ..
        })
    ));
    assert!(matches!(
        start(&mut db, DocKind::Factura, 45, "2026-03-11"),
        Err(Error::Invalid {
            code: "future_date",
            ..
        })
    ));
    assert!(matches!(
        start(&mut db, DocKind::Presupuesto, 45, "2026-03-01"),
        Err(Error::Rule("not_fiscal"))
    ));
    // A typo can be corrected upwards, never downwards.
    start(&mut db, DocKind::Factura, 40, "2026-03-01").unwrap();
    assert!(matches!(
        start(&mut db, DocKind::Factura, 39, "2026-03-01"),
        Err(Error::Invalid {
            code: "below_current",
            ..
        })
    ));
    let next = start(&mut db, DocKind::Factura, 45, "2026-03-05").unwrap();
    assert_eq!(next.next, "2026-046");
    start(&mut db, DocKind::Rectificativa, 2, "2026-02-01").unwrap();

    // The date order holds against the last outside invoice.
    let doc = draft(&mut db, DocKind::Factura, &input(&client));
    assert_eq!(
        invalid(issue(&mut db, &doc.id, "2026-03-04")),
        ("issue_date", "before_last_issue")
    );
    let invoice = issue(&mut db, &doc.id, TODAY).unwrap();
    assert_eq!(number(&invoice), "2026-046");
    let corrective = db
        .write(|tx| {
            let draft = documents::rectify(tx, &invoice.id, "Error en el precio")?;
            documents::issue(tx, &draft.id, TODAY)
        })
        .unwrap();
    assert_eq!(number(&corrective), "R-2026-003");

    // Once something is issued the start can no longer be set.
    assert!(matches!(
        start(&mut db, DocKind::Factura, 60, "2026-03-05"),
        Err(Error::Rule("series_already_started"))
    ));
    let starts = numbering::series_starts(db.conn(), &device, 2026).unwrap();
    assert!(!starts[0].can_set);
    assert_eq!(starts[0].next, "2026-047");
    let audited: i64 = db
        .conn()
        .query_row(
            "SELECT count(*) FROM audit_log WHERE action = 'series_start'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(audited, 3);
}

#[test]
fn the_footer_is_frozen_when_issued() {
    let (mut db, client) = setup();
    let mut invoice_settings = settings::invoice(db.conn()).unwrap();
    invoice_settings.footer_note = "Inscrita en el Registro Mercantil de Ejemplo".into();
    invoice_settings.payment_terms_days = Some(30);
    db.write(|tx| settings::set_invoice(tx, &invoice_settings))
        .unwrap();
    let doc = draft(&mut db, DocKind::Factura, &input(&client));
    assert_eq!(doc.footer_text, None);
    let invoice = issue(&mut db, &doc.id, TODAY).unwrap();
    // The payment term proposes the due date when none was typed.
    assert_eq!(invoice.due_date.as_deref(), Some("2026-04-09"));
    assert_eq!(
        invoice.footer_text.as_deref(),
        Some("Inscrita en el Registro Mercantil de Ejemplo")
    );

    invoice_settings.footer_note = "Otro pie".into();
    db.write(|tx| settings::set_invoice(tx, &invoice_settings))
        .unwrap();
    assert_eq!(documents::get(db.conn(), &invoice.id).unwrap(), invoice);
    let edit = db.conn().execute(
        "UPDATE documents SET footer_text = 'x' WHERE id = ?1",
        [&invoice.id],
    );
    assert!(edit.is_err());
}

#[test]
fn a_spanish_client_needs_postal_code_and_town() {
    let (mut db, _) = setup();
    let partial = db
        .write(|tx| {
            clients::save_client(
                tx,
                None,
                &ClientInput {
                    name: "Obras Inventadas SL".into(),
                    nif: "B12345674".into(),
                    address: "Calle Imaginaria 3".into(),
                    ..ClientInput::default()
                },
            )
        })
        .unwrap();
    let doc = draft(&mut db, DocKind::Factura, &input(&partial.id));
    assert_eq!(
        invalid(issue(&mut db, &doc.id, TODAY)),
        ("client_address", "incomplete")
    );

    // Completing the client is enough: the draft does not need saving again.
    db.write(|tx| {
        clients::save_client(
            tx,
            Some(&partial.id),
            &ClientInput {
                name: "Obras Inventadas SL".into(),
                nif: "B12345674".into(),
                address: "Calle Imaginaria 3".into(),
                postal_code: "28002".into(),
                city: "Madrid".into(),
                ..ClientInput::default()
            },
        )
    })
    .unwrap();
    assert!(documents::problems_now(db.conn(), &doc.id, TODAY)
        .unwrap()
        .is_empty());
}

#[test]
fn an_invoice_cannot_have_a_negative_total() {
    let (mut db, client) = setup();
    let mut refund = input(&client);
    refund.lines.push(line("Devolución", 1_000, -100_000));
    let doc = draft(&mut db, DocKind::Factura, &refund);
    assert!(doc.total_cents < 0);
    assert_eq!(
        invalid(issue(&mut db, &doc.id, TODAY)),
        ("lines", "negative_total")
    );

    // A discount line is fine while the total stays positive.
    let mut discount = input(&client);
    discount.lines.push(line("Descuento", 1_000, -1_000));
    let doc = draft(&mut db, DocKind::Factura, &discount);
    assert!(issue(&mut db, &doc.id, TODAY).is_ok());
}

#[test]
fn issued_invoices_cannot_be_edited_or_deleted() {
    let (mut db, client) = setup();
    let invoice = issued(&mut db, DocKind::Factura, &input(&client), TODAY);

    let edit = db.write(|tx| documents::save(tx, &invoice.id, &input(&client)));
    assert!(matches!(edit, Err(Error::Immutable)));
    let delete = db.write(|tx| documents::delete(tx, &invoice.id));
    assert!(matches!(delete, Err(Error::Immutable)));
    let again = issue(&mut db, &invoice.id, TODAY);
    assert!(matches!(again, Err(Error::Rule("already_issued"))));

    // The database refuses it too, whatever the code above does.
    for sql in [
        "UPDATE documents SET total_cents = 1 WHERE id = ?1",
        "UPDATE documents SET lines_json = '[]' WHERE id = ?1",
        "UPDATE documents SET client_snapshot_json = '{}' WHERE id = ?1",
        "UPDATE documents SET issue_date = '2026-01-01' WHERE id = ?1",
        "UPDATE documents SET deleted = 1 WHERE id = ?1",
    ] {
        let error: Error = db.conn().execute(sql, [&invoice.id]).unwrap_err().into();
        assert!(matches!(error, Error::Immutable), "{sql}: {error:?}");
    }
    // Taking the number away, changing it or removing the row is refused as well.
    for sql in [
        "UPDATE documents SET status = 'borrador' WHERE id = ?1",
        "UPDATE documents SET number = 9 WHERE id = ?1",
        "DELETE FROM documents WHERE id = ?1",
    ] {
        let error: Error = db.conn().execute(sql, [&invoice.id]).unwrap_err().into();
        assert!(
            matches!(error, Error::Immutable | Error::Rule(_)),
            "{sql}: {error:?}"
        );
    }
    assert_eq!(documents::get(db.conn(), &invoice.id).unwrap(), invoice);

    // Payment and archive are the only changes allowed.
    let paid = db
        .write(|tx| {
            documents::set_payment(tx, &invoice.id, PaymentStatus::Pagada, Some("2026-03-20"))
        })
        .unwrap();
    assert_eq!(paid.payment_status, PaymentStatus::Pagada);
    assert_eq!(paid.paid_at.as_deref(), Some("2026-03-20"));
    let archived = db
        .write(|tx| documents::set_archived(tx, &invoice.id, true))
        .unwrap();
    assert!(archived.archived);
    assert_eq!(archived.content_hash, invoice.content_hash);

    let visible = documents::list(db.conn(), &DocumentFilter::default()).unwrap();
    assert!(visible.is_empty());
    let all = documents::list(
        db.conn(),
        &DocumentFilter {
            include_archived: true,
            ..DocumentFilter::default()
        },
    )
    .unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].client_name, "Reformas Ejemplo SL");
}

#[test]
fn numbers_and_counters_are_guarded_by_the_database() {
    let (mut db, client) = setup();
    let invoice = issued(&mut db, DocKind::Factura, &input(&client), TODAY);
    let other = draft(&mut db, DocKind::Factura, &input(&client));

    // A second document can never take the same number.
    let duplicate = db.conn().execute(
        "UPDATE documents SET series_code = 'F', year = 2026, number = 1 WHERE id = ?1",
        [&other.id],
    );
    assert!(duplicate.is_err());

    // Counters only move forward and are never removed.
    assert!(db
        .conn()
        .execute("UPDATE series_counters SET last_number = 0", [])
        .is_err());
    assert!(db
        .conn()
        .execute("DELETE FROM series_counters", [])
        .is_err());

    // The audit log is append-only.
    let entries: i64 = db
        .conn()
        .query_row(
            "SELECT count(*) FROM audit_log WHERE action = 'issue' AND entity_id = ?1",
            [&invoice.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(entries, 1);
    assert!(db.conn().execute("DELETE FROM audit_log", []).is_err());

    // INSERT OR REPLACE cannot get around the triggers either.
    let replace_same = db.conn().execute(
        "INSERT OR REPLACE INTO documents SELECT * FROM documents WHERE id = ?1",
        [&invoice.id],
    );
    assert!(replace_same.is_err());
    let replace_number = db.conn().execute_batch(&format!(
        "CREATE TEMP TABLE copy AS SELECT * FROM documents WHERE id = '{}';
         UPDATE copy SET id = 'other-id';
         INSERT OR REPLACE INTO documents SELECT * FROM copy;",
        invoice.id
    ));
    assert!(replace_number.is_err());
    assert!(db
        .conn()
        .execute(
            "INSERT OR REPLACE INTO audit_log SELECT * FROM audit_log LIMIT 1",
            []
        )
        .is_err());
    assert_eq!(documents::get(db.conn(), &invoice.id).unwrap(), invoice);
    assert!(db
        .conn()
        .execute("UPDATE audit_log SET action = 'x'", [])
        .is_err());
}

#[test]
fn only_the_holder_of_the_numbering_issues_invoices() {
    let (mut db, client) = setup();
    db.write(|tx| {
        tx.execute("UPDATE lease SET holder_device = 'otro-dispositivo'", [])?;
        Ok(())
    })
    .unwrap();

    let doc = draft(&mut db, DocKind::Factura, &input(&client));
    assert_eq!(
        documents::preview_number(db.conn(), &doc, TODAY).unwrap(),
        None
    );
    match issue(&mut db, &doc.id, TODAY) {
        Err(Error::LeaseNotHeld { holder }) => assert_eq!(holder, "otro-dispositivo"),
        other => panic!("expected LeaseNotHeld, got {other:?}"),
    }
    assert_eq!(
        documents::get(db.conn(), &doc.id).unwrap().status,
        DocStatus::Borrador
    );

    // Quotes and delivery notes have their own counter on every device.
    let quote = issued(&mut db, DocKind::Presupuesto, &input(&client), TODAY);
    let note = issued(&mut db, DocKind::Albaran, &input(&client), TODAY);
    assert_eq!(number(&quote), "P-2026-001");
    assert_eq!(number(&note), "A-2026-001");
}

#[test]
fn a_forced_recovery_continues_in_a_new_series() {
    let (mut db, client) = setup();
    let before = issued(&mut db, DocKind::Factura, &input(&client), TODAY);
    db.write(|tx| {
        tx.execute(
            "UPDATE lease SET series_suffix = 'B', epoch = epoch + 1",
            [],
        )?;
        Ok(())
    })
    .unwrap();

    let after = issued(&mut db, DocKind::Factura, &input(&client), TODAY);
    assert_eq!(number(&after), "B-2026-001");
    let corrective = db
        .write(|tx| {
            let draft = documents::rectify(tx, &before.id, "Error en el precio")?;
            documents::issue(tx, &draft.id, TODAY)
        })
        .unwrap();
    assert_eq!(number(&corrective), "RB-2026-001");
}

#[test]
fn corrective_invoices_have_their_own_series_and_name_the_original() {
    let (mut db, client) = setup();
    let original = issued(&mut db, DocKind::Factura, &input(&client), TODAY);

    let no_reason = db.write(|tx| documents::rectify(tx, &original.id, "  "));
    assert!(matches!(
        no_reason,
        Err(Error::Invalid {
            field: "rectification_reason",
            ..
        })
    ));
    let from_scratch = db.write(|tx| documents::create(tx, DocKind::Rectificativa));
    assert!(matches!(from_scratch, Err(Error::Rule(_))));

    let draft = db
        .write(|tx| documents::rectify(tx, &original.id, "Factura emitida por error"))
        .unwrap();
    assert_eq!(draft.kind, DocKind::Rectificativa);
    assert_eq!(draft.total_cents, -original.total_cents);
    assert_eq!(draft.client, original.client);

    // It cannot be dated before the invoice it corrects.
    assert_eq!(
        invalid(issue(&mut db, &draft.id, "2026-03-09")),
        ("issue_date", "before_original")
    );

    let corrective = issue(&mut db, &draft.id, "2026-03-15").unwrap();
    assert_eq!(number(&corrective), "R-2026-001");
    assert_eq!(
        corrective.rectifies_id.as_deref(),
        Some(original.id.as_str())
    );
    assert_eq!(
        (
            corrective.base_cents,
            corrective.iva_cents,
            corrective.irpf_cents,
            corrective.total_cents
        ),
        (-24125, -5066, -3619, -25572)
    );
    assert_eq!(
        corrective.legal_text,
        "Rectifica la factura 2026-001 de fecha 10/03/2026. Motivo: Factura emitida por error"
    );

    // The invoice count is not affected, and the original stays as it was.
    let next = issued(&mut db, DocKind::Factura, &input(&client), "2026-03-15");
    assert_eq!(number(&next), "2026-002");
    // ...apart from naming its rectificativa.
    let reread = documents::get(db.conn(), &original.id).unwrap();
    assert_eq!(reread.rectified_by.as_deref(), Some("R-2026-001"));
    assert_eq!(
        Document {
            rectified_by: None,
            ..reread
        },
        original
    );

    let list = documents::list(
        db.conn(),
        &DocumentFilter {
            kind: Some(DocKind::Factura),
            ..DocumentFilter::default()
        },
    )
    .unwrap();
    let row = list.iter().find(|row| row.id == original.id).unwrap();
    assert_eq!(row.rectified_by.as_deref(), Some("R-2026-001"));

    // A corrective invoice is itself immutable and cannot be corrected again.
    let edit = db.write(|tx| documents::save(tx, &corrective.id, &input(&client)));
    assert!(matches!(edit, Err(Error::Immutable)));
    let chained = db.write(|tx| documents::rectify(tx, &corrective.id, "Otra vez"));
    assert!(matches!(chained, Err(Error::Rule(_))));
}

#[test]
fn reverse_charge_and_reduced_vat_use_their_rate_and_wording() {
    let (mut db, client) = setup();

    let mut reverse = input(&client);
    reverse.iva_mode = IvaMode::Isp;
    reverse.irpf_bp = 0;
    let invoice = issued(&mut db, DocKind::Factura, &reverse, TODAY);
    assert_eq!((invoice.iva_bp, invoice.iva_cents), (0, 0));
    assert_eq!(invoice.total_cents, 24125);
    assert!(invoice.legal_text.contains("Inversión del sujeto pasivo"));

    let mut reduced = input(&client);
    reduced.iva_mode = IvaMode::Reducido;
    reduced.irpf_bp = 0;
    let invoice = issued(&mut db, DocKind::Factura, &reduced, TODAY);
    assert_eq!((invoice.iva_bp, invoice.iva_cents), (1000, 2413));
    assert_eq!(invoice.total_cents, 26538);
    assert!(!invoice.legal_text.contains("Inversión"));
}

#[test]
fn quotes_stay_editable_and_become_invoices() {
    let (mut db, client) = setup();
    let quote = issued(&mut db, DocKind::Presupuesto, &input(&client), TODAY);
    assert_eq!(number(&quote), "P-2026-001");
    assert_eq!(quote.content_hash, None);

    // A finalised quote can still be changed; it keeps its number.
    let mut changed = input(&client);
    changed.issue_date = Some(TODAY.into());
    changed.lines.push(line("Pintura", 2_000, 1000));
    let edited = db
        .write(|tx| documents::save(tx, &quote.id, &changed))
        .unwrap();
    assert_eq!(number(&edited), "P-2026-001");
    assert_eq!(edited.status, DocStatus::Emitida);
    assert_eq!(edited.base_cents, 26125);
    changed.issue_date = Some("2027-01-05".into());
    let other_year = db.write(|tx| documents::save(tx, &quote.id, &changed));
    assert_eq!(invalid(other_year), ("issue_date", "wrong_year"));

    let invoice_draft = db
        .write(|tx| documents::duplicate(tx, &quote.id, Some(DocKind::Factura)))
        .unwrap();
    assert_eq!(invoice_draft.kind, DocKind::Factura);
    assert_eq!(invoice_draft.status, DocStatus::Borrador);
    assert_eq!(invoice_draft.source_id.as_deref(), Some(quote.id.as_str()));
    assert_eq!(invoice_draft.display_number, None);
    assert_eq!(invoice_draft.base_cents, 26125);
    let invoice = issue(&mut db, &invoice_draft.id, TODAY).unwrap();
    assert_eq!(number(&invoice), "2026-001");

    // Drafts and quotes can be deleted; they leave the list.
    let throwaway = draft(&mut db, DocKind::Factura, &input(&client));
    db.write(|tx| documents::delete(tx, &throwaway.id)).unwrap();
    db.write(|tx| documents::delete(tx, &quote.id)).unwrap();
    let left = documents::list(db.conn(), &DocumentFilter::default()).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, invoice.id);
}

#[test]
fn an_invoice_keeps_the_client_data_it_was_issued_with() {
    let (mut db, client) = setup();
    let invoice = issued(&mut db, DocKind::Factura, &input(&client), TODAY);
    db.write(|tx| {
        clients::save_client(
            tx,
            Some(&client),
            &ClientInput {
                name: "Reformas Ejemplo y Asociados SL".into(),
                nif: "B12345674".into(),
                address: "Plaza Nueva 3".into(),
                postal_code: "28003".into(),
                city: "Madrid".into(),
                ..ClientInput::default()
            },
        )
    })
    .unwrap();
    let stored = documents::get(db.conn(), &invoice.id).unwrap();
    assert_eq!(stored.client.unwrap().name, "Reformas Ejemplo SL");
    let next = issued(&mut db, DocKind::Factura, &input(&client), TODAY);
    assert_eq!(next.client.unwrap().address, "Plaza Nueva 3");
}

#[test]
fn payment_date_cannot_be_before_the_issue_date() {
    let (mut db, client) = setup();
    let invoice = issued(&mut db, DocKind::Factura, &input(&client), TODAY);
    let early = db.write(|tx| {
        documents::set_payment(tx, &invoice.id, PaymentStatus::Pagada, Some("2026-03-09"))
    });
    assert_eq!(invalid(early), ("paid_at", "before_issue_date"));
    let same_day = db
        .write(|tx| documents::set_payment(tx, &invoice.id, PaymentStatus::Pagada, Some(TODAY)))
        .unwrap();
    assert_eq!(same_day.paid_at.as_deref(), Some(TODAY));
    let future = db.write(|tx| {
        documents::set_payment_on(
            tx,
            &invoice.id,
            PaymentStatus::Pagada,
            Some("2026-03-11"),
            TODAY,
        )
    });
    assert_eq!(invalid(future), ("paid_at", "after_today"));
}

#[test]
fn erasing_a_client_keeps_issued_invoices_and_clears_the_rest() {
    let (mut db, client) = setup();
    let invoice = issued(&mut db, DocKind::Factura, &input(&client), TODAY);
    let quote = issued(&mut db, DocKind::Presupuesto, &input(&client), TODAY);
    let draft_doc = draft(&mut db, DocKind::Factura, &input(&client));
    assert!(draft_doc.client.is_some());
    // A draft deleted earlier still holds a copy until the erasure.
    let deleted_draft = draft(&mut db, DocKind::Factura, &input(&client));
    db.write(|tx| documents::delete(tx, &deleted_draft.id))
        .unwrap();

    // A pending rectificativa of the issued invoice.
    let corrective = db
        .write(|tx| documents::rectify(tx, &invoice.id, "Precio mal puesto"))
        .unwrap();

    let report = db
        .write(|tx| opendocx_core::privacy::erase_client(tx, &client))
        .unwrap();
    assert_eq!((report.documents_cleared, report.invoices_kept), (3, 1));
    // The rectificativa keeps the client data and can still be issued.
    let kept = documents::get(db.conn(), &corrective.id).unwrap();
    assert_eq!(kept.client, corrective.client);
    let issued_corrective = db
        .write(|tx| documents::issue(tx, &corrective.id, TODAY))
        .unwrap();
    assert_eq!(issued_corrective.client, corrective.client);
    let leftover: Option<String> = db
        .conn()
        .query_row(
            "SELECT client_snapshot_json FROM documents WHERE id = ?1",
            [&deleted_draft.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(leftover, None);

    // The client row is anonymised and hidden.
    let row = clients::get_client(db.conn(), &client).unwrap();
    assert_eq!(row.data.name, "Cliente suprimido");
    assert!(row.data.nif.is_empty() && row.data.address.is_empty() && row.data.email.is_empty());
    assert!(row.erased_at.is_some());
    assert!(clients::list_clients(db.conn()).unwrap().is_empty());
    let saved = db.write(|tx| clients::save_client(tx, Some(&client), &row.data));
    assert!(matches!(saved, Err(Error::Rule("client_erased"))));

    // The issued invoice is untouched, snapshot included (now it is rectified).
    let stored = documents::get(db.conn(), &invoice.id).unwrap();
    assert_eq!(stored.rectified_by.as_deref(), Some("R-2026-001"));
    assert_eq!(
        Document {
            rectified_by: None,
            ..stored
        },
        invoice
    );
    // Quote and draft lose the client's data.
    for id in [&quote.id, &draft_doc.id] {
        let doc = documents::get(db.conn(), id).unwrap();
        assert!(doc.client.is_none() && doc.client_id.is_none(), "{id}");
    }
    let audited: String = db
        .conn()
        .query_row(
            "SELECT details_json FROM audit_log WHERE action = 'client_erased'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!audited.contains("Reformas"));

    // Copying the kept invoice gives a draft without the erased client.
    let copy = db
        .write(|tx| documents::duplicate(tx, &invoice.id, None))
        .unwrap();
    assert!(copy.client.is_none() && copy.client_id.is_none());

    // Erasing again does nothing (2 invoices kept: the original and its rectificativa);
    // an unknown client is an error.
    let again = db
        .write(|tx| opendocx_core::privacy::erase_client(tx, &client))
        .unwrap();
    assert_eq!((again.documents_cleared, again.invoices_kept), (0, 2));
    let unknown = db.write(|tx| opendocx_core::privacy::erase_client(tx, "nope"));
    assert!(matches!(unknown, Err(Error::NotFound(_))));
}

#[test]
fn deleting_a_client_erases_their_data() {
    let (mut db, client) = setup();
    let invoice = issued(&mut db, DocKind::Factura, &input(&client), TODAY);
    let report = db.write(|tx| clients::delete_client(tx, &client)).unwrap();
    assert_eq!(report.invoices_kept, 1);
    let (name, nif): (String, Option<String>) = db
        .conn()
        .query_row(
            "SELECT name, nif FROM clients WHERE id = ?1 AND deleted = 1",
            [&client],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((name.as_str(), nif), ("Cliente suprimido", None));
    // The issued invoice keeps the data, as the law requires.
    assert_eq!(documents::get(db.conn(), &invoice.id).unwrap(), invoice);
}

#[test]
fn erased_data_is_also_cleaned_from_migration_copies() {
    let dir = std::env::temp_dir().join(format!("opendocx-erase-{}", opendocx_core::db::new_id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("opendocx.sqlite3");
    let mut db = Db::open(&path).unwrap();
    let client = db
        .write(|tx| {
            clients::save_client(
                tx,
                None,
                &ClientInput {
                    name: "Obras Inventadas SL".into(),
                    nif: "B12345674".into(),
                    ..ClientInput::default()
                },
            )
        })
        .unwrap();
    // A copy like the one taken before a migration.
    let copy = dir.join("opendocx.sqlite3.snapshot-0000000000001-v2");
    db.conn()
        .execute("VACUUM INTO ?1", [copy.to_string_lossy().as_ref()])
        .unwrap();
    assert_eq!(db.snapshots().unwrap(), vec![copy.clone()]);

    db.write(|tx| clients::delete_client(tx, &client.id))
        .unwrap();
    opendocx_core::privacy::erase_from_disk(&db, &client.id).unwrap();

    let old = rusqlite::Connection::open(&copy).unwrap();
    let nif: Option<String> = old
        .query_row(
            "SELECT nif FROM clients WHERE id = ?1",
            [&client.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(nif, None);
    drop(old);
    drop(db);
    for file in [copy, path] {
        let bytes = std::fs::read(&file).unwrap();
        assert!(!bytes.windows(9).any(|w| w == b"B12345674"), "{file:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn export_writes_all_data_as_json() {
    let (mut db, client) = setup();
    let invoice = issued(&mut db, DocKind::Factura, &input(&client), TODAY);
    let dir = std::env::temp_dir().join(format!("opendocx-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let blobs = dir.join("blobs");
    let template = db
        .write(|tx| {
            opendocx_core::templates::import_docx(
                tx,
                &blobs,
                "CON",
                b"PK\x03\x04 inventada",
                &[],
                &Default::default(),
            )
        })
        .unwrap()
        .template;
    opendocx_core::privacy::export_all(db.conn(), &blobs, &dir.join("out")).unwrap();
    let data: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("out/data.json")).unwrap()).unwrap();
    assert_eq!(data["templates"][0]["name"], "CON");
    assert_eq!(data["style"]["font"], "sans");
    let file = data["files"][template.source_blob.as_deref().unwrap()]
        .as_str()
        .unwrap();
    assert_eq!(file, "plantillas/CON (plantilla).docx");
    assert_eq!(
        std::fs::read(dir.join("out").join(file)).unwrap(),
        b"PK\x03\x04 inventada"
    );
    assert_eq!(data["issuer"]["legal_name"], "Pladur Inventado");
    assert_eq!(data["clients"][0]["name"], "Reformas Ejemplo SL");
    assert_eq!(data["documents"][0]["display_number"], number(&invoice));
    assert!(data["tax"].is_object() && data["invoice"].is_object());
    assert!(data["catalogue"].as_array().unwrap().is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_quote_says_which_invoice_was_made_from_it() {
    let (mut db, client) = setup();
    let quote = issued(&mut db, DocKind::Presupuesto, &input(&client), TODAY);
    let row = |db: &Db| {
        documents::list(db.conn(), &DocumentFilter::default())
            .unwrap()
            .into_iter()
            .find(|row| row.id == quote.id)
            .unwrap()
    };
    assert_eq!(quote.invoiced_in, None);
    assert!(!row(&db).invoiced);

    let invoice = db
        .write(|tx| documents::duplicate(tx, &quote.id, Some(DocKind::Factura)))
        .unwrap();
    let link = documents::get(db.conn(), &quote.id)
        .unwrap()
        .invoiced_in
        .unwrap();
    assert_eq!(
        (link.id.as_str(), link.display_number),
        (invoice.id.as_str(), None)
    );
    assert!(row(&db).invoiced);
    // A copy of the invoice, or of the quote, is not an invoice of the quote.
    let copy = db
        .write(|tx| documents::duplicate(tx, &quote.id, None))
        .unwrap();
    assert_eq!(
        documents::get(db.conn(), &copy.id).unwrap().invoiced_in,
        None
    );
    db.write(|tx| documents::duplicate(tx, &invoice.id, None))
        .unwrap();
    assert_eq!(
        documents::get(db.conn(), &invoice.id).unwrap().invoiced_in,
        None
    );

    db.write(|tx| documents::issue(tx, &invoice.id, TODAY))
        .unwrap();
    let link = documents::get(db.conn(), &quote.id)
        .unwrap()
        .invoiced_in
        .unwrap();
    assert_eq!(link.display_number.as_deref(), Some("2026-001"));

    // The invoice is cancelled: the quote can be invoiced again.
    let corrective = db
        .write(|tx| documents::rectify(tx, &invoice.id, "Anulada"))
        .unwrap();
    db.write(|tx| documents::issue(tx, &corrective.id, TODAY))
        .unwrap();
    assert_eq!(
        documents::get(db.conn(), &quote.id).unwrap().invoiced_in,
        None
    );
    assert!(!row(&db).invoiced);
}

#[test]
fn several_delivery_notes_become_one_invoice() {
    let (mut db, client) = setup();
    let first = issued(&mut db, DocKind::Albaran, &input(&client), "2026-03-02");
    let second = issued(&mut db, DocKind::Albaran, &input(&client), "2026-03-09");
    let pending = billing::pending_notes(db.conn()).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].client_name, "Reformas Ejemplo SL");
    assert_eq!(pending[0].notes.len(), 2);

    // In any order, and a repeated one counts once.
    let ids = [second.id.clone(), first.id.clone(), second.id.clone()];
    let invoice = db.write(|tx| billing::invoice_notes(tx, &ids)).unwrap();
    assert_eq!(
        (invoice.kind, invoice.status),
        (DocKind::Factura, DocStatus::Borrador)
    );
    assert_eq!(invoice.lines.len(), first.lines.len() * 2);
    assert_eq!(invoice.lines.last().unwrap().position, 4);
    assert_eq!(invoice.base_cents, 2 * first.base_cents);
    assert_eq!(invoice.operation_date.as_deref(), Some("2026-03-09"));
    assert!(invoice
        .notes
        .starts_with("Albaranes incluidos: A-2026-001 (02/03/2026), A-2026-002 (09/03/2026)."));

    // Both say where they went, so they cannot be invoiced twice.
    for note in [&first, &second] {
        let link = documents::get(db.conn(), &note.id)
            .unwrap()
            .invoiced_in
            .unwrap();
        assert_eq!(link.id, invoice.id);
    }
    assert!(billing::pending_notes(db.conn()).unwrap().is_empty());
    let again = db.write(|tx| billing::invoice_notes(tx, std::slice::from_ref(&first.id)));
    assert!(matches!(
        again,
        Err(Error::Rule("combine_already_invoiced"))
    ));
    let done = db
        .write(|tx| documents::issue(tx, &invoice.id, TODAY))
        .unwrap();
    assert_eq!(number(&done), "2026-001");
}

#[test]
fn delivery_notes_of_other_clients_or_taxes_are_not_mixed() {
    let (mut db, client) = setup();
    let other = db
        .write(|tx| {
            clients::save_client(
                tx,
                None,
                &ClientInput {
                    name: "Obras Inventadas SL".into(),
                    ..ClientInput::default()
                },
            )
        })
        .unwrap();
    let note = issued(&mut db, DocKind::Albaran, &input(&client), TODAY);
    let theirs = issued(&mut db, DocKind::Albaran, &input(&other.id), TODAY);
    let mut untaxed = input(&client);
    untaxed.irpf_bp = 0;
    let taxed = issued(&mut db, DocKind::Albaran, &untaxed, TODAY);
    let quote = issued(&mut db, DocKind::Presupuesto, &input(&client), TODAY);
    let mut code = |ids: &[&Document]| {
        let ids: Vec<String> = ids.iter().map(|d| d.id.clone()).collect();
        match db.write(|tx| billing::invoice_notes(tx, &ids)) {
            Err(Error::Rule(code)) => code,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(code(&[&note, &theirs]), "combine_other_client");
    assert_eq!(code(&[&note, &taxed]), "combine_other_taxes");
    assert_eq!(code(&[&note, &quote]), "combine_not_finished");
    assert_eq!(code(&[]), "combine_none");
    assert_eq!(billing::pending_notes(db.conn()).unwrap().len(), 2);
}

#[test]
fn says_what_is_owed_and_what_was_invoiced_in_the_quarter() {
    let (mut db, client) = setup();
    let mut late = input(&client);
    late.due_date = Some("2026-02-15".into());
    let january = issued(&mut db, DocKind::Factura, &late, "2026-01-15");
    let march = issued(&mut db, DocKind::Factura, &input(&client), "2026-03-01");
    let paid = issued(&mut db, DocKind::Factura, &input(&client), "2026-03-02");
    db.write(|tx| documents::set_payment(tx, &paid.id, PaymentStatus::Pagada, Some("2026-03-05")))
        .unwrap();
    let summary = billing::money_summary(db.conn(), TODAY).unwrap();
    assert_eq!(
        (summary.pending_count, summary.pending_cents),
        (2, 2 * march.total_cents)
    );
    assert_eq!(
        (summary.overdue_count, summary.overdue_cents),
        (1, january.total_cents)
    );
    assert_eq!(
        (summary.year, summary.quarter, summary.quarter_count),
        (2026, 1, 3)
    );
    assert_eq!(summary.quarter_base_cents, 3 * march.base_cents);

    // A cancelled invoice is owed no more, and is taken off the quarter.
    let cancel = db
        .write(|tx| documents::rectify(tx, &march.id, "Anulada"))
        .unwrap();
    db.write(|tx| documents::issue(tx, &cancel.id, TODAY))
        .unwrap();
    let summary = billing::money_summary(db.conn(), "2026-04-01").unwrap();
    assert_eq!(
        (
            summary.pending_count,
            summary.quarter,
            summary.quarter_count
        ),
        (1, 2, 0)
    );
    let summary = billing::money_summary(db.conn(), TODAY).unwrap();
    assert_eq!(summary.quarter_base_cents, 2 * january.base_cents);
}

#[test]
fn writes_the_reminder_of_an_unpaid_invoice() {
    let (mut db, client) = setup();
    db.write(|tx| {
        settings::set_issuer(
            tx,
            &Issuer {
                iban: "ES9121000418450200051332".into(),
                ..settings::issuer(tx)?.unwrap()
            },
        )?;
        clients::save_client(
            tx,
            Some(&client),
            &ClientInput {
                email: "obra@ejemplo.test".into(),
                phone: "600 12 34 56".into(),
                ..clients::get_client(tx, &client)?.data
            },
        )
    })
    .unwrap();
    let mut late = input(&client);
    late.due_date = Some("2026-02-15".into());
    let invoice = issued(&mut db, DocKind::Factura, &late, "2026-01-15");
    let text = messages::message(db.conn(), &invoice.id, Purpose::Reminder, TODAY).unwrap();
    assert_eq!(text.subject, "Recordatorio: factura 2026-001");
    assert_eq!(
        (text.email.as_str(), text.phone.as_str()),
        ("obra@ejemplo.test", "600 12 34 56")
    );
    for part in [
        "la factura 2026-001, del 15/01/2026",
        "Venció el 15/02/2026 y no me consta el pago.",
        "ES91 2100 0418 4502 0005 1332",
        "Pladur Inventado",
    ] {
        assert!(text.body.contains(part), "{part} in {}", text.body);
    }
    // The proposed text opens on Windows too, which refuses long addresses.
    for (channel, to) in [
        (messages::Channel::Email, &text.email),
        (messages::Channel::Whatsapp, &text.phone),
    ] {
        let link = messages::link(channel, to, &text.subject, &text.body).unwrap();
        assert!(
            link.len() < messages::MAX_WINDOWS_LINK / 2,
            "{}",
            link.len()
        );
    }
    // A quote is sent, not claimed; and a paid invoice is not claimed either.
    let quote = issued(&mut db, DocKind::Presupuesto, &input(&client), TODAY);
    let sent = messages::message(db.conn(), &quote.id, Purpose::Send, TODAY).unwrap();
    assert!(sent.body.contains("Te mando el presupuesto P-2026-001"));
    assert!(!sent.body.contains("transferencia"));
    assert!(messages::message(db.conn(), &quote.id, Purpose::Reminder, TODAY).is_err());
    db.write(|tx| {
        documents::set_payment(tx, &invoice.id, PaymentStatus::Pagada, Some("2026-03-05"))
    })
    .unwrap();
    assert!(messages::message(db.conn(), &invoice.id, Purpose::Reminder, TODAY).is_err());

    // An erased client's address is not used.
    db.write(|tx| clients::delete_client(tx, &client)).unwrap();
    let sent = messages::message(db.conn(), &invoice.id, Purpose::Send, TODAY).unwrap();
    assert_eq!((sent.email.as_str(), sent.phone.as_str()), ("", ""));
}
