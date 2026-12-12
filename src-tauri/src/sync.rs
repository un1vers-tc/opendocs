//! LAN sync inside the app (docs/PLAN.md §6, task 3.8) and the commands of
//! «Vincular móvil», «Dispositivos vinculados» and the talonario screens.
//!
//! - **Listener** (computers only): open while the app is unlocked and a
//!   device is linked or «Vincular móvil» is open. TCP on
//!   [`DEFAULT_SYNC_PORT`] (a random port if it is taken) plus a UDP
//!   discovery answer on the same number. Locking the app with the PIN closes
//!   both sockets; unlocking opens them again.
//! - **Automatic sync** (any device, towards the linked computers): on app
//!   start, every 2 minutes (5 while none answers) and a few seconds after a
//!   document gets its number. Phones only connect; computers wait for them.
//! - Sessions never hold the app's database mutex: each one opens its own
//!   SQLite connection, so a slow or silent peer never freezes the window.
//!   One session at a time ([`SyncRuntime::pause`] waits for it).
//! - Local network only, no telemetry. All cryptography is in
//!   `opendocx_sync` (Noise through `snow`, HKDF from RustCrypto).

use crate::commands::{open_db, AppState, CommandError, CommandResult};
use opendocx_core::db::{now_ms, Db};
use opendocx_core::model::{DeviceRegistry, DocKind};
use opendocx_core::{audit, dates, numbering, settings};
use opendocx_sync::identity::{self, Identity, Peer};
use opendocx_sync::pairing::{self, DeviceInfo, PairRequest, PairingCode, PairingOffer};
use opendocx_sync::protocol::{self, LeaseMove, SyncOptions, SyncReport};
use opendocx_sync::server::{self, Served, ServerState};
use opendocx_sync::session;
use opendocx_sync::{channel, lease, merge, DEFAULT_SYNC_PORT};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager, State};

type CoreResult<T> = opendocx_core::error::Result<T>;

/// Event sent to the window whenever something on these screens changes.
pub const EVENT: &str = "sync-changed";
/// Word typed to confirm «Recuperar el talonario» (case does not matter).
pub const RECOVERY_WORD: &str = "RECUPERAR";

/// Automatic sync period while a linked computer answers…
const SYNC_INTERVAL: Duration = Duration::from_secs(2 * 60);
/// …and while none does.
const RETRY_INTERVAL: Duration = Duration::from_secs(5 * 60);
/// How often the worker looks for newly numbered documents.
const TICK: Duration = Duration::from_secs(5);
/// Listener poll period (accept, discovery, open/close).
const POLL: Duration = Duration::from_millis(200);
/// Longest idle wait of a background thread.
const IDLE: Duration = Duration::from_secs(1);
/// Wait before trying to open the port again after a failure.
const BIND_RETRY: Duration = Duration::from_secs(5);
/// How long discovery waits for answers.
const DISCOVERY_WAIT: Duration = Duration::from_millis(700);
/// An incoming connection waits this long for the session in progress.
const SESSION_WAIT: Duration = Duration::from_secs(3);
/// «Traer el talonario» from a phone waits this long for it to connect.
const LEASE_REQUEST_TTL: Duration = Duration::from_secs(10 * 60);
/// Addresses tried per device when connecting.
const MAX_CANDIDATES: usize = 5;
/// Pairing failures shown in the «Vincular móvil» dialog.
const PAIRING_FAILURES: [&str; 6] = [
    "join_refused",
    "same_device",
    "server_not_set_up",
    "pairing_code_expired",
    "pair_declined",
    "pairing_timeout",
];

/// The user answers «¿Vincular «…»?» before the other device gives up.
fn approval_wait() -> Duration {
    pairing::APPROVAL_TIMEOUT.saturating_sub(Duration::from_secs(10))
}

/// Phones never listen; computers do.
fn listens(platform: &str) -> bool {
    !matches!(platform, "android" | "ios")
}

/// Stable code for a sync error (see `es.errors.codes`); details stay in
/// this device's log.
fn fail(error: opendocx_sync::Error) -> CommandError {
    use opendocx_sync::Error as E;
    match error {
        E::Core(error) => CommandError::from(error),
        E::Protocol(detail) => {
            eprintln!("opendocx sync: protocol error: {detail}");
            CommandError::with_reason("protocol", detail)
        }
        E::Io(ref io) => {
            eprintln!("opendocx sync: {io}");
            CommandError::code(error.code())
        }
        other => CommandError::code(other.code()),
    }
}

// ------------------------------------------------------------------ views

/// A device in the pairing dialog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PairingDevice {
    pub device_id: String,
    pub name: String,
    pub platform: String,
}

impl From<&PairRequest> for PairingDevice {
    fn from(request: &PairRequest) -> Self {
        PairingDevice {
            device_id: request.device_id.clone(),
            name: request.name.clone(),
            platform: request.platform.clone(),
        }
    }
}

impl From<&Peer> for PairingDevice {
    fn from(peer: &Peer) -> Self {
        PairingDevice {
            device_id: peer.device_id.clone(),
            name: peer.name.clone(),
            platform: peer.platform.clone(),
        }
    }
}

/// What «Vincular móvil» shows.
#[derive(Debug, Clone, Serialize)]
pub struct PairingInfo {
    /// Text behind the QR code, also offered for copy and paste.
    pub code: String,
    pub qr_svg: String,
    /// This computer's local-network addresses, most likely first.
    pub addresses: Vec<String>,
    pub port: u16,
    /// When the code stops working (ms since the epoch).
    pub expires_at: i64,
}

/// State of the «Vincular móvil» dialog.
#[derive(Debug, Clone, Serialize)]
pub struct PairingStatus {
    /// `closed`, `waiting` (QR shown), `confirm` (ask «¿Vincular «…»?»),
    /// `paired`, `expired` (offer «Generar otro código») or `failed`.
    pub phase: &'static str,
    /// The device asking to pair (`confirm`) or just paired (`paired`).
    pub device: Option<PairingDevice>,
    /// Why it failed (`failed`).
    pub error: Option<&'static str>,
    pub expires_at: Option<i64>,
}

/// A linked device as listed in «Dispositivos vinculados».
#[derive(Debug, Clone, Serialize)]
pub struct DeviceView {
    pub device_id: String,
    pub name: String,
    /// `android`, `windows`, `linux`…
    pub platform: String,
    /// Series tag of its quotes and delivery notes.
    pub tag: String,
    pub paired_at: i64,
    pub last_seen_at: Option<i64>,
    pub last_sync_at: Option<i64>,
    /// Code of the last failed sync; cleared by the next good one.
    pub last_error: Option<String>,
    pub holds_talonario: bool,
    /// A computer that waits for connections; phones start the sync themselves.
    pub listens: bool,
    /// Name of the device that restored a copy in its place («Sustituido por
    /// «…»»): it is no longer synced automatically; offer «Desvincular».
    pub replaced_by: Option<String>,
}

/// What started a sync.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// «Sincronizar».
    Manual,
    Start,
    Timer,
    /// A document got its number.
    Issued,
    /// Just paired.
    Paired,
    /// «Traer el talonario».
    Talonario,
}

impl Trigger {
    fn by_user(self) -> bool {
        matches!(self, Trigger::Manual | Trigger::Talonario)
    }
}

/// What a sync did with one device.
#[derive(Debug, Clone, Serialize)]
pub struct PeerOutcome {
    pub device_id: String,
    pub name: String,
    /// `synced`, `unreachable`, `failed` (see `code`) or `peer_initiates`
    /// (a phone: it syncs with this computer by itself).
    pub result: &'static str,
    pub code: Option<String>,
    pub report: Option<SyncReport>,
}

impl PeerOutcome {
    fn new(peer: &Peer, result: &'static str) -> Self {
        PeerOutcome {
            device_id: peer.device_id.clone(),
            name: peer.name.clone(),
            result,
            code: None,
            report: None,
        }
    }
}

/// Result of «Sincronizar» or of an automatic sync.
#[derive(Debug, Clone, Serialize)]
pub struct SyncSummary {
    pub at: i64,
    pub trigger: Trigger,
    pub devices: Vec<PeerOutcome>,
}

