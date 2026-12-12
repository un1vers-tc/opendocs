//! Encrypted backup: round trip, wrong password, damaged file, scrypt work
//! factor cap and merge rules. All names, tax ids and amounts are invented.

use opendocx_core::db::Db;
use opendocx_core::model::{ClientInput, DocKind, Document, DocumentInput, Issuer, IvaMode};
use opendocx_core::model::{LineInput, PaymentStatus, Unit};
use opendocx_core::{blobs, clients, documents, numbering, settings};
use opendocx_sync::backup::{self, BackupError};
use opendocx_sync::identity::Identity;
use opendocx_sync::pairing::{self, DeviceInfo, PairingCode, PairingOffer};
use opendocx_sync::protocol::{self, SyncOptions};
use opendocx_sync::server::{self, ServerState};
use opendocx_sync::{lease, merge};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;

const PASSWORD: &str = "tres palabras inventadas";

/// A folder removed at the end of the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("opendocx-backup-test-{}", uuid()));
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn db(&self) -> PathBuf {
        self.0.join("opendocx.sqlite3")
    }

    fn blobs(&self) -> PathBuf {
        self.0.join("blobs")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn uuid() -> String {
    opendocx_core::db::new_id()
}

/// A new installation with an issuer, a client and `invoices` issued invoices.
fn installation(folder: &Folder, device: &str, invoices: usize) -> (Db, Vec<Document>) {
    let mut db = Db::open(&folder.db()).unwrap();
    let blobs_dir = folder.blobs();
    let issued = db
        .write(|tx| {
            settings::initialize_installation(tx, device)?;
            let logo = blobs::put_logo(tx, &blobs_dir, b"\x89PNG\r\n\x1a\ninvented logo")?;
            settings::set_issuer(
                tx,
                &Issuer {
                    legal_name: "Pladur Inventado".into(),
                    nif: "12345678Z".into(),
                    address: "Calle Falsa 1".into(),
                    postal_code: "28001".into(),
                    city: "Madrid".into(),
                    logo_blob: Some(logo),
                    ..Issuer::default()
                },
            )?;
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
            let input = input(client.id);
            (0..invoices)
                .map(|_| {
                    let draft = documents::create(tx, DocKind::Factura)?;
                    documents::save(tx, &draft.id, &input)?;
                    documents::issue(tx, &draft.id, "2026-03-10")
                })
                .collect()
        })
        .unwrap();
    (db, issued)
}

fn input(client_id: String) -> DocumentInput {
    DocumentInput {
        client_id: Some(client_id),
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
        notes: String::new(),
        rectification_reason: None,
        ready_to_issue: false,
    }
}

/// Finalises a quote (numbered by the device itself, no talonario needed).
fn quote(db: &mut Db) -> Document {
    let client = clients::list_clients(db.conn()).unwrap().remove(0).id;
    db.write(|tx| {
        let draft = documents::create(tx, DocKind::Presupuesto)?;
        documents::save(tx, &draft.id, &input(client))?;
        documents::issue(tx, &draft.id, "2026-03-12")
    })
    .unwrap()
}

fn count(db: &Db, sql: &str) -> i64 {
    db.conn().query_row(sql, [], |row| row.get(0)).unwrap()
}

fn export(db: &Db, folder: &Folder) -> PathBuf {
    let dest = folder.file("copia.opendocx-backup");
    backup::export(db, &folder.blobs(), PASSWORD, &dest).unwrap();
    dest
}

/// Issues a new invoice for the first client and returns its number.
fn invoice(db: &mut Db, today: &str) -> opendocx_core::error::Result<String> {
    let client = clients::list_clients(db.conn()).unwrap().remove(0).id;
    db.write(|tx| {
        let draft = documents::create(tx, DocKind::Factura)?;
        documents::save(tx, &draft.id, &input(client))?;
        documents::issue(tx, &draft.id, today)
    })
    .map(|doc| doc.display_number.unwrap_or_default())
}

fn info(name: &str, platform: &str) -> DeviceInfo {
    DeviceInfo {
        name: name.into(),
        platform: platform.into(),
    }
}

/// Pairs `phone` with the computer `pc` through the QR flow over loopback.
fn pair(pc: &mut Db, phone: &mut Db) {
    let pc_identity = Identity::load_or_create(pc).unwrap();
    let phone_identity = Identity::load_or_create(phone).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let code = PairingCode::new(&pc_identity, &[Ipv4Addr::LOCALHOST.into()], port, "PC").unwrap();
    let offer = PairingOffer::parse(code.uri()).unwrap();
    let mut state = ServerState::new(info("PC de pruebas", "linux"), SyncOptions::new(None));
    state.pairing = Some(code);
    std::thread::scope(|scope| {
        let server = scope.spawn(|| {
            let (stream, _) = listener.accept().unwrap();
            server::serve(pc, &pc_identity, &mut state, stream, &mut |_| true)
        });
        let me = info("Móvil de pruebas", "android");
        pairing::pair(phone, &phone_identity, &offer, &me).unwrap();
        server.join().unwrap().unwrap();
    });
}

/// One sync session started by the phone.
fn sync(phone: &mut Db, pc: &mut Db) {
    let pc_identity = Identity::load_or_create(pc).unwrap();
    let phone_identity = Identity::load_or_create(phone).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let pc_device = pc.device_id().to_owned();
    let mut state = ServerState::new(info("PC de pruebas", "linux"), SyncOptions::new(None));
    std::thread::scope(|scope| {
        let server = scope.spawn(|| {
            let (stream, _) = listener.accept().unwrap();
            server::serve(pc, &pc_identity, &mut state, stream, &mut |_| false)
        });
        let stream = TcpStream::connect(addr).unwrap();
        let options = SyncOptions::new(None);
        protocol::sync(phone, &phone_identity, &pc_device, stream, &options).unwrap();
        server.join().unwrap().unwrap();
    });
}

#[test]
fn restore_gives_back_identical_invoices_under_a_new_identity() {
    let pc = Folder::new();
    let (pc_db, invoices) = installation(&pc, "PC de pruebas", 2);
    pc_db
        .conn()
        .execute_batch(
            "INSERT INTO secrets (name, value) VALUES ('device_key', x'0102');
             INSERT INTO device_settings (key, value_json) VALUES ('theme', '\"dark\"');",
        )
        .unwrap();
    let file = export(&pc_db, &pc);
    assert!(
        settings::get_local::<i64>(pc_db.conn(), backup::LAST_BACKUP_KEY)
            .unwrap()
            .is_some()
    );
    let bytes = std::fs::read(&file).unwrap();
    assert!(bytes.starts_with(b"age-encryption.org/v1\n-> scrypt "));
    assert!(!bytes.windows(14).any(|w| w == b"Pladur Inventa"));

    // Another device with its own installation and one invoice of its own.
    let phone = Folder::new();
    let (mut phone_db, _) = installation(&phone, "Móvil de pruebas", 1);
    let old_phone_id = phone_db.device_id().to_owned();
    settings::set_local(phone_db.conn(), "pin_hash", &"invented-hash").unwrap();

    let info = backup::inspect(&phone_db, &file, PASSWORD).unwrap();
    assert_eq!(info.manifest.issued_invoices, 2);
    assert_eq!(info.invoices_only_here, 1);
    let last = info.manifest.last_invoice.as_ref().unwrap();
    assert_eq!(last.display_number, "2026-002");

    let report = backup::restore(&mut phone_db, &phone.blobs(), &file, PASSWORD, None).unwrap();
    for invoice in &invoices {
        assert_eq!(
            &documents::get(phone_db.conn(), &invoice.id).unwrap(),
            invoice
        );
    }
    let issued_sql = "SELECT COUNT(*) FROM documents WHERE status = 'emitida'";
    assert_eq!(count(&phone_db, issued_sql), 2);

    // New identity: neither the PC's nor the phone's old one; no talonario.
    let new_id = phone_db.device_id().to_owned();
    assert_eq!(report.device_id, new_id);
    assert_ne!(new_id, pc_db.device_id());
    assert_ne!(new_id, old_phone_id);
    let lease = numbering::lease(phone_db.conn()).unwrap().unwrap();
    assert_eq!(lease.holder_device, pc_db.device_id());

    // Keys stay on their device; this device keeps its PIN.
    assert_eq!(count(&phone_db, "SELECT COUNT(*) FROM secrets"), 0);
    let pin: Option<String> = settings::get_local(phone_db.conn(), "pin_hash").unwrap();
    assert_eq!(pin.as_deref(), Some("invented-hash"));
    let theme: Option<String> = settings::get_local(phone_db.conn(), "theme").unwrap();
    assert_eq!(theme, None);
    let logo = settings::issuer(phone_db.conn())
        .unwrap()
        .unwrap()
        .logo_blob
        .unwrap();
    assert!(blobs::read(&phone.blobs(), &logo).is_ok());

    // The pre-restore snapshot still holds the phone's own invoice.
    let snapshot = rusqlite::Connection::open(&report.snapshot).unwrap();
    let kept: i64 = snapshot
        .query_row(issued_sql, [], |row| row.get(0))
        .unwrap();
    assert_eq!(kept, 1);
    assert!(phone_db.snapshots().unwrap().contains(&report.snapshot));

    // The new identity survives a restart.
    drop(phone_db);
    let reopened = Db::open(&phone.db()).unwrap();
    assert_eq!(reopened.device_id(), new_id);
    assert_eq!(count(&reopened, issued_sql), 2);
}

#[test]
fn wrong_password_and_damaged_files_are_refused() {
    let pc = Folder::new();
    let (mut db, _) = installation(&pc, "PC de pruebas", 1);
    assert!(matches!(
        backup::export(&db, &pc.blobs(), "corta", &pc.file("x")),
        Err(BackupError::PasswordTooShort)
    ));
    let file = export(&db, &pc);
    let device = db.device_id().to_owned();
    let refused = |result: Result<backup::BackupInfo, BackupError>| {
        matches!(result, Err(BackupError::WrongPasswordOrDamaged))
    };

    assert!(refused(backup::inspect(
        &db,
        &file,
        "otra contraseña larga"
    )));
    assert!(matches!(
        backup::restore(&mut db, &pc.blobs(), &file, "otra contraseña larga", None),
        Err(BackupError::WrongPasswordOrDamaged)
    ));
    assert_eq!(db.device_id(), device, "a refused copy changes nothing");

    let bytes = std::fs::read(&file).unwrap();
    for cut in [bytes.len() / 2, bytes.len() - 1, 40] {
        let truncated = pc.file("truncated");
        std::fs::write(&truncated, &bytes[..cut]).unwrap();
        assert!(
            refused(backup::inspect(&db, &truncated, PASSWORD)),
            "cut {cut}"
        );
    }
    let mut flipped = bytes.clone();
    let last = flipped.len() - 20;
    flipped[last] ^= 1;
    std::fs::write(pc.file("flipped"), &flipped).unwrap();
    assert!(refused(backup::inspect(&db, &pc.file("flipped"), PASSWORD)));
    std::fs::write(pc.file("plain"), b"PK\x03\x04 not encrypted").unwrap();
    assert!(refused(backup::inspect(&db, &pc.file("plain"), PASSWORD)));
}

#[test]
fn an_oversized_scrypt_work_factor_is_refused_before_any_work() {
    let pc = Folder::new();
    let (db, _) = installation(&pc, "PC de pruebas", 0);
    let bytes = std::fs::read(export(&db, &pc)).unwrap();
    // The header line is "-> scrypt <salt> 16": ask for 2^30 (16 GiB) instead.
    let header_end = bytes.windows(4).position(|w| w == b"\n---").unwrap();
    let header = std::str::from_utf8(&bytes[..header_end]).unwrap();
    let line = header.lines().nth(1).unwrap();
    assert!(line.ends_with(" 16"), "work factor written: {line}");
    let tampered = [
        header
            .replacen(line, &format!("{} 30", &line[..line.len() - 3]), 1)
            .as_bytes(),
        &bytes[header_end..],
    ]
    .concat();
    let path = pc.file("greedy.opendocx-backup");
    std::fs::write(&path, tampered).unwrap();

    let started = std::time::Instant::now();
    let result = backup::inspect(&db, &path, PASSWORD);
    assert!(
        matches!(result, Err(BackupError::WorkFactorTooHigh)),
        "{result:?}"
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn merge_is_refused_across_installations_and_follows_sync_rules_within_one() {
    let pc = Folder::new();
    let (mut pc_db, invoices) = installation(&pc, "PC de pruebas", 2);
    let pc_file = export(&pc_db, &pc);

    // Two installations with issued invoices never merge.
    let other = Folder::new();
    let (mut other_db, _) = installation(&other, "Otro PC", 1);
    let before = count(&other_db, "SELECT COUNT(*) FROM documents");
    assert!(matches!(
        backup::merge(&mut other_db, &other.blobs(), &pc_file, PASSWORD),
        Err(BackupError::DifferentInstallation)
    ));
    assert_eq!(count(&other_db, "SELECT COUNT(*) FROM documents"), before);

    // A second device of the same installation (restored from the PC's copy)
    // adds a client and records a payment; the PC merges its copy back.
    let phone = Folder::new();
    let mut phone_db = Db::open(&phone.db()).unwrap();
    backup::restore(&mut phone_db, &phone.blobs(), &pc_file, PASSWORD, None).unwrap();
    phone_db
        .write(|tx| {
            clients::save_client(
                tx,
                None,
                &ClientInput {
                    name: "Cliente Nuevo Inventado".into(),
                    ..ClientInput::default()
                },
            )?;
            documents::set_payment(
                tx,
                &invoices[0].id,
                PaymentStatus::Pagada,
                Some("2026-03-20"),
            )
        })
        .unwrap();
    // Each device numbers its own quotes. A copy of the PC's number written
    // behind the app's back must be quarantined, not merged.
    let pc_quote = quote(&mut pc_db);
    let phone_quote = quote(&mut phone_db);
    assert_ne!(pc_quote.display_number, phone_quote.display_number);
    phone_db
        .conn()
        .execute(
            "INSERT INTO documents (id, kind, status, series_code, year, number,
               display_number, issue_date, hlc, local_seq)
             VALUES (?1, 'presupuesto', 'emitida', 'P', 2026, 1, 'P-2026-001', '2026-03-12',
               '1773000000000-0000-invented', 999999)",
            [opendocx_core::db::new_id()],
        )
        .unwrap();
    let phone_file = export(&phone_db, &phone);

    let report = backup::merge(&mut pc_db, &pc.blobs(), &phone_file, PASSWORD).unwrap();
    assert_eq!(report.quarantined, 1, "{report:?}");
    let reason: String = pc_db
        .conn()
        .query_row("SELECT reason FROM sync_quarantine", [], |row| row.get(0))
        .unwrap();
    assert_eq!(reason, "duplicate_number");
    assert_eq!(
        documents::get(pc_db.conn(), &pc_quote.id).unwrap(),
        pc_quote
    );
    assert_eq!(
        documents::get(pc_db.conn(), &phone_quote.id).unwrap(),
        phone_quote
    );
    assert!(report.added >= 1 && report.updated >= 1, "{report:?}");
    let names: Vec<String> = clients::list_clients(pc_db.conn())
        .unwrap()
        .into_iter()
        .map(|c| c.data.name)
        .collect();
    assert!(names.contains(&"Cliente Nuevo Inventado".to_owned()));
    let paid = documents::get(pc_db.conn(), &invoices[0].id).unwrap();
    assert_eq!(paid.payment_status, PaymentStatus::Pagada);
    assert_eq!(paid.paid_at.as_deref(), Some("2026-03-20"));
    let unchanged = documents::get(pc_db.conn(), &invoices[1].id).unwrap();
    assert_eq!(unchanged, invoices[1]);
    // The PC keeps the talonario; merging the same copy again changes nothing
    // and does not repeat the alert.
    let lease = numbering::lease(pc_db.conn()).unwrap().unwrap();
    assert_eq!(lease.holder_device, pc_db.device_id());
    let again = backup::merge(&mut pc_db, &pc.blobs(), &phone_file, PASSWORD).unwrap();
    assert_eq!((again.added, again.updated, again.quarantined), (0, 0, 1));
    assert_eq!(count(&pc_db, "SELECT COUNT(*) FROM sync_quarantine"), 1);
}

#[test]
fn a_restored_device_numbers_quotes_with_a_new_tag() {
    // PC (tag "") → copy restored on a phone → the phone's copy restored on a tablet.
    let pc = Folder::new();
    let (pc_db, _) = installation(&pc, "PC de pruebas", 1);
    let phone = Folder::new();
    let mut phone_db = Db::open(&phone.db()).unwrap();
    let report = backup::restore(
        &mut phone_db,
        &phone.blobs(),
        &export(&pc_db, &pc),
        PASSWORD,
        Some("Móvil de pruebas"),
    )
    .unwrap();
    // B to I stay reserved for devices paired after the copy (none here).
    assert_eq!(report.device_tag, "J");
    let phone_quote = quote(&mut phone_db);
    assert_eq!(phone_quote.display_number.as_deref(), Some("PJ-2026-001"));

    let tablet = Folder::new();
    let mut tablet_db = Db::open(&tablet.db()).unwrap();
    let report = backup::restore(
        &mut tablet_db,
        &tablet.blobs(),
        &export(&phone_db, &phone),
        PASSWORD,
        None,
    )
    .unwrap();
    let phone_tag = settings::device_tag(tablet_db.conn(), phone_db.device_id()).unwrap();
    assert_eq!(phone_tag, "J");
    assert!(!["", "A", "P", "R", phone_tag.as_str()].contains(&report.device_tag.as_str()));
    let registry = settings::device_registry(tablet_db.conn()).unwrap();
    let entry = &registry[tablet_db.device_id()];
    assert_eq!(entry.name, "Móvil de pruebas (restaurado)");
    assert_eq!(entry.tag, report.device_tag);
    let tablet_quote = quote(&mut tablet_db);
    assert_eq!(
        tablet_quote.display_number,
        Some(format!("P{}-2026-001", report.device_tag))
    );
}

#[test]
fn a_restored_computer_never_shares_a_recovery_series_with_a_phone_paired_after_the_copy() {
    // The PC makes a copy; the phone is paired later and gets tag B.
    let pc = Folder::new();
    let (mut pc_db, _) = installation(&pc, "PC de pruebas", 1);
    let old_pc = pc_db.device_id().to_owned();
    let file = export(&pc_db, &pc);
    let phone = Folder::new();
    let mut phone_db = Db::open(&phone.db()).unwrap();
    pair(&mut pc_db, &mut phone_db);
    let phone_id = phone_db.device_id().to_owned();
    assert_eq!(
        settings::device_tag(phone_db.conn(), &phone_id).unwrap(),
        "B"
    );
    assert_eq!(invoice(&mut pc_db, "2026-03-11").unwrap(), "2026-002");
    sync(&mut phone_db, &mut pc_db);
    drop(pc_db); // the PC that held the talonario dies

    // The copy is restored on a new computer: tags B… stay free for devices
    // paired after the copy, so it never gets the phone's tag.
    let new_pc = Folder::new();
    let mut new_db = Db::open(&new_pc.db()).unwrap();
    let report = backup::restore(&mut new_db, &new_pc.blobs(), &file, PASSWORD, None).unwrap();
    assert_eq!(report.device_tag, "J", "B to I are reserved");
    let registry = settings::device_registry(new_db.conn()).unwrap();
    assert_eq!(registry["reserved:B"].tag, "B");
    let replaces = &registry[new_db.device_id()].replaces;
    assert!(
        replaces.contains(&old_pc) && replaces.len() == 2,
        "{replaces:?}"
    );

    // Neither can reach the other: «Recuperar» on both opens different series.
    let on_phone = lease::recover(&mut phone_db, "Móvil de pruebas").unwrap();
    let on_pc = lease::recover(&mut new_db, "PC de pruebas (restaurado)").unwrap();
    assert_eq!(on_phone.series_suffix, "BB");
    assert_eq!(on_pc.series_suffix, "BJ");
    assert_eq!(invoice(&mut phone_db, "2026-03-12").unwrap(), "BB-2026-001");
    assert_eq!(invoice(&mut new_db, "2026-03-12").unwrap(), "BJ-2026-001");

    // Paired again, the phone keeps its tag; the placeholder is gone and the
    // phone learns which identity the new computer replaces.
    pair(&mut new_db, &mut phone_db);
    for db in [&new_db, &phone_db] {
        let registry = settings::device_registry(db.conn()).unwrap();
        assert_eq!(registry[&phone_id].tag, "B");
        assert!(!registry.contains_key("reserved:B"));
        assert!(registry[new_db.device_id()].replaces.contains(&old_pc));
    }
    let quote = quote(&mut phone_db);
    assert_eq!(quote.display_number.as_deref(), Some("PB-2026-001"));
}

#[test]
fn restore_keeps_clients_erased_after_the_copy_erased() {
    let pc = Folder::new();
    let (mut db, invoices) = installation(&pc, "PC de pruebas", 1);
    let client = invoices[0].client_id.clone().unwrap();
    let (draft, corrective) = db
        .write(|tx| {
            let draft = documents::create(tx, DocKind::Presupuesto)?;
            let draft = documents::save(tx, &draft.id, &input(client.clone()))?;
            let corrective = documents::rectify(tx, &invoices[0].id, "Precio mal puesto")?;
            Ok((draft, corrective))
        })
        .unwrap();
    let file = export(&db, &pc);
    db.write(|tx| clients::delete_client(tx, &client)).unwrap();

    backup::restore(&mut db, &pc.blobs(), &file, PASSWORD, None).unwrap();
    let (name, nif, erased_at, deleted): (String, Option<String>, Option<i64>, bool) = db
        .conn()
        .query_row(
            "SELECT name, nif, erased_at, deleted FROM clients WHERE id = ?1",
            [&client],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!((name.as_str(), nif), ("Cliente suprimido", None));
    assert!(erased_at.is_some() && deleted);
    assert!(clients::list_clients(db.conn()).unwrap().is_empty());
    // The draft quote loses the data; the issued invoice and its pending
    // rectificativa keep it (tax rules).
    let quote = documents::get(db.conn(), &draft.id).unwrap();
    assert!(quote.client.is_none() && quote.client_id.is_none());
    assert_eq!(
        documents::get(db.conn(), &invoices[0].id).unwrap(),
        invoices[0]
    );
    let kept = documents::get(db.conn(), &corrective.id).unwrap();
    assert_eq!(kept.client, corrective.client);
}

#[test]
fn an_invoice_number_clash_from_a_copy_blocks_issuing_until_read() {
    let pc = Folder::new();
    let (mut pc_db, _) = installation(&pc, "PC de pruebas", 1);
    let phone = Folder::new();
    let mut phone_db = Db::open(&phone.db()).unwrap();
    backup::restore(
        &mut phone_db,
        &phone.blobs(),
        &export(&pc_db, &pc),
        PASSWORD,
        None,
    )
    .unwrap();
    assert_eq!(invoice(&mut pc_db, "2026-03-11").unwrap(), "2026-002");
    // Behind the app's back the copy gets another invoice with that number.
    phone_db
        .conn()
        .execute(
            "INSERT INTO documents (id, kind, status, series_code, year, number,
               display_number, issue_date, hlc, local_seq)
             VALUES (?1, 'factura', 'emitida', 'F', 2026, 2, '2026-002', '2026-03-11',
               '1773000000000-0000-invented', 999999)",
            [opendocx_core::db::new_id()],
        )
        .unwrap();
    let phone_file = export(&phone_db, &phone);

    let report = backup::merge(&mut pc_db, &pc.blobs(), &phone_file, PASSWORD).unwrap();
    assert_eq!(report.quarantined, 1, "{report:?}");
    let alerts = merge::quarantined(pc_db.conn()).unwrap();
    assert_eq!(alerts[0].reason, "number_collision");
    assert_eq!(alerts[0].display_number.as_deref(), Some("2026-002"));
    assert!(alerts[0].blocks_issuing());
    let blocked = invoice(&mut pc_db, "2026-03-12").unwrap_err();
    assert_eq!(blocked.code(), "sync_conflict_unread");
    merge::mark_seen(pc_db.conn(), alerts[0].id).unwrap();
    assert_eq!(invoice(&mut pc_db, "2026-03-12").unwrap(), "2026-003");
}

#[test]
fn work_folders_left_by_a_crash_are_removed() {
    let pc = Folder::new();
    let (db, _) = installation(&pc, "PC de pruebas", 0);
    let stale = pc.file(".opendocx-backup-crash");
    std::fs::create_dir_all(&stale).unwrap();
    std::fs::write(stale.join("opendocx.sqlite3"), b"copia en claro inventada").unwrap();
    std::fs::write(pc.file(".opendocx-backup-file"), b"no es una carpeta").unwrap();
    assert_eq!(backup::remove_work_dirs(&db).unwrap(), 1);
    assert!(!stale.exists());
    assert!(pc.db().exists() && pc.file(".opendocx-backup-file").exists());
    // Making and opening a copy leaves nothing behind.
    let file = export(&db, &pc);
    backup::inspect(&db, &file, PASSWORD).unwrap();
    assert_eq!(backup::remove_work_dirs(&db).unwrap(), 0);
}

#[test]
fn a_file_that_does_not_match_its_hash_is_refused() {
    use age::secrecy::SecretString;
    use std::io::{Cursor, Read, Write};
    let pc = Folder::new();
    let (db, _) = installation(&pc, "PC de pruebas", 0);
    let file = export(&db, &pc);
    // Same password and format, but one byte of the logo changed.
    let identity = age::scrypt::Identity::new(SecretString::from(PASSWORD));
    let plaintext = age::decrypt(&identity, &std::fs::read(&file).unwrap()).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(plaintext)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut changed = 0;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().unwrap().into_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name.starts_with("blobs/") {
            bytes[0] ^= 1;
            changed += 1;
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&bytes).unwrap();
    }
    assert_eq!(changed, 1);
    let zipped = out.finish().unwrap().into_inner();
    let mut recipient = age::scrypt::Recipient::new(SecretString::from(PASSWORD));
    recipient.set_work_factor(backup::WORK_FACTOR);
    let tampered = pc.file("tampered.opendocx-backup");
    std::fs::write(&tampered, age::encrypt(&recipient, &zipped).unwrap()).unwrap();
    assert!(matches!(
        backup::inspect(&db, &tampered, PASSWORD),
        Err(BackupError::WrongPasswordOrDamaged)
    ));
    assert_eq!(backup::remove_work_dirs(&db).unwrap(), 0);
}
