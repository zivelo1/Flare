//! The outer layer of every packet. It hides who sends, who receives and what
//! kind of message it is.
//!
//! ```text
//! version(1) | expiry hour(4) | ephemeral key(32) | check(16) | ciphertext
//! ```
//!
//! All packets look the same to a phone that only carries them: the same layout,
//! one of a few fixed sizes, and random-looking bytes. A phone finds out that a
//! packet is for it by trying its own keys: `check` matches only for the right key.
//!
//! There are three ways to choose the key:
//! * `Pair`: a secret that two contacts gave each other inside their encrypted
//!   session. Used for all normal traffic. Safe against quantum computers,
//!   because the session is.
//! * `Hello`: X25519 with the receiver's identity key. Used only for the first
//!   packet to a person, when there is no shared secret yet.
//! * `Public`: a key that everybody knows. Used for broadcasts and searches.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use hkdf::Hkdf;
use libsignal_protocol::{IdentityKey, KeyPair, PrivateKey, PublicKey};
use sha2::{Digest, Sha256};

use crate::config::SECONDS_PER_HOUR;
use crate::error::{bad_key, CoreError, Result};

pub const PACKET_VERSION: u8 = 2;
/// The only packet sizes that exist. A packet of any other size is refused.
pub const PACKET_SIZES: [usize; 4] = [1024, 4096, 16_384, 65_536];

const HEADER: usize = 1 + 4;
const EPHEMERAL: usize = 32;
const CHECK: usize = 16;
const TAG: usize = 16;
const LENGTH: usize = 4;
const BODY_START: usize = HEADER + EPHEMERAL + CHECK;
/// Bytes of a packet that are not content.
pub const OVERHEAD: usize = BODY_START + LENGTH + TAG;

const PUBLIC_SECRET: &[u8] = b"flare-public-channel-v2";

pub type PairKey = [u8; 32];
/// Short name of a packet, used to compare what two phones have.
pub type PacketId = [u8; 8];