/// The status line and the «Sincronizar» area.
#[derive(Debug, Serialize)]
pub struct SyncStatus {
    /// This computer accepts connections.
    pub listening: bool,
    pub port: Option<u16>,
    /// UDP port answering discovery (`None`: taken by another program).
    pub discovery_port: Option<u16>,
    /// The sync port could not be opened (`listener_failed`).
    pub listen_error: Option<&'static str>,
    /// A sync started here is running.
    pub running: bool,
    /// Linked devices.
    pub devices: usize,
    /// Last good sync with any linked device (ms since the epoch).
    pub last_sync_at: Option<i64>,
    /// What the last sync started here did.
    pub last_round: Option<SyncSummary>,
    /// Sync alerts not read yet.
    pub unread_alerts: usize,
    /// The unread ones that stop invoices from being issued.
    pub blocking_alerts: usize,
    /// «Traer el talonario» waits for the holder to connect.
    pub talonario_request_pending: bool,
}

/// Who numbers invoices (the talonario).
#[derive(Debug, Clone, Serialize)]
pub struct TalonarioView {
    /// `None` before the first-run wizard or pairing.
    pub holder_device_id: Option<String>,
    pub holder_name: Option<String>,
    pub is_this_device: bool,
    /// The holder is a linked device, so it can hand the talonario over.
    pub holder_linked: bool,
    /// The holder is a computer this device can connect to.
    pub holder_listens: bool,
    /// Empty, or the recovery code of the current series.
    pub series_suffix: String,
    pub epoch: i64,
    pub request_pending: bool,
}

/// Result of «Traer el talonario».
#[derive(Debug, Serialize)]
pub struct TalonarioMove {
    /// `received`, `already_holder`, `refused` (the other device does not
    /// hold it) or `waiting` (the phone that holds it must open opendocx).
    pub result: &'static str,
    pub talonario: TalonarioView,
}

/// Result of «Desvincular».
#[derive(Debug, Serialize)]
pub struct Unlinked {
    /// That device held the talonario: offer «Recuperar el talonario».
    pub held_talonario: bool,
}

/// Data another device sent that the rules kept aside.
#[derive(Debug, Serialize)]
pub struct SyncAlert {
    pub id: i64,
    pub at: i64,
    pub device_id: String,
    pub device_name: Option<String>,
    /// `documents`, `clients`, `settings`…
    pub table: String,
    /// `number_collision`, `content_hash_mismatch`, `edited_after_issue`…
    pub reason: String,
    /// Issuing invoices waits until this alert is read.
    pub blocking: bool,
    /// Number of the document it is about, if any.
    pub display_number: Option<String>,
}

// ------------------------------------------------------------------ runtime

/// What the background threads need from the app.
pub trait Host: Send + Sync + 'static {
    /// The app is locked with the PIN.
    fn is_locked(&self) -> bool;
    /// Runs `f` on the app's own connection if it is free right now.
    fn try_main_db(&self, f: &mut dyn FnMut(&Db));
    /// Something these screens show changed.
    fn changed(&self);
}

struct AppHost(AppHandle);

impl Host for AppHost {
    fn is_locked(&self) -> bool {
        self.0
            .try_state::<AppState>()
            .is_none_or(|state| state.locked.load(Ordering::SeqCst))
    }

    fn try_main_db(&self, f: &mut dyn FnMut(&Db)) {
        if let Some(state) = self.0.try_state::<AppState>() {
            if let Ok(db) = state.db.try_lock() {
                f(&db);
            }
        }
    }

