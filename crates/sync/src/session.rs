//! Sessions between paired devices (docs/PLAN.md §6): clear prelude
//! `{v, mode, client device_id}` (also the Noise prologue), then
//! `Noise_KKpsk2` with both stored static keys and `psk = S`. A device that
//! is unknown, unlinked, or holds another key or PSK fails the handshake.

use crate::channel::{self, Channel, Incoming, Mode, SESSION_PARAMS};
use crate::error::{Error, Result};
use crate::identity::{self, Identity};
use opendocx_core::db::Db;
use std::net::{SocketAddr, TcpStream};

/// Client: opens a session with the paired device `peer_device_id`.
pub fn open(
    db: &Db,
    identity: &Identity,
    peer_device_id: &str,
    mut stream: TcpStream,
) -> Result<Channel> {
    let keys =
        identity::peer_keys(db.conn(), peer_device_id)?.ok_or(Error::Refused("not_paired"))?;
    channel::prepare(&stream, channel::HANDSHAKE_TIMEOUT)?;
    let prologue = channel::send_prelude(&mut stream, Mode::Sync, identity.device_id())?;
    let state = snow::Builder::new(SESSION_PARAMS.parse()?)
        .local_private_key(identity.private_key())?
        .remote_public_key(&keys.static_pubkey)?
        .psk(2, &keys.psk)?
        .prologue(&prologue)?
        .build_initiator()?;
    let state = channel::handshake(&mut stream, state, |_| Ok(()))?;
    Channel::new(stream, state)
}

/// Client: opens a session with `peer_device_id` at the first of `addrs`
/// that proves to be it. Anyone on the network can answer discovery or sit
/// on an old address, so a failed connection or handshake moves on to the
/// next address. `None` if no address accepted a connection; otherwise the
/// channel or the last error.
pub fn open_any(
    db: &Db,
    identity: &Identity,
    peer_device_id: &str,
    addrs: &[SocketAddr],
) -> Option<Result<Channel>> {
    let mut last = None;
    for addr in addrs {
        let Ok(stream) = TcpStream::connect_timeout(addr, channel::CONNECT_TIMEOUT) else {
            continue;
        };
        match open(db, identity, peer_device_id, stream) {
            Ok(channel) => return Some(Ok(channel)),
            // Not paired here (refused before any network use): no address helps.
            Err(Error::Refused(code)) => return Some(Err(Error::Refused(code))),
            Err(error) => last = Some(Err(error)),
        }
    }
    last
}

/// An answered session: the channel, the client's device id and its first
/// message.
pub struct Accepted {
    pub channel: Channel,
    pub peer: String,
    pub first: Vec<u8>,
}

