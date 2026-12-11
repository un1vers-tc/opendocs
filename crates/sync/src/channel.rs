//! Noise channel over TCP (docs/PLAN.md §6).

/// Pairing handshake: the client knows the server key from the QR code and
/// both prove knowledge of the one-time token through the PSK.
pub const PAIRING_PARAMS: &str = "Noise_XXpsk3_25519_ChaChaPoly_BLAKE2s";
/// Session handshake between paired devices (both static keys known).
pub const SESSION_PARAMS: &str = "Noise_KKpsk2_25519_ChaChaPoly_BLAKE2s";