    fn changed(&self) {
        let _ = self.0.emit(EVENT, ());
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub db_path: PathBuf,
    pub blobs_dir: Option<PathBuf>,
    /// Computers listen; phones only connect.
    pub listens: bool,
    /// Preferred TCP port (0: any).
    pub port: u16,
    /// UDP port answering discovery (0: any).
    pub discovery_port: u16,
    /// Where discovery probes go (the LAN broadcast address).
    pub probe_targets: Vec<SocketAddr>,
    /// `android`, `windows`, `linux`…
    pub platform: String,
    pub tick: Duration,
    pub interval: Duration,
    pub retry_interval: Duration,
}

impl Config {
    fn for_app(db_path: PathBuf, blobs_dir: PathBuf) -> Self {
        Config {
            db_path,
            blobs_dir: Some(blobs_dir),
            listens: !cfg!(any(target_os = "android", target_os = "ios")),
            port: DEFAULT_SYNC_PORT,
            discovery_port: DEFAULT_SYNC_PORT,
            probe_targets: vec![SocketAddr::from((Ipv4Addr::BROADCAST, DEFAULT_SYNC_PORT))],
            platform: std::env::consts::OS.to_owned(),
            tick: TICK,
            interval: SYNC_INTERVAL,
            retry_interval: RETRY_INTERVAL,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Listening {
    port: u16,
    discovery_port: Option<u16>,
}

#[derive(Debug, Clone, Default)]
enum Phase {
    #[default]
    Closed,
    Waiting,
    Confirm(PairingDevice),
    Paired(PairingDevice),
    Failed(&'static str),
}

#[derive(Default)]
struct Pairing {
    open: bool,
    /// Bumped by every new code and by closing the dialog.
    generation: u64,
    /// Lent to the listener while it serves a connection.
    code: Option<PairingCode>,
    expires_at: Option<i64>,
    phase: Phase,
    answer: Option<bool>,
}

#[derive(Default)]
struct Inner {
    stop: bool,
    /// A linked (not unlinked) device exists.
    has_peers: bool,
    /// This device's id (a restore changes it).
    device_id: String,
    listening: Option<Listening>,
    listen_error: Option<&'static str>,
    pairing: Pairing,
    requested: Option<Trigger>,
    running: bool,
    last_round: Option<SyncSummary>,
    lease_request_until: Option<Instant>,
}

struct Shared {
    config: Config,
    host: Box<dyn Host>,
    /// One sync or pairing session at a time.
    session: Mutex<()>,
    inner: Mutex<Inner>,
    signal: Condvar,
}

/// Managed state: the listener and the automatic sync.
pub struct SyncRuntime {
    shared: Arc<Shared>,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

/// Starts sync (called once from `setup`, after `AppState`).
pub fn setup(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let state = app.state::<AppState>();
    let db_path = {
        let db = state.db.lock().map_err(|_| "database lock poisoned")?;
        // Device keys are created on first run (snow's key generator).
        Identity::load_or_create(&db)?;
        db.path()
            .map(Path::to_path_buf)
            .ok_or("database without file")?
    };
    let config = Config::for_app(db_path, state.blobs_dir.clone());
    app.manage(SyncRuntime::start(config, AppHost(app.handle().clone())));
    Ok(())
}

impl SyncRuntime {
    pub fn start(config: Config, host: impl Host) -> Self {
        let shared = Arc::new(Shared {
            config,
            host: Box::new(host),
            session: Mutex::new(()),
            inner: Mutex::new(Inner::default()),
            signal: Condvar::new(),
        });
        shared.refresh();
        let mut threads = Vec::new();
        let mut spawn = |name: &str, run: fn(Arc<Shared>)| {
            let shared = shared.clone();
            match std::thread::Builder::new()
                .name(name.to_owned())
                .spawn(move || run(shared))
            {
                Ok(handle) => threads.push(handle),
                Err(error) => eprintln!("opendocx sync: cannot start {name}: {error}"),
            }
        };
        if shared.config.listens {
            spawn("opendocx-sync-listener", listener_loop);
        }
        spawn("opendocx-sync-worker", worker_loop);
        SyncRuntime {
            shared,
            threads: Mutex::new(threads),
        }
    }

    /// Waits for the session in progress and keeps new ones from starting
    /// while the guard lives. Hold it while the database file is replaced
    /// (backup restore).
    pub fn pause(&self) -> MutexGuard<'_, ()> {
        self.shared.session()
    }

    /// Stops both threads and closes the port.
    pub fn shutdown(&self) {
        self.shared.lock().stop = true;
        self.shared.signal.notify_all();
        let threads =
            std::mem::take(&mut *self.threads.lock().unwrap_or_else(PoisonError::into_inner));
        for thread in threads {
            let _ = thread.join();
        }
    }
}

impl Drop for SyncRuntime {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Outcome of one sync round started here.
struct Round {
    summary: SyncSummary,
    /// Numbered-documents mark at the end of the round.
    issued_mark: Option<i64>,
    /// At least one computer answered.
    reached: bool,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, guard: MutexGuard<'a, Inner>, timeout: Duration) -> MutexGuard<'a, Inner> {
        match self.signal.wait_timeout(guard, timeout) {
            Ok((guard, _)) => guard,
            Err(poisoned) => poisoned.into_inner().0,
        }
    }

    /// Wakes the threads and tells the window. Call without holding `inner`.
    fn notify(&self) {
        self.signal.notify_all();
        self.host.changed();
    }

    fn session(&self) -> MutexGuard<'_, ()> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn session_within(&self, wait: Duration) -> Option<MutexGuard<'_, ()>> {
        let deadline = Instant::now() + wait;
        loop {
            match self.session.try_lock() {
                Ok(guard) => return Some(guard),
                Err(TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
                Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(TryLockError::WouldBlock) => return None,
            }
        }
    }

    fn should_listen(&self, inner: &Inner) -> bool {
        self.config.listens
            && !inner.stop
            && !self.host.is_locked()
            && (inner.pairing.open || inner.has_peers)
    }

    /// A connection of its own for one session.
    fn open_session_db(&self) -> CommandResult<(Db, Identity)> {
        let db = Db::open(&self.config.db_path)?;
        let identity = Identity::load_or_create(&db).map_err(fail)?;
        Ok((db, identity))
    }

    /// Re-reads linked devices and this device's id from the app's
    /// connection. Returns the numbered-documents mark.
    fn refresh(&self) -> Option<i64> {
        let mut seen = None;
        self.host.try_main_db(&mut |db| {
            if let (Ok(has), Ok(mark)) = (has_active_peers(db), issued_mark(db)) {
                seen = Some((has, mark, db.device_id().to_owned()));
            }
        });
        let (has, mark, device_id) = seen?;
        let changed = {
            let mut inner = self.lock();
            let changed = inner.has_peers != has;
            inner.has_peers = has;
            inner.device_id = device_id;
            changed
        };
        if changed {
            self.notify();
        }
        Some(mark)
    }

    fn lease_request_pending(&self) -> bool {
        self.lock()
            .lease_request_until
            .is_some_and(|until| Instant::now() < until)
    }

    // -------------------------------------------------------- pairing (server)

    fn start_pairing(
        &self,
        identity: Identity,
        name: String,
        hosts: Vec<IpAddr>,
    ) -> CommandResult<PairingInfo> {
        if !self.config.listens {
            return Err(CommandError::code("not_supported"));
        }
        let generation = {
            let mut inner = self.lock();
            let pairing = &mut inner.pairing;
            pairing.open = true;
            pairing.generation += 1;
            pairing.code = None;
            pairing.expires_at = None;
            pairing.phase = Phase::Waiting;
            pairing.answer = None;
            inner.listen_error = None;
            inner.pairing.generation
        };
        self.notify();
        let made = self.wait_listening().and_then(|port| {
            let code = PairingCode::new(&identity, &hosts, port, &name).map_err(fail)?;
            let expires_at = now_ms() as i64 + pairing::TOKEN_TTL.as_millis() as i64;
            let info = PairingInfo {
                code: code.uri().to_owned(),
                qr_svg: code.qr_svg().map_err(fail)?,
                addresses: hosts
                    .iter()
                    .filter(|ip| channel::is_private_peer(**ip))
                    .map(IpAddr::to_string)
                    .collect(),
                port,
                expires_at,
            };
            Ok((code, info))
        });
        let outcome = {
            let mut inner = self.lock();
            let pairing = &mut inner.pairing;
            if !pairing.open || pairing.generation != generation {
                Err(CommandError::code("pairing_not_open"))
            } else {
                match made {
                    Ok((code, info)) => {
                        pairing.code = Some(code);
                        pairing.expires_at = Some(info.expires_at);
                        Ok(info)
                    }
                    Err(error) => {
                        close_pairing(pairing);
                        Err(error)
                    }
                }
            }
        };
        self.notify();
        outcome
    }

    /// Waits until the listener has opened the port.
    fn wait_listening(&self) -> CommandResult<u16> {
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut inner = self.lock();
        loop {
            if let Some(listening) = inner.listening {
                return Ok(listening.port);
            }
            let now = Instant::now();
            if inner.listen_error.is_some() || inner.stop || now >= deadline {
                return Err(CommandError::code(if self.host.is_locked() {
                    "locked"
                } else {
                    "listener_failed"
                }));
            }
            inner = self.wait(inner, deadline - now);
        }
    }

    fn pairing_status(&self) -> PairingStatus {
        let inner = self.lock();
        let pairing = &inner.pairing;
        let expired = pairing.expires_at.is_some_and(|at| now_ms() as i64 >= at)
            || pairing.code.as_ref().is_some_and(|code| !code.is_usable());
        let (phase, device, error) = match &pairing.phase {
            Phase::Closed => ("closed", None, None),
            Phase::Waiting if expired => ("expired", None, None),
            Phase::Waiting => ("waiting", None, None),
            Phase::Confirm(device) => ("confirm", Some(device.clone()), None),
            Phase::Paired(device) => ("paired", Some(device.clone()), None),
            Phase::Failed(code) => ("failed", None, Some(*code)),
        };
        PairingStatus {
            phase,
            device,
            error,
            expires_at: pairing.expires_at,
        }
    }

    fn answer_pairing(&self, accept: bool) -> CommandResult<PairingStatus> {
        {
            let mut inner = self.lock();
            if !matches!(inner.pairing.phase, Phase::Confirm(_)) {
                return Err(CommandError::code("pairing_not_waiting"));
            }
            inner.pairing.answer = Some(accept);
        }
        self.notify();
        Ok(self.pairing_status())
    }

    fn stop_pairing(&self) {
        close_pairing(&mut self.lock().pairing);
        self.notify();
    }

    /// Asks the user «¿Vincular «…»?» and waits for the answer (listener
    /// thread, no database lock held).
    fn approve(&self, request: &PairRequest, generation: u64) -> bool {
        let deadline = Instant::now() + approval_wait();
        {
            let mut inner = self.lock();
            if !inner.pairing.open || inner.pairing.generation != generation {
                return false;
            }
            inner.pairing.phase = Phase::Confirm(PairingDevice::from(request));
            inner.pairing.answer = None;
        }
        self.notify();
        let mut inner = self.lock();
        loop {
            let current = inner.pairing.open && inner.pairing.generation == generation;
            if !current || inner.stop || self.host.is_locked() {
                return false;
            }
            if let Some(answer) = inner.pairing.answer.take() {
                return answer;
            }
            let now = Instant::now();
            if now >= deadline {
                inner.pairing.phase = Phase::Failed("pairing_timeout");
                return false;
            }
            inner = self.wait(inner, (deadline - now).min(IDLE));
        }
    }

    /// Notes what a served connection did.
    fn record_served(
        &self,
        outcome: &opendocx_sync::Result<Served>,
        code: Option<PairingCode>,
        generation: u64,
    ) {
        {
            let mut inner = self.lock();
            let current = inner.pairing.open && inner.pairing.generation == generation;
            if current && inner.pairing.code.is_none() {
                inner.pairing.code = code;
            }
            match outcome {
                Ok(Served::Paired(peer)) => {
                    inner.has_peers = true;
                    if current {
                        inner.pairing.phase = Phase::Paired(PairingDevice::from(peer));
                    }
                }
                Ok(Served::Synced { report, .. }) => {
                    if report.lease == LeaseMove::Received {
                        inner.lease_request_until = None;
                    }
                }
                Err(error) => {
                    let code = error.code();
                    if current
                        && PAIRING_FAILURES.contains(&code)
                        && !matches!(inner.pairing.phase, Phase::Failed(_))
                    {
                        inner.pairing.phase = Phase::Failed(code);
                    }
                }
            }
        }
        self.notify();
    }

    // --------------------------------------------------------- client side

    /// Pairs with the computer showing `code` (QR or pasted text).
    fn pair_with_code(&self, code: &str, device_name: &str) -> CommandResult<DeviceView> {
        if self.host.is_locked() {
            return Err(CommandError::code("locked"));
        }
        let offer = PairingOffer::parse(code).map_err(fail)?;
        let device = {
            let _session = self.session();
            let (mut db, identity) = self.open_session_db()?;
            let name = match device_name.trim() {
                "" => self::device_name(&db),
                name => name.to_owned(),
            };
            let me = DeviceInfo {
                name,
                platform: self.config.platform.clone(),
            };
            let peer = pairing::pair(&mut db, &identity, &offer, &me).map_err(fail)?;
            let holder = numbering::lease(db.conn())?.map(|lease| lease.holder_device);
            let registry = settings::device_registry(db.conn())?;
            device_view(&db, &peer, holder.as_deref(), &registry)?
        };
        {
            let mut inner = self.lock();
            inner.has_peers = true;
            // First sync right away.
            inner.requested = Some(Trigger::Paired);
        }
        self.notify();
        Ok(device)
    }

    /// Syncs with the linked computers (only `only`, if given). Phones are
    /// listed as `peer_initiates`: they connect by themselves.
    fn run_round(&self, trigger: Trigger, only: Option<&str>) -> CommandResult<Round> {
        if self.host.is_locked() {
            return Err(CommandError::code("locked"));
        }
        let _session = self.session();
        let (mut db, identity) = self.open_session_db()?;
        let registry = settings::device_registry(db.conn())?;
        let linked: Vec<Peer> = identity::peers(db.conn())
            .map_err(fail)?
            .into_iter()
            .filter(|peer| peer.revoked_at.is_none())
            .filter(|peer| only.is_none_or(|id| id == peer.device_id))
            // A device replaced by a restored copy only fails: not on its own.
            .filter(|peer| trigger.by_user() || replaced_by(&registry, &peer.device_id).is_none())
            .collect();
        let (targets, others): (Vec<Peer>, Vec<Peer>) =
            linked.into_iter().partition(|peer| listens(&peer.platform));
        let mut summary = SyncSummary {
            at: now_ms() as i64,
            trigger,
            devices: Vec::new(),
        };
        if targets.is_empty() && !trigger.by_user() {
            return Ok(Round {
                summary,
                issued_mark: issued_mark(&db).ok(),
                reached: false,
            });
        }
        self.lock().running = true;
        self.notify();

        let wanted: Vec<String> = targets.iter().map(|p| p.device_id.clone()).collect();
        let found = discover(&self.config.probe_targets, &wanted, DISCOVERY_WAIT);
        for peer in &targets {
            if self.host.is_locked() {
                break;
            }
            // A false discovery answer must not hide the computer: every
            // candidate address is tried until one passes the handshake.
            let addrs = candidates(found.get(&peer.device_id).copied(), &peer.last_addrs);
            let Some(opened) = session::open_any(&db, &identity, &peer.device_id, &addrs) else {
                summary.devices.push(PeerOutcome::new(peer, "unreachable"));
                continue;
            };
            let mut options = SyncOptions::new(self.config.blobs_dir.clone());
            options.want_lease = trigger == Trigger::Talonario;
            let synced = opened.and_then(|channel| {
                protocol::sync_over(&mut db, &peer.device_id, channel, &options)
            });
            let outcome = match synced {
                Ok(report) => PeerOutcome {
                    report: Some(report),
                    ..PeerOutcome::new(peer, "synced")
                },
                Err(error) => PeerOutcome {
                    code: Some(error.code().to_owned()),
                    ..PeerOutcome::new(peer, "failed")
                },
            };
            summary.devices.push(outcome);
        }
        summary.devices.extend(
            others
                .iter()
                .map(|peer| PeerOutcome::new(peer, "peer_initiates")),
        );
        let round = Round {
            reached: summary.devices.iter().any(|o| o.result == "synced"),
            issued_mark: issued_mark(&db).ok(),
            summary,
        };
        {
            let mut inner = self.lock();
            inner.running = false;
            inner.last_round = Some(round.summary.clone());
        }
        self.notify();
        Ok(round)
    }

    /// «Traer el talonario a este dispositivo».
    fn bring_talonario(&self, view: TalonarioView) -> CommandResult<&'static str> {
        if view.is_this_device {
            return Ok("already_holder");
        }
        let Some(holder) = view.holder_device_id else {
            return Err(CommandError::code("installation_missing"));
        };
        if !view.holder_linked {
            return Err(CommandError::code("holder_not_linked"));
        }
        if view.holder_listens {
            let round = self.run_round(Trigger::Talonario, Some(&holder))?;
            let outcome = round
                .summary
                .devices
                .into_iter()
                .find(|o| o.device_id == holder);
            return match outcome {
                Some(PeerOutcome {
                    result: "synced",
                    report: Some(report),
                    ..
                }) if report.lease == LeaseMove::Received => Ok("received"),
                Some(PeerOutcome {
                    result: "synced", ..
                }) => Ok("refused"),
                Some(PeerOutcome {
                    result: "failed",
                    code: Some(code),
                    ..
                }) => Err(CommandError::code(&code)),
                _ => Err(CommandError::code("holder_unreachable")),
            };
        }
        if self.config.listens {
            // The phone holds it: asked for when it next connects.
            self.lock().lease_request_until = Some(Instant::now() + LEASE_REQUEST_TTL);
            self.notify();
            return Ok("waiting");
        }
        Err(CommandError::code("holder_unreachable"))
    }
}

fn close_pairing(pairing: &mut Pairing) {
    pairing.open = false;
    pairing.generation += 1;
    pairing.code = None;
    pairing.expires_at = None;
    pairing.phase = Phase::Closed;
    pairing.answer = None;
}

// ------------------------------------------------------------- listener

struct Sockets {
    tcp: TcpListener,
    udp: Option<UdpSocket>,
    listening: Listening,
}

impl Sockets {
    fn open(config: &Config) -> std::io::Result<Sockets> {
        let any = Ipv4Addr::UNSPECIFIED;
        let tcp = TcpListener::bind((any, config.port)).or_else(|_| TcpListener::bind((any, 0)))?;
        tcp.set_nonblocking(true)?;
        let port = tcp.local_addr()?.port();
        // Without discovery, devices still reach the remembered address.
        let udp = UdpSocket::bind((any, config.discovery_port))
            .and_then(|udp| udp.set_nonblocking(true).map(|()| udp))
            .ok();
        let discovery_port = udp
            .as_ref()
            .and_then(|udp| udp.local_addr().ok())
            .map(|addr| addr.port());
        Ok(Sockets {
            tcp,
            udp,
            listening: Listening {
                port,
                discovery_port,
            },
        })
    }
}

fn listener_loop(shared: Arc<Shared>) {
    let mut sockets: Option<Sockets> = None;
    // Kept across connections: it holds the failed-handshake throttle.
    let mut server: Option<ServerState> = None;
    loop {
        let (want, device_id) = {
            let mut inner = shared.lock();
            if inner.stop {
                break;
            }
            if inner.pairing.open && shared.host.is_locked() {
                close_pairing(&mut inner.pairing);
            }
            (shared.should_listen(&inner), inner.device_id.clone())
        };
        if want != sockets.is_some() {
            let failed = if want {
                match Sockets::open(&shared.config) {
                    Ok(open) => {
                        let mut inner = shared.lock();
                        inner.listening = Some(open.listening);
                        inner.listen_error = None;
                        sockets = Some(open);
                        false
                    }
                    Err(error) => {
                        eprintln!("opendocx sync: cannot open the sync port: {error}");
                        shared.lock().listen_error = Some("listener_failed");
                        true
                    }
                }
            } else {
                sockets = None;
                shared.lock().listening = None;
                false
            };
            shared.notify();
            if failed {
                let inner = shared.lock();
                drop(shared.wait(inner, BIND_RETRY));
                continue;
            }
        }
        let Some(open) = &sockets else {
            let inner = shared.lock();
            if !inner.stop {
                drop(shared.wait(inner, IDLE));
            }
            continue;
        };
        if let Some(udp) = &open.udp {
            answer_probes(udp, &device_id, open.listening.port);
        }
        match open.tcp.accept() {
            Ok((stream, _)) => serve_connection(&shared, &mut server, stream),
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                let inner = shared.lock();
                if !inner.stop {
                    drop(shared.wait(inner, POLL));
                }
            }
            Err(_) => std::thread::sleep(POLL),
        }
    }
    drop(sockets);
    shared.lock().listening = None;
    shared.notify();
}

fn serve_connection(shared: &Shared, server: &mut Option<ServerState>, stream: TcpStream) {
    // Accepted sockets may inherit non-blocking mode (Windows).
    if shared.host.is_locked() || stream.set_nonblocking(false).is_err() {
        return;
    }
    let Some(_session) = shared.session_within(SESSION_WAIT) else {
        return;
    };
    let (want_lease, generation, code) = {
        let mut inner = shared.lock();
        if inner
            .lease_request_until
            .is_some_and(|until| Instant::now() >= until)
        {
            inner.lease_request_until = None;
        }
        let code = if inner.pairing.open {
            inner.pairing.code.take()
        } else {
            None
        };
        (
            inner.lease_request_until.is_some(),
            inner.pairing.generation,
            code,
        )
    };
    let (outcome, code) = serve_with(shared, server, stream, want_lease, code, generation);
    shared.record_served(&outcome, code, generation);
}

fn serve_with(
    shared: &Shared,
    server: &mut Option<ServerState>,
    stream: TcpStream,
    want_lease: bool,
    code: Option<PairingCode>,
    generation: u64,
) -> (opendocx_sync::Result<Served>, Option<PairingCode>) {
    let opened = Db::open(&shared.config.db_path)
        .map_err(opendocx_sync::Error::from)
        .and_then(|db| Identity::load_or_create(&db).map(|identity| (db, identity)));
    let (mut db, identity) = match opened {
        Ok(opened) => opened,
        Err(error) => return (Err(error), code),
    };
    let device = DeviceInfo {
        name: device_name(&db),
        platform: shared.config.platform.clone(),
    };
    let mut options = SyncOptions::new(shared.config.blobs_dir.clone());
    options.want_lease = want_lease;
    let state = server.get_or_insert_with(|| ServerState::new(device.clone(), options.clone()));
    state.device = device;
    state.options = options;
    state.pairing = code;
    let outcome = server::serve(&mut db, &identity, state, stream, &mut |request| {
        shared.approve(request, generation)
    });
    (outcome, state.pairing.take())
}

// ------------------------------------------------------------- worker

fn worker_loop(shared: Arc<Shared>) {
    let mut first = true;
    let mut next_due = SystemTime::now();
    let mut mark: Option<i64> = None;
    loop {
        let requested = {
            let mut inner = shared.lock();
            if inner.stop {
                return;
            }
            if inner.requested.is_none() {
                inner = shared.wait(inner, shared.config.tick);
            }
            if inner.stop {
                return;
            }
            inner.requested.take()
        };
        if shared.host.is_locked() {
            continue;
        }
        let mut trigger = requested;
        if let Some(now_mark) = shared.refresh() {
            if mark.is_some_and(|before| now_mark > before) {
                trigger = trigger.or(Some(Trigger::Issued));
            }
            mark = Some(now_mark);
        }
        let now = SystemTime::now();
        // Also due if the clock went back a long way.
        let due = now >= next_due
            || next_due
                .duration_since(now)
                .is_ok_and(|left| left > shared.config.retry_interval);
        if trigger.is_none() && due {
            trigger = Some(if first {
                Trigger::Start
            } else {
                Trigger::Timer
            });
        }
        let Some(trigger) = trigger else {
            continue;
        };
        first = false;
        let reached = match shared.run_round(trigger, None) {
            Ok(round) => {
                mark = round.issued_mark.or(mark);
                round.reached
            }
            Err(_) => false,
        };
        let wait = if reached {
            shared.config.interval
        } else {
            shared.config.retry_interval
        };
        next_due = SystemTime::now() + wait;
    }
}

// ------------------------------------------------------------- discovery

const DISCOVERY_VERSION: u32 = 1;
const MAX_DATAGRAM: usize = 1024;
const MAX_WANTED: usize = 16;

/// Plain UDP messages: they only say where to connect. Who answers is proved
/// by the Noise handshake that follows, never by these.
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "t")]
enum Discovery {
    /// Broadcast by a device looking for the computers it is linked with.
    #[serde(rename = "opendocx_probe")]
    Probe { v: u32, want: Vec<String> },
    /// A listening computer answering for itself.
    #[serde(rename = "opendocx_here")]
    Here { v: u32, id: String, port: u16 },
}

fn probe_packet(want: &[String]) -> Vec<u8> {
    let want = want.iter().take(MAX_WANTED).cloned().collect();
    serde_json::to_vec(&Discovery::Probe {
        v: DISCOVERY_VERSION,
        want,
    })
    .unwrap_or_default()
}

/// The answer to a probe: only on the local network, and only to a device
/// that asks for this one by id (no listing of computers to strangers).
fn answer(packet: &[u8], from: SocketAddr, device_id: &str, port: u16) -> Option<Vec<u8>> {
    if !channel::is_private_peer(from.ip()) || packet.len() > MAX_DATAGRAM || device_id.is_empty() {
        return None;
    }
    match serde_json::from_slice::<Discovery>(packet).ok()? {
        Discovery::Probe {
            v: DISCOVERY_VERSION,
            want,
        } if want.len() <= MAX_WANTED && want.iter().any(|id| id == device_id) => {
            serde_json::to_vec(&Discovery::Here {
                v: DISCOVERY_VERSION,
                id: device_id.to_owned(),
                port,
            })
            .ok()
        }
        _ => None,
    }
}

/// A computer's answer: its id and the address to connect to (the IP the
/// answer came from, never one written in it).
fn parse_here(packet: &[u8], from: SocketAddr) -> Option<(String, SocketAddr)> {
    if !channel::is_private_peer(from.ip()) || packet.len() > MAX_DATAGRAM {
        return None;
    }
    match serde_json::from_slice::<Discovery>(packet).ok()? {
        Discovery::Here {
            v: DISCOVERY_VERSION,
            id,
            port,
        } if port != 0 && !id.is_empty() && id.len() <= 64 => {
            Some((id, SocketAddr::new(from.ip(), port)))
        }
        _ => None,
    }
}

fn answer_probes(udp: &UdpSocket, device_id: &str, port: u16) {
    let mut buf = [0u8; MAX_DATAGRAM];
    for _ in 0..16 {
        let Ok((len, from)) = udp.recv_from(&mut buf) else {
            return;
        };
        if let Some(reply) = answer(&buf[..len], from, device_id, port) {
            let _ = udp.send_to(&reply, from);
        }
    }
}

/// Asks the local network where the `want`ed computers are.
fn discover(
    targets: &[SocketAddr],
    want: &[String],
    wait: Duration,
) -> HashMap<String, SocketAddr> {
    let mut found = HashMap::new();
    if targets.is_empty() || want.is_empty() {
        return found;
    }
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else {
        return found;
    };
    let _ = socket.set_broadcast(true);
    let probe = probe_packet(want);
    for target in targets {
        let _ = socket.send_to(&probe, target);
    }
    let deadline = Instant::now() + wait;
    let mut buf = [0u8; MAX_DATAGRAM];
    while found.len() < want.len() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() || socket.set_read_timeout(Some(left)).is_err() {
            break;
        }
        match socket.recv_from(&mut buf) {
            Ok((len, from)) => {
                if let Some((id, addr)) = parse_here(&buf[..len], from) {
                    if want.contains(&id) {
                        found.entry(id).or_insert(addr);
                    }
                }
            }
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                break;
            }
            // For example an ICMP "port unreachable" reported on Windows.
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    found
}

/// Where to try a device: the discovery answer, then the addresses it was
/// last reached at (a bare IP means the default port). Local network only.
fn candidates(found: Option<SocketAddr>, last_addrs: &[String]) -> Vec<SocketAddr> {
    let remembered = last_addrs.iter().filter_map(|text| {
        text.parse::<SocketAddr>().ok().or_else(|| {
            text.parse::<IpAddr>()
                .ok()
                .map(|ip| SocketAddr::new(ip, DEFAULT_SYNC_PORT))
        })
    });
    let mut out: Vec<SocketAddr> = Vec::new();
    for addr in found.into_iter().chain(remembered) {
        if channel::is_private_peer(addr.ip()) && addr.port() != 0 && !out.contains(&addr) {
            out.push(addr);
        }
    }
    out.truncate(MAX_CANDIDATES);
    out
}

/// This computer's local-network addresses for the pairing QR, most likely
/// first. Asks the routing table which local address would reach a private
/// destination: a UDP `connect` sends no packet.
pub fn local_addresses() -> Vec<IpAddr> {
    const ROUTES: [Ipv4Addr; 4] = [
        Ipv4Addr::new(192, 168, 1, 1),
        Ipv4Addr::new(192, 168, 0, 1),
        Ipv4Addr::new(10, 0, 0, 1),
        Ipv4Addr::new(172, 16, 0, 1),
    ];
    order_addresses(ROUTES.iter().filter_map(|destination| {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect((*destination, 9)).ok()?;
        socket.local_addr().ok().map(|addr| addr.ip())
    }))
}

/// Private, not loopback, no repeats; home networks (192.168.x.x) first.
fn order_addresses(addrs: impl IntoIterator<Item = IpAddr>) -> Vec<IpAddr> {
    let mut out: Vec<IpAddr> = Vec::new();
    for ip in addrs {
        if channel::is_private_peer(ip)
            && !ip.is_loopback()
            && !ip.is_unspecified()
            && !out.contains(&ip)
        {
            out.push(ip);
        }
    }
    out.sort_by_key(|ip| match ip {
        IpAddr::V4(v4) => match v4.octets() {
            [192, 168, ..] => 0,
            [10, ..] => 1,
            [172, ..] => 2,
            _ => 3,
        },
        IpAddr::V6(_) => 4,
    });
    out
}

// ------------------------------------------------------------- queries

fn has_active_peers(db: &Db) -> CoreResult<bool> {
    Ok(db.conn().query_row(
        "SELECT EXISTS (SELECT 1 FROM devices WHERE revoked_at IS NULL)",
        [],
        |row| row.get(0),
    )?)
}

/// Grows whenever a document gets its number (here or from a peer).
fn issued_mark(db: &Db) -> CoreResult<i64> {
    Ok(db.conn().query_row(
        "SELECT COALESCE(MAX(local_seq), 0) FROM documents WHERE number IS NOT NULL",
        [],
        |row| row.get(0),
    )?)
}

fn device_name(db: &Db) -> String {
    settings::device_registry(db.conn())
        .ok()
        .and_then(|registry| {
            registry
                .get(db.device_id())
                .map(|e| e.name.trim().to_owned())
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Dispositivo".to_owned())
}

/// The name of the device whose registry entry says it replaces `device_id`
/// (it restored a backup copy in its place).
fn replaced_by(registry: &DeviceRegistry, device_id: &str) -> Option<String> {
    registry
        .iter()
        .find(|(id, entry)| *id != device_id && entry.replaces.iter().any(|r| r == device_id))
        .map(|(_, entry)| entry.name.trim().to_owned())
        .map(|name| {
            if name.is_empty() {
                "Dispositivo".to_owned()
            } else {
                name
            }
        })
}

fn device_view(
    db: &Db,
    peer: &Peer,
    holder: Option<&str>,
    registry: &DeviceRegistry,
) -> CoreResult<DeviceView> {
    let (last_sync_at, last_error): (Option<i64>, Option<String>) = db.conn().query_row(
        "SELECT MAX(last_sync_at), MAX(last_error) FROM sync_state WHERE peer_device_id = ?1",
        [&peer.device_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(DeviceView {
        device_id: peer.device_id.clone(),
        name: peer.name.clone(),
        platform: peer.platform.clone(),
        tag: peer.tag.clone(),
        paired_at: peer.paired_at,
        last_seen_at: peer.last_seen_at,
        last_sync_at,
        last_error,
        holds_talonario: holder == Some(peer.device_id.as_str()),
        listens: listens(&peer.platform),
        replaced_by: replaced_by(registry, &peer.device_id),
    })
}

fn linked_devices(db: &Db) -> CommandResult<Vec<DeviceView>> {
    let holder = numbering::lease(db.conn())?.map(|lease| lease.holder_device);
    let registry = settings::device_registry(db.conn())?;
    let peers = identity::peers(db.conn()).map_err(fail)?;
    let mut out = Vec::new();
    for peer in peers.iter().filter(|peer| peer.revoked_at.is_none()) {
        out.push(device_view(db, peer, holder.as_deref(), &registry)?);
    }
    Ok(out)
}

fn talonario_view(db: &Db, request_pending: bool) -> CommandResult<TalonarioView> {
    let Some(lease) = numbering::lease(db.conn())? else {
        return Ok(TalonarioView {
            holder_device_id: None,
            holder_name: None,
            is_this_device: false,
            holder_linked: false,
            holder_listens: false,
            series_suffix: String::new(),
            epoch: 0,
            request_pending: false,
        });
    };
    let registry = settings::device_registry(db.conn())?;
    // A holder replaced by a restored copy cannot hand the talonario over.
    let peer = identity::peer(db.conn(), &lease.holder_device)
        .map_err(fail)?
        .filter(|peer| peer.revoked_at.is_none())
        .filter(|peer| replaced_by(&registry, &peer.device_id).is_none());
    let holder_name = registry
        .get(&lease.holder_device)
        .map(|entry| entry.name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .or_else(|| peer.as_ref().map(|peer| peer.name.clone()));
    let is_this_device = lease.holder_device == db.device_id();
    Ok(TalonarioView {
        holder_name,
        is_this_device,
        holder_linked: peer.is_some(),
        holder_listens: peer.as_ref().is_some_and(|peer| listens(&peer.platform)),
        holder_device_id: Some(lease.holder_device),
        series_suffix: lease.series_suffix,
        epoch: lease.epoch,
        request_pending: request_pending && !is_this_device,
    })
}

fn confirmation_matches(typed: &str) -> bool {
    typed.trim().to_uppercase() == RECOVERY_WORD
}

// ------------------------------------------------------------- commands

fn ensure_unlocked(state: &AppState) -> CommandResult<()> {
    if state.locked.load(Ordering::SeqCst) {
        Err(CommandError::code("locked"))
    } else {
        Ok(())
    }
}

/// Runs network work off the main thread.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> CommandResult<T> + Send + 'static,
) -> CommandResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| CommandError::code("internal"))?
}

/// «Vincular móvil»: opens the port and makes a new single-use code
/// (also «Generar otro código»).
#[tauri::command]
pub async fn sync_start_pairing(
    state: State<'_, AppState>,
    sync: State<'_, SyncRuntime>,
) -> CommandResult<PairingInfo> {
    let (identity, name) = {
        let db = open_db(&state)?;
        if settings::installation_id(db.conn())?.is_none() {
            return Err(CommandError::code("installation_missing"));
        }
        (
            Identity::load_or_create(&db).map_err(fail)?,
            device_name(&db),
        )
    };
    let shared = sync.shared.clone();
    blocking(move || shared.start_pairing(identity, name, local_addresses())).await
}

#[tauri::command]
pub fn sync_pairing_status(sync: State<'_, SyncRuntime>) -> CommandResult<PairingStatus> {
    Ok(sync.shared.pairing_status())
}

/// Answer to «¿Vincular «…»?».
#[tauri::command]
pub fn sync_answer_pairing(
    state: State<'_, AppState>,
    sync: State<'_, SyncRuntime>,
    accept: bool,
) -> CommandResult<PairingStatus> {
    ensure_unlocked(&state)?;
    sync.shared.answer_pairing(accept)
}

/// The dialog was closed: the code stops working; the port closes if no
/// device is linked.
#[tauri::command]
pub fn sync_stop_pairing(sync: State<'_, SyncRuntime>) -> CommandResult<()> {
    sync.shared.stop_pairing();
    Ok(())
}

/// Phone (or a second computer): pairs with the code read from the QR or pasted.
#[tauri::command]
pub async fn sync_pair_with_code(
    state: State<'_, AppState>,
    sync: State<'_, SyncRuntime>,
    code: String,
    device_name: String,
) -> CommandResult<DeviceView> {
    ensure_unlocked(&state)?;
    let shared = sync.shared.clone();
    blocking(move || shared.pair_with_code(&code, &device_name)).await
}

/// «Dispositivos vinculados».
#[tauri::command]
pub fn sync_devices(state: State<'_, AppState>) -> CommandResult<Vec<DeviceView>> {
    linked_devices(&*open_db(&state)?)
}

/// «Desvincular»: the device can no longer connect; pairing again needs a
/// new code. Data already on it stays there.
#[tauri::command]
pub fn sync_unlink_device(
    state: State<'_, AppState>,
    sync: State<'_, SyncRuntime>,
    device_id: String,
) -> CommandResult<Unlinked> {
    let mut db = open_db(&state)?;
    let linked = identity::peer(db.conn(), &device_id)
        .map_err(fail)?
        .is_some_and(|peer| peer.revoked_at.is_none());
    if !linked {
        return Err(CommandError::code("device_not_found"));
    }
    let held_talonario =
        numbering::lease(db.conn())?.is_some_and(|lease| lease.holder_device == device_id);
    identity::revoke(db.conn(), &device_id).map_err(fail)?;
    db.write(|tx| audit::record(tx, "unpair", Some(&device_id), serde_json::json!({})))?;
    let has_peers = has_active_peers(&db)?;
    drop(db);
    sync.shared.lock().has_peers = has_peers;
    sync.shared.notify();
    Ok(Unlinked { held_talonario })
}

/// «Sincronizar».
#[tauri::command]
pub async fn sync_now(
    state: State<'_, AppState>,
    sync: State<'_, SyncRuntime>,
) -> CommandResult<SyncSummary> {
    ensure_unlocked(&state)?;
    let shared = sync.shared.clone();
    blocking(move || {
        shared
            .run_round(Trigger::Manual, None)
            .map(|round| round.summary)
    })
    .await
}

#[tauri::command]
pub fn sync_status(
    state: State<'_, AppState>,
    sync: State<'_, SyncRuntime>,
) -> CommandResult<SyncStatus> {
    let (devices, last_sync_at, unread) = {
        let db = open_db(&state)?;
        let devices = linked_devices(&db)?;
        let last = devices.iter().filter_map(|d| d.last_sync_at).max();
        let unread: Vec<merge::Quarantined> = merge::quarantined(db.conn())
            .map_err(fail)?
            .into_iter()
            .filter(|alert| !alert.seen)
            .collect();
        (devices.len(), last, unread)
    };
    let pending = sync.shared.lease_request_pending();
    let inner = sync.shared.lock();
    Ok(SyncStatus {
        listening: inner.listening.is_some(),
        port: inner.listening.map(|l| l.port),
        discovery_port: inner.listening.and_then(|l| l.discovery_port),
        listen_error: inner.listen_error,
        running: inner.running,
        devices,
        last_sync_at,
        last_round: inner.last_round.clone(),
        unread_alerts: unread.len(),
        blocking_alerts: unread.iter().filter(|a| a.blocks_issuing()).count(),
        talonario_request_pending: pending,
    })
}

/// Who holds the talonario (home screen, «Emitir»).
#[tauri::command]
pub fn sync_talonario(
    state: State<'_, AppState>,
    sync: State<'_, SyncRuntime>,
) -> CommandResult<TalonarioView> {
    talonario_view(&*open_db(&state)?, sync.shared.lease_request_pending())
}

/// «Traer el talonario a este dispositivo».
#[tauri::command]
pub async fn sync_bring_talonario(
    state: State<'_, AppState>,
    sync: State<'_, SyncRuntime>,
) -> CommandResult<TalonarioMove> {
    let view = talonario_view(&*open_db(&state)?, sync.shared.lease_request_pending())?;
    let shared = sync.shared.clone();
    let result = blocking(move || shared.bring_talonario(view)).await?;
    let talonario = talonario_view(&*open_db(&state)?, sync.shared.lease_request_pending())?;
    Ok(TalonarioMove { result, talonario })
}

/// Stops waiting for the phone to hand the talonario over.
#[tauri::command]
pub fn sync_cancel_talonario_request(
    state: State<'_, AppState>,
    sync: State<'_, SyncRuntime>,
) -> CommandResult<TalonarioView> {
    sync.shared.lock().lease_request_until = None;
    sync.shared.notify();
    talonario_view(&*open_db(&state)?, false)
}

/// «Recuperar el talonario» (the holder is lost): needs [`RECOVERY_WORD`]
/// typed. The lost device is unlinked and a new series starts.
#[tauri::command]
pub fn sync_recover_talonario(
    state: State<'_, AppState>,
    sync: State<'_, SyncRuntime>,
    confirmation: String,
) -> CommandResult<TalonarioView> {
    if !confirmation_matches(&confirmation) {
        return Err(CommandError::code("confirmation_mismatch"));
    }
    let mut db = open_db(&state)?;
    let name = device_name(&db);
    lease::recover(&mut db, &name).map_err(fail)?;
    let has_peers = has_active_peers(&db)?;
    {
        let mut inner = sync.shared.lock();
        inner.has_peers = has_peers;
        inner.lease_request_until = None;
    }
    sync.shared.notify();
    talonario_view(&db, false)
}

/// What «Recuperar el talonario» would open: the first numbers of the new
/// invoice series, shown before the user confirms.
#[derive(Debug, Serialize)]
pub struct RecoveryPreview {
    pub series_suffix: String,
    pub first: String,
    pub second: String,
}

fn recovery_preview(db: &Db, today: &str) -> CommandResult<RecoveryPreview> {
    let series_suffix = lease::recovery_suffix(db.conn(), db.device_id()).map_err(fail)?;
    let series = numbering::series_code(DocKind::Factura, &series_suffix, "");
    let year = dates::year(today);
    let next = numbering::peek_number(db.conn(), &series, year)?;
    Ok(RecoveryPreview {
        first: numbering::display_number(&series, year, next),
        second: numbering::display_number(&series, year, next + 1),
        series_suffix,
    })
}

#[tauri::command]
pub fn sync_recovery_preview(state: State<'_, AppState>) -> CommandResult<RecoveryPreview> {
    recovery_preview(&*open_db(&state)?, &dates::today_local())
}

/// Unread sync alerts, newest first.
#[tauri::command]
pub fn sync_alerts(state: State<'_, AppState>) -> CommandResult<Vec<SyncAlert>> {
    let db = open_db(&state)?;
    let registry = settings::device_registry(db.conn())?;
    let peers = identity::peers(db.conn()).map_err(fail)?;
    let name_of = |id: &str| {
        registry
            .get(id)
            .map(|entry| entry.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| {
                peers
                    .iter()
                    .find(|p| p.device_id == id)
                    .map(|p| p.name.clone())
            })
    };
    Ok(merge::quarantined(db.conn())
        .map_err(fail)?
        .into_iter()
        .filter(|alert| !alert.seen)
        .map(|alert| SyncAlert {
            device_name: name_of(&alert.peer),
            blocking: alert.blocks_issuing(),
            id: alert.id,
            at: alert.at,
            device_id: alert.peer,
            table: alert.table_name,
            reason: alert.reason,
            display_number: alert.display_number,
        })
        .collect())
}

/// The user read the alert (issuing invoices waits for all of them).
#[tauri::command]
pub fn sync_mark_alert_read(
    state: State<'_, AppState>,
    sync: State<'_, SyncRuntime>,
    id: i64,
) -> CommandResult<()> {
    merge::mark_seen(open_db(&state)?.conn(), id).map_err(fail)?;
    sync.shared.notify();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn json(error: CommandError) -> serde_json::Value {
        serde_json::to_value(&error).unwrap()
    }

    #[test]
    fn sync_errors_reach_the_ui_as_stable_codes() {
        use opendocx_sync::Error as E;
        assert_eq!(
            json(fail(E::Protocol("bad_frame"))),
            serde_json::json!({ "code": "protocol", "reason": "bad_frame" })
        );
        assert_eq!(
            json(fail(E::Refused("join_refused"))),
            serde_json::json!({ "code": "join_refused" })
        );
        assert_eq!(json(fail(E::Handshake))["code"], "handshake_failed");
        let lease = E::Core(opendocx_core::error::Error::LeaseNotHeld {
            holder: "movil".into(),
        });
        assert_eq!(
            json(fail(lease)),
            serde_json::json!({ "code": "lease_not_held", "holder": "movil" })
        );
        assert!(confirmation_matches(" recuperar "));
        assert!(!confirmation_matches("RECUPERA"));
    }

    #[test]
    fn discovery_answers_only_local_probes_for_this_device() {
        let lan: SocketAddr = "192.168.1.30:40000".parse().unwrap();
        let internet: SocketAddr = "8.8.8.8:40000".parse().unwrap();
        let probe = probe_packet(&["pc-1".into(), "pc-2".into()]);
        let reply = answer(&probe, lan, "pc-1", 50000).unwrap();
        let pc: SocketAddr = "192.168.1.20:47615".parse().unwrap();
        assert_eq!(
            parse_here(&reply, pc),
            Some(("pc-1".into(), "192.168.1.20:50000".parse().unwrap())),
            "the address is where the answer came from, the port is the one announced"
        );
        assert_eq!(answer(&probe, internet, "pc-1", 50000), None);
        assert_eq!(answer(&probe, lan, "pc-3", 50000), None, "not asked for");
        assert_eq!(answer(b"{\"t\":\"x\"}", lan, "pc-1", 50000), None);
        assert_eq!(
            answer(&reply, lan, "pc-1", 50000),
            None,
            "answers are not probes"
        );
        assert_eq!(parse_here(&reply, internet), None);
        assert_eq!(parse_here(&probe, pc), None);
    }

    #[test]
    fn qr_addresses_and_reconnect_candidates_stay_on_the_local_network() {
        let ips = [
            "10.8.0.2",
            "8.8.8.8",
            "192.168.1.20",
            "127.0.0.1",
            "192.168.1.20",
            "172.17.0.1",
            "169.254.1.2",
        ]
        .map(|ip| ip.parse::<IpAddr>().unwrap());
        let ordered: Vec<String> = order_addresses(ips).iter().map(IpAddr::to_string).collect();
        assert_eq!(
            ordered,
            ["192.168.1.20", "10.8.0.2", "172.17.0.1", "169.254.1.2"]
        );
        for ip in local_addresses() {
            assert!(channel::is_private_peer(ip) && !ip.is_loopback(), "{ip}");
        }
        let found = Some("192.168.1.21:50000".parse().unwrap());
        let remembered = [
            "192.168.1.20:47615",
            "192.168.1.21",
            "8.8.8.8:47615",
            "nonsense",
            "192.168.1.21:50000",
        ]
        .map(String::from);
        let tried: Vec<String> = candidates(found, &remembered)
            .iter()
            .map(SocketAddr::to_string)
            .collect();
        assert_eq!(
            tried,
            [
                "192.168.1.21:50000",
                "192.168.1.20:47615",
                "192.168.1.21:47615"
            ]
        );
    }

    #[test]
    fn the_recovery_preview_shows_the_new_series() {
        let mut db = Db::open_in_memory().unwrap();
        db.write(|tx| {
            settings::initialize_installation(tx, "PC de prueba")?;
            // The lease is held by another (lost) device.
            tx.execute("UPDATE lease SET holder_device = 'movil-perdido'", [])?;
            Ok(())
        })
        .unwrap();
        let preview = recovery_preview(&db, "2026-12-12").unwrap();
        assert_eq!(preview.series_suffix, "B");
        assert_eq!(
            (preview.first.as_str(), preview.second.as_str()),
            ("B-2026-001", "B-2026-002")
        );
    }

    #[test]
    fn a_device_replaced_by_a_restored_copy_is_named() {
        use opendocx_core::model::DeviceEntry;
        let mut registry = DeviceRegistry::new();
        registry.insert(
            "pc-viejo".into(),
            DeviceEntry {
                name: "PC de casa".into(),
                ..DeviceEntry::default()
            },
        );
        registry.insert(
            "pc-nuevo".into(),
            DeviceEntry {
                name: "PC de casa (restaurado)".into(),
                tag: "J".into(),
                replaces: vec!["instalacion-limpia".into(), "pc-viejo".into()],
            },
        );
        assert_eq!(
            replaced_by(&registry, "pc-viejo").as_deref(),
            Some("PC de casa (restaurado)")
        );
        assert_eq!(replaced_by(&registry, "pc-nuevo"), None);
        assert_eq!(replaced_by(&registry, "movil"), None);
    }

    struct TestHost {
        locked: Arc<AtomicBool>,
        db: Mutex<Db>,
    }

    impl Host for TestHost {
        fn is_locked(&self) -> bool {
            self.locked.load(Ordering::SeqCst)
        }
        fn try_main_db(&self, f: &mut dyn FnMut(&Db)) {
            if let Ok(db) = self.db.try_lock() {
                f(&db);
            }
        }
        fn changed(&self) {}
    }

    fn device(
        path: &Path,
        listens: bool,
        platform: &str,
        probe: Vec<SocketAddr>,
    ) -> (SyncRuntime, Arc<AtomicBool>) {
        let config = Config {
            db_path: path.to_path_buf(),
            blobs_dir: None,
            listens,
            port: 0,
            discovery_port: 0,
            probe_targets: probe,
            platform: platform.into(),
            tick: Duration::from_millis(50),
            interval: Duration::from_secs(3600),
            retry_interval: Duration::from_secs(3600),
        };
        let locked = Arc::new(AtomicBool::new(false));
        let host = TestHost {
            locked: locked.clone(),
            db: Mutex::new(Db::open(path).unwrap()),
        };
        (SyncRuntime::start(config, host), locked)
    }

    fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(15);
        while !done() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn listening(runtime: &SyncRuntime) -> Option<Listening> {
        runtime.shared.lock().listening
    }

    #[test]
    fn pairs_and_syncs_in_the_background_and_closes_the_port_while_locked() {
        let dir = std::env::temp_dir().join(format!(
            "opendocx-sync-test-{}-{}",
            std::process::id(),
            now_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let (pc_path, phone_path) = (dir.join("pc.sqlite3"), dir.join("phone.sqlite3"));
        let pc_identity = {
            let mut db = Db::open(&pc_path).unwrap();
            db.write(|tx| settings::initialize_installation(tx, "PC de prueba"))
                .unwrap();
            Identity::load_or_create(&db).unwrap()
        };
        let (pc, pc_lock) = device(&pc_path, true, "linux", Vec::new());
        std::thread::sleep(Duration::from_millis(200));
        assert!(
            listening(&pc).is_none(),
            "nothing linked, no dialog: closed"
        );

        // «Vincular móvil» opens the port; the phone pastes the code.
        let loopback = vec![IpAddr::V4(Ipv4Addr::LOCALHOST)];
        let info = pc
            .shared
            .start_pairing(pc_identity, "PC de prueba".into(), loopback)
            .unwrap();
        assert!(info.qr_svg.contains("<svg") && info.code.starts_with("opendocx://pair?"));
        let udp = listening(&pc).unwrap().discovery_port.unwrap();
        let (phone, phone_lock) = device(
            &phone_path,
            false,
            "android",
            vec![SocketAddr::from((Ipv4Addr::LOCALHOST, udp))],
        );
        let shared = phone.shared.clone();
        let code = info.code.clone();
        let pairing = std::thread::spawn(move || shared.pair_with_code(&code, "Móvil de prueba"));
        wait_until("«¿Vincular…?»", || {
            pc.shared.pairing_status().phase == "confirm"
        });
        let asking = pc.shared.pairing_status().device.unwrap();
        assert_eq!(
            (asking.name.as_str(), asking.platform.as_str()),
            ("Móvil de prueba", "android")
        );
        pc.shared.answer_pairing(true).unwrap();
        let linked = pairing.join().unwrap().unwrap();
        assert_eq!(linked.name, "PC de prueba");
        assert!(linked.holds_talonario && linked.listens);
        wait_until("paired", || pc.shared.pairing_status().phase == "paired");
        pc.shared.stop_pairing();
        assert_eq!(pc.shared.pairing_status().phase, "closed");

        // «Sincronizar» on the phone reaches the PC (discovery or remembered address).
        let round = phone.shared.run_round(Trigger::Manual, None).unwrap();
        assert_eq!(round.summary.devices.len(), 1);
        assert_eq!(
            round.summary.devices[0].result, "synced",
            "{:?}",
            round.summary
        );
        assert!(round.reached);
        // On the PC, the phone starts the sync itself.
        let round = pc.shared.run_round(Trigger::Manual, None).unwrap();
        assert_eq!(round.summary.devices[0].result, "peer_initiates");
        // The phone now sees the PC's talonario.
        let view = talonario_view(&Db::open(&phone_path).unwrap(), false).unwrap();
        assert_eq!(view.holder_name.as_deref(), Some("PC de prueba"));
        assert!(!view.is_this_device && view.holder_linked && view.holder_listens);

        // Locking the PC closes the port: the phone cannot reach it.
        pc_lock.store(true, Ordering::SeqCst);
        wait_until("port closed", || listening(&pc).is_none());
        let round = phone.shared.run_round(Trigger::Manual, None).unwrap();
        assert_eq!(round.summary.devices[0].result, "unreachable");
        pc_lock.store(false, Ordering::SeqCst);
        wait_until("port open again", || listening(&pc).is_some());
        // A locked phone does not sync at all.
        phone_lock.store(true, Ordering::SeqCst);
        let refused = phone.shared.run_round(Trigger::Manual, None).err().unwrap();
        assert_eq!(json(refused)["code"], "locked");

        drop(phone);
        drop(pc);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