/// Server: answers a session whose prelude was read. The client proves it
/// knows the PSK only with its first message, so that message is read here:
/// until it decrypts, any failure counts as a failed handshake.
pub(crate) fn accept(db: &Db, identity: &Identity, incoming: Incoming) -> Result<Accepted> {
    let Incoming {
        mut stream,
        prelude,
        prologue,
    } = incoming;
    // Unknown or unlinked: hang up without saying why.
    let keys = identity::peer_keys(db.conn(), &prelude.device_id)?.ok_or(Error::Handshake)?;
    let state = snow::Builder::new(SESSION_PARAMS.parse()?)
        .local_private_key(identity.private_key())?
        .remote_public_key(&keys.static_pubkey)?
        .psk(2, &keys.psk)?
        .prologue(&prologue)?
        .build_responder()?;
    let state = channel::handshake(&mut stream, state, |_| Ok(()))?;
    let mut channel = Channel::new(stream, state)?;
    let first = channel.recv().map_err(|error| match error {
        Error::Timeout => Error::Timeout,
        _ => Error::Handshake,
    })?;
    Ok(Accepted {
        channel,
        peer: prelude.device_id,
        first,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{NewPeer, KEY_LEN};
    use crate::pairing::DeviceInfo;
    use crate::server::{self, ServerState};
    use std::net::{Ipv4Addr, TcpListener};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    fn device() -> (Db, Identity) {
        let db = Db::open_in_memory().unwrap();
        let identity = Identity::load_or_create(&db).unwrap();
        (db, identity)
    }

    fn trust(db: &Db, other: &Identity, psk: u8) {
        let peer = NewPeer {
            device_id: other.device_id().to_owned(),
            name: "Otro".into(),
            platform: "linux".into(),
            tag: String::new(),
            static_pubkey: *other.public_key(),
        };
        identity::save_peer(db.conn(), &peer, &[psk; KEY_LEN]).unwrap();
    }

    /// Accepts one session and echoes its first message back.
    fn echo_server(db: Db, identity: Identity) -> (u16, JoinHandle<Result<()>>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = std::thread::spawn(move || {
            let (stream, _) = listener.accept()?;
            channel::prepare(&stream, channel::HANDSHAKE_TIMEOUT)?;
            let mut accepted = accept(&db, &identity, channel::read_prelude(stream)?)?;
            let echo = accepted.first.clone();
            accepted.channel.send(&echo)
        });
        (port, handle)
    }

    fn try_session(client: &(Db, Identity), server_id: &str, port: u16) -> Result<Vec<u8>> {
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
        let mut channel = open(&client.0, &client.1, server_id, stream)?;
        // Larger than one frame, so it is split and joined again.
        let message: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        channel.send(&message)?;
        let echo = channel.recv()?;
        assert_eq!(echo, message);
        Ok(echo)
    }

    #[test]
    fn kkpsk2_sessions_need_pairing_the_same_psk_and_no_revocation() {
        let code = |r: Result<()>| r.err().map(|e| e.code());
        // Paired both ways with the same session key: works, large messages too.
        let (server_db, server_id) = device();
        let client = device();
        trust(&server_db, &client.1, 7);
        trust(&client.0, &server_id, 7);
        let server_device = server_id.device_id().to_owned();
        let (port, server) = echo_server(server_db, server_id);
        assert!(try_session(&client, &server_device, port).is_ok());
        assert_eq!(code(server.join().unwrap()), None);

        // The server never paired with this client.
        let (server_db, server_id) = device();
        let client = device();
        trust(&client.0, &server_id, 7);
        let server_device = server_id.device_id().to_owned();
        let (port, server) = echo_server(server_db, server_id);
        let failed = try_session(&client, &server_device, port).map(|_| ());
        assert_eq!(code(failed), Some("handshake_failed"));
        assert_eq!(code(server.join().unwrap()), Some("handshake_failed"));

        // Wrong PSK: both sides fail.
        let (server_db, server_id) = device();
        let client = device();
        trust(&server_db, &client.1, 7);
        trust(&client.0, &server_id, 8);
        let server_device = server_id.device_id().to_owned();
        let (port, server) = echo_server(server_db, server_id);
        let failed = try_session(&client, &server_device, port).map(|_| ());
        assert_eq!(code(failed), Some("handshake_failed"));
        assert_eq!(code(server.join().unwrap()), Some("handshake_failed"));

        // Unlinked on the server: refused; unlinked on the client: not even tried.
        let (server_db, server_id) = device();
        let client = device();
        trust(&server_db, &client.1, 7);
        trust(&client.0, &server_id, 7);
        identity::revoke(server_db.conn(), client.1.device_id()).unwrap();
        let server_device = server_id.device_id().to_owned();
        let (port, server) = echo_server(server_db, server_id);
        let failed = try_session(&client, &server_device, port).map(|_| ());
        assert_eq!(code(failed), Some("handshake_failed"));
        assert_eq!(code(server.join().unwrap()), Some("handshake_failed"));
        identity::revoke(client.0.conn(), &server_device).unwrap();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let failed = open(&client.0, &client.1, &server_device, stream).map(|_| ());
        assert_eq!(code(failed), Some("not_paired"));
    }

    #[test]
    fn a_false_discovery_answer_does_not_hide_the_real_computer() {
        let (server_db, server_id) = device();
        let client = device();
        trust(&server_db, &client.1, 7);
        trust(&client.0, &server_id, 7);
        let server_device = server_id.device_id().to_owned();
        // Someone else answers first (another device, other keys), and an old
        // address is no longer in use; the real computer comes last.
        let impostor = || {
            let (db, id) = device();
            let (port, handle) = echo_server(db, id);
            (SocketAddr::from((Ipv4Addr::LOCALHOST, port)), handle)
        };
        let (fake, fake_server) = impostor();
        let closed = {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            listener.local_addr().unwrap()
        };
        let (port, server) = echo_server(server_db, server_id);
        let real = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let mut channel = open_any(&client.0, &client.1, &server_device, &[fake, closed, real])
            .unwrap()
            .unwrap();
        channel.send(b"hola").unwrap();
        assert_eq!(channel.recv().unwrap(), b"hola");
        assert!(server.join().unwrap().is_ok());
        assert!(fake_server.join().unwrap().is_err());

        // Only the impostor: its handshake error; nothing listening: None.
        let (fake, fake_server) = impostor();
        let failed = open_any(&client.0, &client.1, &server_device, &[fake]).unwrap();
        assert_eq!(failed.err().map(|e| e.code()), Some("handshake_failed"));
        assert!(fake_server.join().unwrap().is_err());
        assert!(open_any(&client.0, &client.1, &server_device, &[closed]).is_none());
    }

    #[test]
    fn a_silent_peer_times_out() {
        let (mut db, identity) = device();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let _silent = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (stream, _) = listener.accept().unwrap();
        let mut state = ServerState::new(
            DeviceInfo {
                name: "PC".into(),
                platform: "linux".into(),
            },
            crate::protocol::SyncOptions::new(None),
        );
        state.handshake_timeout = Duration::from_millis(200);
        let started = Instant::now();
        let outcome = server::serve(&mut db, &identity, &mut state, stream, &mut |_| true);
        assert_eq!(outcome.err().map(|e| e.code()), Some("timeout"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
