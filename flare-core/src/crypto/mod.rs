//! Encryption: who you are, how messages are encrypted, how packets are sealed.

pub mod codes;
pub mod identity;
pub mod seal;
pub mod store;

use rand::rngs::OsRng;
use rand::{CryptoRng, RngCore, TryRngCore};

/// The operating system's random generator. If it fails, the core stops: there
/// is no safe way to continue without randomness.
pub fn rng() -> impl CryptoRng {
    OsRng.unwrap_err()
}

/// `N` random bytes.
pub fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    rng().fill_bytes(&mut bytes);
    bytes
}
