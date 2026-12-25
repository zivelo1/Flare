//! Hashing for the app-lock code and the destruction code.
//!
//! The codes are short, so the hash is slow and uses a lot of memory (Argon2id)
//! and has a random salt. The apps keep the result in the phone's protected
//! storage and limit the number of attempts.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};

use crate::error::{CoreError, Result};

const MEMORY_KIB: u32 = 64 * 1024;
const ROUNDS: u32 = 3;
const LANES: u32 = 1;
const SALT_BYTES: usize = 16;

fn hasher() -> Result<Argon2<'static>> {
    let params = Params::new(MEMORY_KIB, ROUNDS, LANES, None)
        .map_err(|e| CoreError::Crypto(e.to_string()))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

/// Returns a text that holds the salt, the settings and the hash.
pub fn hash(code: &str) -> Result<String> {
    let salt = SaltString::encode_b64(&super::random::<SALT_BYTES>())
        .map_err(|e| CoreError::Crypto(e.to_string()))?;
    Ok(hasher()?
        .hash_password(code.as_bytes(), &salt)
        .map_err(|e| CoreError::Crypto(e.to_string()))?
        .to_string())
}

/// Checks a code. A damaged hash is an error, not a wrong code.
pub fn verify(code: &str, stored: &str) -> Result<bool> {
    let parsed = PasswordHash::new(stored).map_err(|e| CoreError::Crypto(e.to_string()))?;
    match hasher()?.verify_password(code.as_bytes(), &parsed) {
        Ok(()) => Ok(true),
        Err(argon2::password_hash::Error::Password) => Ok(false),
        Err(e) => Err(CoreError::Crypto(e.to_string())),
    }
}