pub enum SealTo<'a> {
    Pair(&'a PairKey),
    Hello(&'a IdentityKey),
    Public,
}

/// What opened a packet.
#[derive(Debug, PartialEq, Eq)]
pub enum Opened {
    /// Position of the pair key that matched, and the content.
    Pair(usize, Vec<u8>),
    Hello(Vec<u8>),
    Public(Vec<u8>),
}

struct Derived {
    check: [u8; CHECK],
    key: [u8; 32],
    nonce: [u8; 12],
}

fn derive(secret: &[u8], ephemeral: &[u8], purpose: &[u8]) -> Derived {
    let mut out = [0u8; CHECK + 32 + 12];
    Hkdf::<Sha256>::new(Some(ephemeral), secret)
        .expand(purpose, &mut out)
        .expect("60 bytes is a valid HKDF length");
    let mut derived = Derived {
        check: [0; CHECK],
        key: [0; 32],
        nonce: [0; 12],
    };
    derived.check.copy_from_slice(&out[..CHECK]);
    derived.key.copy_from_slice(&out[CHECK..CHECK + 32]);
    derived.nonce.copy_from_slice(&out[CHECK + 32..]);
    derived
}

const FOR_PAIR: &[u8] = b"flare-seal-pair-v2";
const FOR_HELLO: &[u8] = b"flare-seal-hello-v2";
const FOR_PUBLIC: &[u8] = b"flare-seal-public-v2";

pub fn packet_id(packet: &[u8]) -> PacketId {
    let mut id = PacketId::default();
    let len = id.len();
    id.copy_from_slice(&Sha256::digest(packet)[..len]);
    id
}

/// The expiry time in seconds, or an error if this is not a Flare packet.
pub fn expiry_secs(packet: &[u8]) -> Result<u64> {
    if !PACKET_SIZES.contains(&packet.len()) || packet[0] != PACKET_VERSION {
        return Err(CoreError::InvalidData("not a Flare packet"));
    }
    let mut hour = [0u8; 4];
    hour.copy_from_slice(&packet[1..HEADER]);
    Ok(u64::from(u32::from_be_bytes(hour)) * SECONDS_PER_HOUR)
}

/// Seals `content` into a packet of the smallest size that fits.
pub fn seal(to: SealTo, content: &[u8], expires_at_secs: u64) -> Result<Vec<u8>> {
    let size = PACKET_SIZES
        .into_iter()
        .find(|size| content.len() + OVERHEAD <= *size)
        .ok_or(CoreError::Rejected("the message is too large"))?;

    // Pair and public packets carry a real public key too. Random bytes would
    // differ from a key in a way that a listener can test.
    let ephemeral = KeyPair::generate(&mut super::rng());
    let ephemeral_bytes = ephemeral.public_key.public_key_bytes();
    let derived = match to {
        SealTo::Pair(key) => derive(key, ephemeral_bytes, FOR_PAIR),
        SealTo::Hello(key) => {
            let shared = ephemeral
                .calculate_agreement(key.public_key())
                .map_err(bad_key)?;
            derive(&shared, ephemeral_bytes, FOR_HELLO)
        }
        SealTo::Public => derive(PUBLIC_SECRET, ephemeral_bytes, FOR_PUBLIC),
    };

    let hour = u32::try_from(expires_at_secs.div_ceil(SECONDS_PER_HOUR))
        .map_err(|_| CoreError::Rejected("the phone's clock is wrong"))?;
    let mut packet = Vec::with_capacity(size);
    packet.push(PACKET_VERSION);
    packet.extend_from_slice(&hour.to_be_bytes());
    packet.extend_from_slice(ephemeral_bytes);
    packet.extend_from_slice(&derived.check);

    let mut padded = vec![0u8; size - BODY_START - TAG];
    padded[..LENGTH].copy_from_slice(&(content.len() as u32).to_be_bytes());
    padded[LENGTH..LENGTH + content.len()].copy_from_slice(content);

    // The key is new for every packet, so the derived nonce is never used twice.
    let ciphertext = Aes256Gcm::new(&derived.key.into())
        .encrypt(
            Nonce::from_slice(&derived.nonce),
            Payload {
                msg: &padded,
                aad: &packet,
            },
        )
        .map_err(|_| CoreError::Crypto("sealing failed".into()))?;
    packet.extend_from_slice(&ciphertext);
    Ok(packet)
}

/// Tries all keys. `None` means the packet is for somebody else.
pub fn open(packet: &[u8], pair_keys: &[PairKey], identity: &PrivateKey) -> Option<Opened> {
    expiry_secs(packet).ok()?;
    let ephemeral = &packet[HEADER..HEADER + EPHEMERAL];
    let check = &packet[HEADER + EPHEMERAL..BODY_START];

    for (index, key) in pair_keys.iter().enumerate() {
        let derived = derive(key, ephemeral, FOR_PAIR);
        if derived.check == check {
            return decrypt(packet, &derived).map(|c| Opened::Pair(index, c));
        }
    }
    if let Some(content) = open_public(packet) {
        return Some(Opened::Public(content));
    }
    let shared = PublicKey::from_djb_public_key_bytes(ephemeral)
        .and_then(|key| identity.calculate_agreement(&key))
        .ok()?;
    let hello = derive(&shared, ephemeral, FOR_HELLO);
    if hello.check == check {
        return decrypt(packet, &hello).map(Opened::Hello);
    }
    None
}

/// Opens a packet that everybody can read. Much faster than `open`.
pub fn open_public(packet: &[u8]) -> Option<Vec<u8>> {
    expiry_secs(packet).ok()?;
    let public = derive(
        PUBLIC_SECRET,
        &packet[HEADER..HEADER + EPHEMERAL],
        FOR_PUBLIC,
    );
    if public.check != packet[HEADER + EPHEMERAL..BODY_START] {
        return None;
    }
    decrypt(packet, &public)
}

fn decrypt(packet: &[u8], derived: &Derived) -> Option<Vec<u8>> {
    let mut padded = Aes256Gcm::new(&derived.key.into())
        .decrypt(
            Nonce::from_slice(&derived.nonce),
            Payload {
                msg: &packet[BODY_START..],
                aad: &packet[..BODY_START],
            },
        )
        .ok()?;
    let mut length = [0u8; LENGTH];
    length.copy_from_slice(&padded[..LENGTH]);
    let end = LENGTH.checked_add(u32::from_be_bytes(length) as usize)?;
    if end > padded.len() {
        return None;
    }
    padded.truncate(end);
    padded.drain(..LENGTH);
    Some(padded)
}
