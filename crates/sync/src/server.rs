//! Desktop side: handles one incoming connection (pairing or sync session).
//! The listener loop and its lifecycle live in the app (task 3.8).

use crate::channel::{self, Mode};
use crate::error::{Error, Result};
use crate::identity::{Identity, Peer};
use crate::pairing::{self, DeviceInfo, PairRequest, PairingCode};
use opendocx_core::db::Db;
use std::net::TcpStream;

/// What the server keeps between connections.
pub struct ServerState {
    /// This device, as shown to devices that pair.
    pub device: DeviceInfo,
    /// The code shown in "Vincular móvil", while that dialog is open.
    pub pairing: Option<PairingCode>,
}

impl ServerState {
    pub fn new(device: DeviceInfo) -> Self {
        ServerState {
            device,
            pairing: None,
        }
    }
}

/// What a connection did.
#[derive(Debug)]
pub enum Served {
    Paired(Peer),
}

/// Handles one accepted connection to the end. Peers outside the local
/// network are refused before reading anything. `approve` asks the user
/// "¿Vincular «…»?" when a device pairs.
pub fn serve(
    db: &mut Db,
    identity: &Identity,
    state: &mut ServerState,
    stream: TcpStream,
    approve: &mut dyn FnMut(&PairRequest) -> bool,
) -> Result<Served> {
    let peer = stream.peer_addr()?;
    if !channel::is_private_peer(peer.ip()) {
        return Err(Error::Refused("not_local_network"));
    }
    channel::prepare(&stream)?;
    let incoming = channel::read_prelude(stream)?;
    match incoming.prelude.mode {
        Mode::Pair => {
            let Some(code) = state.pairing.as_mut() else {
                return Err(Error::Handshake);
            };
            let peer = pairing::accept(db, identity, code, &state.device, incoming, approve)?;
            Ok(Served::Paired(peer))
        }
        Mode::Sync => Err(Error::Handshake),
    }
}
