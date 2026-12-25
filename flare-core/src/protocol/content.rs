//! The messages inside a sealed packet.

use bincode::Options;
use libsignal_protocol::{
    kem, DeviceId, IdentityKey, IdentityKeyPair, KeyPair, PreKeyBundle, PublicKey,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::config::MAX_NAME_CHARS;
use crate::crypto::identity::parse_key;
use crate::crypto::seal::{PairKey, PACKET_SIZES};
use crate::crypto::{random, rng};
use crate::error::{bad_key, CoreError, Result};

pub type MessageId = [u8; 16];
pub type GroupId = [u8; 16];
pub type Token = [u8; 16];

/// Flare has one device per identity.
pub const DEVICE: u8 = 1;

const HELLO_CONTEXT: &[u8] = b"flare-hello-v2";
const BROADCAST_CONTEXT: &[u8] = b"flare-broadcast-v2";

/// Everything two contacts say inside their encrypted session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Content {
    pub id: MessageId,
    pub sent_at_ms: u64,
    /// The key the receiver must use to seal packets back to the sender.
    pub seal_key: PairKey,
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    /// The first message of a new session.
    Welcome {
        name: String,
    },
    Text {
        group: Option<GroupId>,
        text: String,
    },
    Media {
        group: Option<GroupId>,
        kind: MediaKind,
        data: Vec<u8>,
    },
    Receipt {
        read: bool,
        ids: Vec<MessageId>,
    },
    /// Sent by the group's creator only.
    Group(GroupState),
    GroupLeave {
        group: GroupId,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKind {
    Voice,
    Image,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupState {
    pub id: GroupId,
    pub name: String,
    /// Goes up by one with every change, so an old state cannot replace a new one.
    pub revision: u32,
    pub members: Vec<GroupMember>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupMember {
    pub identity_key: Vec<u8>,
    pub name: String,
}

/// A session message with the parts the receiver needs before decryption.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMessage {
    /// Known before decryption, so a repeated message can be confirmed again.
    pub id: MessageId,
    pub starts_session: bool,
    pub ciphertext: Vec<u8>,
}

/// "I want to talk to you. Here are fresh keys to start a session with me."
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hello {
    pub identity_key: Vec<u8>,
    pub name: String,
    pub registration_id: u32,
    pub pre_key_id: u32,
    pub signed_pre_key: Vec<u8>,
    pub signed_pre_key_signature: Vec<u8>,
    pub kyber_pre_key: Vec<u8>,
    pub kyber_pre_key_signature: Vec<u8>,
    pub seal_key: PairKey,
    pub token: Option<Token>,
    pub created_at_ms: u64,
}

#[derive(Serialize, Deserialize)]
struct Signed {
    body: Vec<u8>,
    signature: Vec<u8>,
}

impl Hello {
    /// Signs the hello for one receiver. The receiver's key is part of the
    /// signature, so the receiver cannot pass the hello on to somebody else.
    pub fn sign(&self, me: &IdentityKeyPair, to: &IdentityKey) -> Result<Vec<u8>> {
        let body = encode(self)?;
        let signature = me
            .private_key()
            .calculate_signature_for_multipart_message(
                &[HELLO_CONTEXT, &to.serialize(), &body],
                &mut rng(),
            )
            .map_err(bad_key)?
            .to_vec();
        encode(&Signed { body, signature })
    }

    /// Checks the signature and returns the hello with its sender's key.
    pub fn verify(bytes: &[u8], me: &IdentityKey) -> Result<(Hello, IdentityKey)> {
        let signed: Signed = decode(bytes)?;
        let hello: Hello = decode(&signed.body)?;
        let key = parse_key(&hello.identity_key)?;
        let valid = key.public_key().verify_signature_for_multipart_message(
            &[HELLO_CONTEXT, &me.serialize(), &signed.body],
            &signed.signature,
        );
        if !valid {
            return Err(CoreError::InvalidData("a hello has a bad signature"));
        }
        Ok((hello, key))
    }

    pub fn bundle(&self, identity_key: IdentityKey) -> Result<PreKeyBundle> {
        Ok(PreKeyBundle::new(
            self.registration_id,
            device(),
            None,
            self.pre_key_id.into(),
            PublicKey::deserialize(&self.signed_pre_key).map_err(bad_key)?,
            self.signed_pre_key_signature.clone(),
            self.pre_key_id.into(),
            kem::PublicKey::deserialize(&self.kyber_pre_key)?,
            self.kyber_pre_key_signature.clone(),
            identity_key,
        )?)
    }
}

pub fn device() -> DeviceId {
    DeviceId::new(DEVICE).expect("1 is a valid device number")
}

/// The secret half of a hello. Used for one session, then deleted.
pub struct OneTimeKeys {
    pub signed: KeyPair,
    pub signed_signature: Vec<u8>,
    pub kyber: kem::KeyPair,
    pub kyber_signature: Vec<u8>,
}

impl OneTimeKeys {
    pub fn generate(me: &IdentityKeyPair) -> Result<Self> {
        let mut rng = rng();
        let signed = KeyPair::generate(&mut rng);
        let kyber = kem::KeyPair::generate(kem::KeyType::Kyber1024, &mut rng);
        let sign = |bytes: &[u8]| {
            me.private_key()
                .calculate_signature(bytes, &mut self::rng())
                .map_err(bad_key)
        };
        Ok(OneTimeKeys {
            signed_signature: sign(&signed.public_key.serialize())?.to_vec(),
            kyber_signature: sign(&kyber.public_key.serialize())?.to_vec(),
            signed,
            kyber,
        })
    }
}

/// What everybody on the mesh can read.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Public {
    Broadcast { body: Vec<u8>, signature: Vec<u8> },
    Search(super::search::Announcement),
    SearchReply(super::search::Reply),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Broadcast {
    pub id: MessageId,
    pub identity_key: Vec<u8>,
    pub name: String,
    pub text: String,
    pub sent_at_ms: u64,
}

impl Broadcast {
    pub fn sign(&self, me: &IdentityKeyPair) -> Result<Public> {
        let body = encode(self)?;
        let signature = me
            .private_key()
            .calculate_signature_for_multipart_message(&[BROADCAST_CONTEXT, &body], &mut rng())
            .map_err(bad_key)?
            .to_vec();
        Ok(Public::Broadcast { body, signature })
    }

    pub fn verify(body: &[u8], signature: &[u8]) -> Result<(Broadcast, IdentityKey)> {
        let broadcast: Broadcast = decode(body)?;
        let key = parse_key(&broadcast.identity_key)?;
        if !key
            .public_key()
            .verify_signature_for_multipart_message(&[BROADCAST_CONTEXT, body], signature)
        {
            return Err(CoreError::InvalidData("a broadcast has a bad signature"));
        }
        Ok((broadcast, key))
    }
}

pub fn new_id() -> MessageId {
    random()
}

fn options() -> impl Options {
    // No value on the wire can be larger than the largest packet.
    bincode::options().with_limit(PACKET_SIZES[PACKET_SIZES.len() - 1] as u64)
}

pub fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>> {
    options()
        .serialize(value)
        .map_err(|_| CoreError::Rejected("the message is too large"))
}

/// Reads a value. Extra bytes after the value are an error.
pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    options()
        .deserialize(bytes)
        .map_err(|_| CoreError::InvalidData("unreadable message"))
}

/// Makes a name from another person safe to show: no control characters, no
/// characters that change the text direction, no line breaks, limited length.
pub fn clean_name(name: &str) -> String {
    let invisible = |c: char| {
        c.is_control()
            || matches!(c, '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
    };
    let visible: String = name.chars().filter(|c| !invisible(*c)).collect();
    visible.trim().chars().take(MAX_NAME_CHARS).collect()
}
