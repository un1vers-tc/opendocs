//! Helpers for tests: invented devices paired and synced over loopback.

use crate::identity::{Identity, Peer};
use crate::pairing::{self, DeviceInfo, PairingCode, PairingOffer};
use crate::protocol::{self, SyncOptions, SyncReport};
use crate::server::{self, Served, ServerState};
use crate::Result;
use opendocx_core::db::{new_id, Db};
use opendocx_core::model::{
    ClientInput, DocKind, Document, DocumentInput, Issuer, IvaMode, LineInput, Unit,
};
use opendocx_core::{blobs, clients, documents, settings};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;

pub const TODAY: &str = "2026-03-02";

pub struct Device {
    pub db: Db,
    pub identity: Identity,
    pub dir: PathBuf,
}

impl Device {
    pub fn new() -> Device {
        let db = Db::open_in_memory().unwrap();
        let identity = Identity::load_or_create(&db).unwrap();
        let dir = std::env::temp_dir().join(format!("opendocx-sync-test-{}", new_id()));
        Device { db, identity, dir }
    }

    pub fn options(&self) -> SyncOptions {
        SyncOptions::new(Some(self.dir.join("blobs")))
    }

    pub fn id(&self) -> String {
        self.db.device_id().to_owned()
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn info(name: &str, platform: &str) -> DeviceInfo {
    DeviceInfo {
        name: name.into(),
        platform: platform.into(),
    }
}

/// A PC that finished the first-run wizard, with a logo and one client.
/// Returns the device and the client id.
pub fn pc() -> (Device, String) {
    let mut pc = Device::new();
    let blobs_dir = pc.dir.join("blobs");
    let client = pc
        .db
        .write(|tx| {
            settings::initialize_installation(tx, "PC de casa")?;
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
    (pc, client.id)
}

pub fn input(client_id: &str) -> DocumentInput {
    DocumentInput {
        client_id: Some(client_id.to_owned()),
        issue_date: None,
        operation_date: None,
        due_date: None,
        iva_mode: IvaMode::General,
        irpf_bp: 0,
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

pub fn draft(device: &mut Device, kind: DocKind, client_id: &str) -> Document {
    device
        .db
        .write(|tx| {
            let doc = documents::create(tx, kind)?;
            documents::save(tx, &doc.id, &input(client_id))
        })
        .unwrap()
}

pub fn issue(device: &mut Device, id: &str) -> opendocx_core::error::Result<Document> {
    device.db.write(|tx| documents::issue(tx, id, TODAY))
}

/// Pairs `client` with `server` through the real QR flow over loopback.
pub fn try_pair(server: &mut Device, client: &mut Device) -> (Result<Peer>, Result<Served>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let code =
        PairingCode::new(&server.identity, &[Ipv4Addr::LOCALHOST.into()], port, "PC").unwrap();
    let offer = PairingOffer::parse(code.uri()).unwrap();
    let mut state = ServerState::new(info("PC de casa", "linux"), server.options());
    state.pairing = Some(code);
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            let (stream, _) = listener.accept().unwrap();
            server::serve(
                &mut server.db,
                &server.identity,
                &mut state,
                stream,
                &mut |_| true,
            )
        });
        let mine = pairing::pair(
            &mut client.db,
            &client.identity,
            &offer,
            &info("Móvil", "android"),
        );
        (mine, handle.join().unwrap())
    })
}

pub fn pair(server: &mut Device, client: &mut Device) {
    let (mine, theirs) = try_pair(server, client);
    mine.unwrap();
    theirs.unwrap();
}

/// One sync session started by `client`, which asks for the talonario if
/// `want_lease`. Returns both sides' outcomes.
pub fn try_sync(
    client: &mut Device,
    server: &mut Device,
    want_lease: bool,
) -> (Result<SyncReport>, Result<Served>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let addr = listener.local_addr().unwrap();
    let server_id = server.id();
    let mut state = ServerState::new(info("PC de casa", "linux"), server.options());
    let mut client_options = client.options();
    client_options.want_lease = want_lease;
    std::thread::scope(|scope| {
        let handle = scope.spawn(|| {
            let (stream, _) = listener.accept().unwrap();
            server::serve(
                &mut server.db,
                &server.identity,
                &mut state,
                stream,
                &mut |_| false,
            )
        });
        let stream = TcpStream::connect(addr).unwrap();
        let mine = protocol::sync(
            &mut client.db,
            &client.identity,
            &server_id,
            stream,
            &client_options,
        );
        (mine, handle.join().unwrap())
    })
}

/// A successful sync: both sides' reports.
pub fn sync_wanting(
    client: &mut Device,
    server: &mut Device,
    want_lease: bool,
) -> (SyncReport, SyncReport) {
    let (mine, theirs) = try_sync(client, server, want_lease);
    match theirs.unwrap() {
        Served::Synced { report, .. } => (mine.unwrap(), report),
        other => panic!("unexpected {other:?}"),
    }
}

pub fn sync(client: &mut Device, server: &mut Device) -> (SyncReport, SyncReport) {
    sync_wanting(client, server, false)
}
