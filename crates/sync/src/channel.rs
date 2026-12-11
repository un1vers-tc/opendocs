//! Noise channel over TCP (docs/PLAN.md §6).
//!
//! Wire format: every frame is a big-endian `u16` length followed by that many
//! bytes. A connection starts with one clear frame, the prelude
//! `{v, mode, device_id}`, which is also the Noise prologue (so tampering with
//! it breaks the handshake). Then come the Noise handshake messages and, after
//! it, encrypted frames. An application message is one or more frames: the
//! first plaintext byte of each frame says whether more frames follow.

use crate::error::{Error, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use snow::{HandshakeState, TransportState};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::time::Duration;

/// Pairing handshake: the client knows the server key from the QR code and
/// both prove knowledge of the one-time token through the PSK.
pub const PAIRING_PARAMS: &str = "Noise_XXpsk3_25519_ChaChaPoly_BLAKE2s";
/// Session handshake between paired devices (both static keys known).
pub const SESSION_PARAMS: &str = "Noise_KKpsk2_25519_ChaChaPoly_BLAKE2s";

/// Version of the wire protocol, sent in the prelude.
pub const PROTOCOL_VERSION: u32 = 1;
/// A handshake that takes longer than this is abandoned.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// Longest wait for the next message once the channel is open.
pub const IO_TIMEOUT: Duration = Duration::from_secs(30);
/// Largest application message (a blob plus headroom); bigger ones are refused.
pub const MAX_MESSAGE: usize = 32 * 1024 * 1024;

const MAX_FRAME: usize = u16::MAX as usize;
const TAG_LEN: usize = 16;
/// Plaintext bytes per frame: frame size minus the AEAD tag and the flag byte.
const CHUNK: usize = MAX_FRAME - TAG_LEN - 1;
const MAX_PRELUDE: usize = 512;
const LAST: u8 = 1;
const MORE: u8 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mode {
    Pair,
    Sync,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Prelude {
    pub v: u32,
    pub mode: Mode,
    pub device_id: String,
}

pub(crate) fn write_frame(stream: &mut impl Write, bytes: &[u8]) -> Result<()> {
    let len = u16::try_from(bytes.len()).map_err(|_| Error::Protocol("frame_too_large"))?;
    let mut out = Vec::with_capacity(2 + bytes.len());
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(bytes);
    stream.write_all(&out)?;
    Ok(())
}

pub(crate) fn read_frame(stream: &mut impl Read) -> Result<Vec<u8>> {
    let mut len = [0u8; 2];
    stream.read_exact(&mut len)?;
    let mut frame = vec![0u8; usize::from(u16::from_be_bytes(len))];
    stream.read_exact(&mut frame)?;
    Ok(frame)
}

/// Prepares a TCP stream for the handshake (no Nagle delay, short timeouts).
pub(crate) fn prepare(stream: &TcpStream) -> Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))?;
    Ok(())
}

/// Sends the clear prelude; returns its bytes, which are the Noise prologue.
pub(crate) fn send_prelude(stream: &mut TcpStream, mode: Mode, device_id: &str) -> Result<Vec<u8>> {
    let bytes = serde_json::to_vec(&Prelude {
        v: PROTOCOL_VERSION,
        mode,
        device_id: device_id.to_owned(),
    })?;
    write_frame(stream, &bytes)?;
    Ok(bytes)
}

/// A connection whose clear prelude has been read.
pub(crate) struct Incoming {
    pub stream: TcpStream,
    pub prelude: Prelude,
    /// The prelude bytes, which are the Noise prologue.
    pub prologue: Vec<u8>,
}

/// Reads the clear prelude of a new connection.
pub(crate) fn read_prelude(mut stream: TcpStream) -> Result<Incoming> {
    let prologue = read_frame(&mut stream)?;
    if prologue.len() > MAX_PRELUDE {
        return Err(Error::Protocol("prelude_too_large"));
    }
    let prelude: Prelude = serde_json::from_slice(&prologue)?;
    if prelude.v != PROTOCOL_VERSION {
        return Err(Error::Refused("version_mismatch"));
    }
    if prelude.device_id.is_empty() || prelude.device_id.len() > 64 {
        return Err(Error::Protocol("bad_device_id"));
    }
    Ok(Incoming {
        stream,
        prelude,
        prologue,
    })
}

/// A peer that hangs up or sends garbage during the handshake is reported as
/// a failed handshake; a peer that is too slow as a timeout.
fn handshake_error(error: Error) -> Error {
    match error {
        Error::Timeout => Error::Timeout,
        _ => Error::Handshake,
    }
}

