//! Connects libsignal to the encrypted database, and encrypts and decrypts
//! session messages.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use futures_util::FutureExt;
use libsignal_protocol::*;

use super::rng;
use crate::error::{CoreError, Result};
use crate::protocol::content::{device, Hello, SessionMessage};
use crate::storage::Database;

type SignalResult<T> = std::result::Result<T, SignalProtocolError>;

/// One view on the database. libsignal wants a separate object for each kind of
/// store, so callers make several of these.
struct Store<'a> {
    db: &'a Database,
    me: &'a IdentityKeyPair,
    registration_id: u32,
}

/// libsignal accepts only error types that hold no shared state.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct StoreError(String);

fn failed(method: &'static str) -> impl Fn(CoreError) -> SignalProtocolError {
    move |e| {
        SignalProtocolError::ApplicationCallbackError(method, Box::new(StoreError(e.to_string())))
    }
}

impl Store<'_> {
    fn known_key(&self, address: &ProtocolAddress) -> SignalResult<Option<IdentityKey>> {
        self.db
            .contact(address.name())
            .map_err(failed("contact"))?
            .map(|contact| IdentityKey::decode(&contact.identity_key))
            .transpose()
    }
}

#[async_trait(?Send)]
impl IdentityKeyStore for Store<'_> {
    async fn get_identity_key_pair(&self) -> SignalResult<IdentityKeyPair> {
        Ok(*self.me)
    }

    async fn get_local_registration_id(&self) -> SignalResult<u32> {
        Ok(self.registration_id)
    }

    /// A contact's key is fixed. libsignal calls this after every message; a
    /// different key is an error, never an update.
    async fn save_identity(
        &mut self,
        address: &ProtocolAddress,
        identity: &IdentityKey,
    ) -> SignalResult<IdentityChange> {
        if self.known_key(address)? == Some(*identity) {
            Ok(IdentityChange::NewOrUnchanged)
        } else {
            Err(SignalProtocolError::UntrustedIdentity(address.clone()))
        }
    }

    async fn is_trusted_identity(
        &self,
        address: &ProtocolAddress,
        identity: &IdentityKey,
        _direction: Direction,
    ) -> SignalResult<bool> {
        Ok(self.known_key(address)? == Some(*identity))
    }

    async fn get_identity(&self, address: &ProtocolAddress) -> SignalResult<Option<IdentityKey>> {
        self.known_key(address)
    }
}

#[async_trait(?Send)]
impl SessionStore for Store<'_> {
    async fn load_session(&self, address: &ProtocolAddress) -> SignalResult<Option<SessionRecord>> {
        self.db
            .session(address.name())
            .map_err(failed("load_session"))?
            .map(|record| SessionRecord::deserialize(&record))
            .transpose()
    }

    async fn store_session(
        &mut self,
        address: &ProtocolAddress,
        record: &SessionRecord,
    ) -> SignalResult<()> {
        self.db
            .save_session(address.name(), &record.serialize()?)
            .map_err(failed("store_session"))
    }
}

/// Flare does not use the optional classic one-time keys. The signed key and
/// the Kyber key of every hello are used once and give the same protection.
#[async_trait(?Send)]
impl PreKeyStore for Store<'_> {
    async fn get_pre_key(&self, _id: PreKeyId) -> SignalResult<PreKeyRecord> {
        Err(SignalProtocolError::InvalidPreKeyId)
    }

    async fn save_pre_key(&mut self, _id: PreKeyId, _record: &PreKeyRecord) -> SignalResult<()> {
        Err(SignalProtocolError::InvalidPreKeyId)
    }

    async fn remove_pre_key(&mut self, _id: PreKeyId) -> SignalResult<()> {
        Err(SignalProtocolError::InvalidPreKeyId)
    }
}

#[async_trait(?Send)]
impl SignedPreKeyStore for Store<'_> {
    async fn get_signed_pre_key(&self, id: SignedPreKeyId) -> SignalResult<SignedPreKeyRecord> {
        let (signed, _) = self
            .db
            .one_time_keys(id.into())
            .map_err(failed("get_signed_pre_key"))?
            .ok_or(SignalProtocolError::InvalidSignedPreKeyId)?;
        SignedPreKeyRecord::deserialize(&signed)
    }

    /// Both keys of a hello are written together by `new_hello`.
    async fn save_signed_pre_key(
        &mut self,
        _id: SignedPreKeyId,
        _record: &SignedPreKeyRecord,
    ) -> SignalResult<()> {
        Err(SignalProtocolError::InvalidSignedPreKeyId)
    }
}

