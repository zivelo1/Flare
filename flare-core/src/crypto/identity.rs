//! A Flare identity: one Signal identity key, and an ID that is a hash of it.
//!
//! Because the ID is computed from the key, nobody can show a known ID with a
//! different key. Every place that takes a key computes the ID again; an ID that
//! arrives beside a key is never trusted.

use libsignal_protocol::{Fingerprint, IdentityKey, IdentityKeyPair};
use sha2::{Digest, Sha256};

use crate::error::{CoreError, Result};

const ID_CONTEXT: &[u8] = b"flare-id-v2";
/// 128 bits. Finding a second key with the same ID needs about 2^128 tries.
const ID_BYTES: usize = 16;

const SAFETY_NUMBER_VERSION: u32 = 2;
/// The same number of hash rounds that Signal uses for its safety numbers.
const SAFETY_NUMBER_ROUNDS: u32 = 5200;

/// The ID (32 hex characters) that belongs to an identity key.
pub fn device_id(key: &IdentityKey) -> String {
    let digest = Sha256::new()
        .chain_update(ID_CONTEXT)
        .chain_update(key.serialize())
        .finalize();
    to_hex(&digest[..ID_BYTES])
}

/// Reads an identity key and refuses anything that is not a plain, valid key.
pub fn parse_key(bytes: &[u8]) -> Result<IdentityKey> {
    let key =
        IdentityKey::decode(bytes).map_err(|_| CoreError::InvalidData("not an identity key"))?;
    if !key.public_key().is_canonical() || *key.serialize() != *bytes {
        return Err(CoreError::InvalidData("not an identity key"));
    }
    Ok(key)
}

pub fn generate() -> IdentityKeyPair {
    IdentityKeyPair::generate(&mut super::rng())
}

/// The 60-digit number two people compare to make sure nobody is between them.
/// Both phones show the same number.
pub fn safety_number(mine: &IdentityKey, theirs: &IdentityKey) -> Result<String> {
    let fingerprint = Fingerprint::new(
        SAFETY_NUMBER_VERSION,
        SAFETY_NUMBER_ROUNDS,
        device_id(mine).as_bytes(),
        mine,
        device_id(theirs).as_bytes(),
        theirs,
    )
    .map_err(|e| CoreError::Crypto(e.to_string()))?;
    fingerprint
        .display_string()
        .map_err(|e| CoreError::Crypto(e.to_string()))
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Reads exactly `N` bytes of hex.
pub fn from_hex<const N: usize>(text: &str) -> Result<[u8; N]> {
    const BAD: CoreError = CoreError::InvalidData("not a valid ID");
    if text.len() != N * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(BAD);
    }
    let mut out = [0u8; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).map_err(|_| BAD)?;
    }
    Ok(out)
}