/// Runs a Noise handshake to the end. `check` runs after every message read
/// from the peer and can abort before anything else is sent.
pub(crate) fn handshake(
    stream: &mut TcpStream,
    mut state: HandshakeState,
    mut check: impl FnMut(&HandshakeState) -> Result<()>,
) -> Result<HandshakeState> {
    let mut buf = vec![0u8; MAX_FRAME];
    while !state.is_handshake_finished() {
        if state.is_my_turn() {
            let len = state.write_message(&[], &mut buf)?;
            write_frame(stream, &buf[..len]).map_err(handshake_error)?;
        } else {
            let frame = read_frame(stream).map_err(handshake_error)?;
            state.read_message(&frame, &mut buf)?;
            check(&state)?;
        }
    }
    Ok(state)
}

/// An open, authenticated and encrypted channel.
pub struct Channel {
    stream: TcpStream,
    noise: TransportState,
    buf: Vec<u8>,
}

impl Channel {
    pub(crate) fn new(stream: TcpStream, state: HandshakeState) -> Result<Self> {
        stream.set_read_timeout(Some(IO_TIMEOUT))?;
        stream.set_write_timeout(Some(IO_TIMEOUT))?;
        Ok(Channel {
            stream,
            noise: state.into_transport_mode()?,
            buf: vec![0u8; MAX_FRAME],
        })
    }

    /// Changes how long to wait for the peer (for example while a person decides).
    pub(crate) fn set_timeout(&mut self, timeout: Duration) -> Result<()> {
        self.stream.set_read_timeout(Some(timeout))?;
        Ok(())
    }

    pub fn peer_addr(&self) -> Option<SocketAddr> {
        self.stream.peer_addr().ok()
    }

    /// Sends one message, split into as many frames as needed.
    pub fn send(&mut self, message: &[u8]) -> Result<()> {
        let mut chunks = message.chunks(CHUNK).peekable();
        let mut plain = Vec::with_capacity(CHUNK.min(message.len()) + 1);
        loop {
            let chunk = chunks.next().unwrap_or(&[]);
            let last = chunks.peek().is_none();
            plain.clear();
            plain.push(if last { LAST } else { MORE });
            plain.extend_from_slice(chunk);
            let len = self.noise.write_message(&plain, &mut self.buf)?;
            write_frame(&mut self.stream, &self.buf[..len])?;
            if last {
                return Ok(());
            }
        }
    }

    /// Receives one message. Frames that fail authentication end the session.
    pub fn recv(&mut self) -> Result<Vec<u8>> {
        let mut message = Vec::new();
        loop {
            let frame = read_frame(&mut self.stream).map_err(|e| match e {
                Error::Io(io) if io.kind() == ErrorKind::UnexpectedEof => {
                    Error::Protocol("connection_closed")
                }
                other => other,
            })?;
            let len = self.noise.read_message(&frame, &mut self.buf)?;
            let (&flag, data) = self.buf[..len]
                .split_first()
                .ok_or(Error::Protocol("empty_frame"))?;
            if message.len() + data.len() > MAX_MESSAGE {
                return Err(Error::Protocol("message_too_large"));
            }
            message.extend_from_slice(data);
            match flag {
                LAST => return Ok(message),
                MORE => {}
                _ => return Err(Error::Protocol("bad_frame")),
            }
        }
    }

    pub fn send_json<T: Serialize>(&mut self, value: &T) -> Result<()> {
        let bytes = serde_json::to_vec(value)?;
        self.send(&bytes)
    }

    pub fn recv_json<T: DeserializeOwned>(&mut self) -> Result<T> {
        let bytes = self.recv()?;
        Ok(serde_json::from_slice(&bytes)?)
    }
}

/// How long to wait for each address when connecting.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);

/// Connects to the first reachable address. Only local-network addresses are tried.
pub fn connect(hosts: &[IpAddr], port: u16) -> Result<TcpStream> {
    let mut last = Error::Refused("not_local_network");
    for ip in hosts.iter().copied().filter(|ip| is_private_peer(*ip)) {
        match TcpStream::connect_timeout(&SocketAddr::new(ip, port), CONNECT_TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(error) => last = error.into(),
        }
    }
    Err(last)
}

/// Addresses sync may talk to: private ranges (RFC 1918), link-local and
/// loopback. Nothing on the Internet.
pub fn is_private_peer(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_private() || v4.is_link_local() || v4.is_loopback(),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_private_peer(IpAddr::V4(v4));
            }
            let first = v6.segments()[0];
            v6.is_loopback()
                || first & 0xfe00 == 0xfc00 // unique local fc00::/7
                || first & 0xffc0 == 0xfe80 // link-local fe80::/10
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_network_addresses_are_accepted() {
        for ok in [
            "192.168.1.20",
            "10.0.0.7",
            "172.16.5.1",
            "169.254.3.4",
            "127.0.0.1",
            "::1",
            "fe80::1",
            "fd12:3456::1",
            "::ffff:192.168.0.2",
        ] {
            assert!(is_private_peer(ok.parse().unwrap()), "{ok}");
        }
        for public in ["8.8.8.8", "172.32.0.1", "2001:db8::1", "::ffff:8.8.8.8"] {
            assert!(!is_private_peer(public.parse().unwrap()), "{public}");
        }
    }
}