#[async_trait(?Send)]
impl KyberPreKeyStore for Store<'_> {
    async fn get_kyber_pre_key(&self, id: KyberPreKeyId) -> SignalResult<KyberPreKeyRecord> {
        let (_, kyber) = self
            .db
            .one_time_keys(id.into())
            .map_err(failed("get_kyber_pre_key"))?
            .ok_or(SignalProtocolError::InvalidKyberPreKeyId)?;
        KyberPreKeyRecord::deserialize(&kyber)
    }

    async fn save_kyber_pre_key(
        &mut self,
        _id: KyberPreKeyId,
        _record: &KyberPreKeyRecord,
    ) -> SignalResult<()> {
        Err(SignalProtocolError::InvalidKyberPreKeyId)
    }

    /// Deletes the keys after their first use. A recorded first message can
    /// then never be decrypted again, not even with this phone in hand.
    async fn mark_kyber_pre_key_used(
        &mut self,
        id: KyberPreKeyId,
        _signed_id: SignedPreKeyId,
        _base_key: &PublicKey,
    ) -> SignalResult<()> {
        self.db
            .delete_one_time_keys(id.into())
            .map_err(failed("mark_kyber_pre_key_used"))
    }
}

/// Encrypts and decrypts for one local identity.
pub struct Sessions<'a> {
    pub db: &'a Database,
    pub me: &'a IdentityKeyPair,
    pub my_id: &'a str,
    pub registration_id: u32,
}

impl Sessions<'_> {
    fn store(&self) -> Store<'_> {
        Store {
            db: self.db,
            me: self.me,
            registration_id: self.registration_id,
        }
    }

    fn address(id: &str) -> ProtocolAddress {
        ProtocolAddress::new(id.to_string(), device())
    }

    /// Starts a session from another person's hello. The contact must exist.
    pub fn start(
        &self,
        contact_id: &str,
        hello: &Hello,
        key: IdentityKey,
        now_ms: u64,
    ) -> Result<()> {
        now(initiate_session(
            &Self::address(contact_id),
            &Self::address(self.my_id),
            &mut self.store(),
            &mut self.store(),
            &hello.bundle(key)?,
            time(now_ms),
            &mut rng(),
        ))
    }

    /// Returns the ciphertext, and whether it also starts the session for the
    /// receiver.
    pub fn encrypt(&self, contact_id: &str, plain: &[u8], now_ms: u64) -> Result<(Vec<u8>, bool)> {
        let message = now(message_encrypt(
            plain,
            &Self::address(contact_id),
            &Self::address(self.my_id),
            &mut self.store(),
            &mut self.store(),
            time(now_ms),
            &mut rng(),
        ))?;
        let starts_session = message.message_type() == CiphertextMessageType::PreKey;
        Ok((message.serialize().to_vec(), starts_session))
    }

    /// Returns the content, and whether the message answers a hello of ours
    /// with a new session.
    pub fn decrypt(&self, contact_id: &str, message: &SessionMessage) -> Result<(Vec<u8>, bool)> {
        let bytes = message.ciphertext.as_slice();
        let mut is_new = false;
        let ciphertext = if message.starts_session {
            let first = PreKeySignalMessage::try_from(bytes)?;
            // The keys of a hello are deleted after their first use.
            is_new = self
                .db
                .one_time_keys(first.signed_pre_key_id().into())?
                .is_some();
            CiphertextMessage::PreKeySignalMessage(first)
        } else {
            CiphertextMessage::SignalMessage(SignalMessage::try_from(bytes)?)
        };
        let plain = now(message_decrypt(
            &ciphertext,
            &Self::address(contact_id),
            &Self::address(self.my_id),
            &mut self.store(),
            &mut self.store(),
            &mut self.store(),
            &self.store(),
            &mut self.store(),
            &mut rng(),
        ))?;
        Ok((plain, is_new))
    }
}

/// libsignal's functions are async for stores that do I/O elsewhere. Ours
/// answers at once, so the future is ready on the first poll.
fn now<T>(future: impl std::future::Future<Output = SignalResult<T>>) -> Result<T> {
    let ready = future
        .now_or_never()
        .ok_or_else(|| CoreError::Crypto("a store did not answer at once".into()))?;
    Ok(ready?)
}

fn time(now_ms: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(now_ms)
}
