//! Desktop side: handles one incoming connection (pairing or sync session).
//! The listener loop and its lifecycle live in the app (task 3.8).

use crate::channel::{self, Mode};
use crate::error::{Error, Result};
use crate::identity::{Identity, Peer};
use crate::pairing::{self, DeviceInfo, PairRequest, PairingCode};
use crate::protocol::{self, SyncOptions, SyncReport};
use crate::session;
use opendocx_core::db::Db;
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// After this many failed handshakes in a row the server stops answering…
pub const MAX_FAILED_HANDSHAKES: u32 = 5;
/// …for this long.
pub const FAILURE_PAUSE: Duration = Duration::from_secs(60);

/// Slows down guessing: a pause after [`MAX_FAILED_HANDSHAKES`] failures.
#[derive(Debug, Default)]
pub struct Throttle {
    failures: u32,
    paused_until: Option<Instant>,
}

impl Throttle {
    pub fn is_paused(&self, now: Instant) -> bool {
        self.paused_until.is_some_and(|until| now < until)
    }

    pub fn record(&mut self, handshake_failed: bool, now: Instant) {
        if !handshake_failed {
            self.failures = 0;
            return;
        }
        self.failures += 1;
        if self.failures >= MAX_FAILED_HANDSHAKES {
            self.failures = 0;
            self.paused_until = Some(now + FAILURE_PAUSE);
        }
    }
}

/// What the server keeps between connections.
pub struct ServerState {
    /// This device, as shown to devices that pair.
    pub device: DeviceInfo,
    /// The code shown in "Vincular móvil", while that dialog is open.
    pub pairing: Option<PairingCode>,
    pub throttle: Throttle,
    /// Handshake time limit ([`channel::HANDSHAKE_TIMEOUT`]; shorter in tests).
    pub handshake_timeout: Duration,
    pub options: SyncOptions,
}

impl ServerState {
    pub fn new(device: DeviceInfo, options: SyncOptions) -> Self {
        ServerState {
            device,
            options,
            pairing: None,
            throttle: Throttle::default(),
            handshake_timeout: channel::HANDSHAKE_TIMEOUT,
        }
    }
}

/// What a connection did.
#[derive(Debug)]
pub enum Served {
    Paired(Peer),
    /// A sync session with this paired device ended.
    Synced {
        peer: String,
        report: SyncReport,
    },
}

/// Handles one accepted connection to the end (one session at a time).
/// Peers outside the local network are refused before reading anything, and
/// nobody is answered during a pause after repeated failed handshakes.
/// `approve` asks the user "¿Vincular «…»?" when a device pairs.
pub fn serve(
    db: &mut Db,
    identity: &Identity,
    state: &mut ServerState,
    stream: TcpStream,
    approve: &mut dyn FnMut(&PairRequest) -> bool,
) -> Result<Served> {
    if state.throttle.is_paused(Instant::now()) {
        return Err(Error::Refused("paused"));
    }
    let peer = stream.peer_addr()?;
    if !channel::is_private_peer(peer.ip()) {
        return Err(Error::Refused("not_local_network"));
    }
    let outcome = serve_inner(db, identity, state, stream, approve);
    let failed = matches!(outcome, Err(Error::Handshake | Error::Timeout));
    state.throttle.record(failed, Instant::now());
    outcome
}

fn serve_inner(
    db: &mut Db,
    identity: &Identity,
    state: &mut ServerState,
    stream: TcpStream,
    approve: &mut dyn FnMut(&PairRequest) -> bool,
) -> Result<Served> {
    channel::prepare(&stream, state.handshake_timeout)?;
    let incoming = channel::read_prelude(stream)?;
    match incoming.prelude.mode {
        Mode::Pair => {
            let Some(code) = state.pairing.as_mut() else {
                return Err(Error::Handshake);
            };
            let peer = pairing::accept(db, identity, code, &state.device, incoming, approve)?;
            Ok(Served::Paired(peer))
        }
        Mode::Sync => {
            let accepted = session::accept(db, identity, incoming)?;
            let (peer, report) = protocol::serve(db, accepted, &state.options)?;
            Ok(Served::Synced { peer, report })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_failures_pause_the_server() {
        let start = Instant::now();
        let mut throttle = Throttle::default();
        for _ in 0..MAX_FAILED_HANDSHAKES - 1 {
            throttle.record(true, start);
        }
        throttle.record(false, start);
        throttle.record(true, start);
        assert!(!throttle.is_paused(start), "a success resets the count");
        for _ in 0..MAX_FAILED_HANDSHAKES {
            throttle.record(true, start);
        }
        assert!(throttle.is_paused(start + Duration::from_secs(59)));
        assert!(!throttle.is_paused(start + FAILURE_PAUSE));
    }
}
