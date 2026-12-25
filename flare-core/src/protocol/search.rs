//! Finding a person with a secret that both people know.
//!
//! Uses SPAKE2. Each phone publishes one number that is mixed with the phrase.
//! Somebody who records these numbers learns nothing about the phrase and
//! cannot test guesses later. The only way to test a guess is to take part, and
//! `Config::max_search_attempts` limits how often one search takes part.

use std::collections::HashSet;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::Aes256Gcm;
use hkdf::Hkdf;
use rand_chacha::rand_core::SeedableRng;
use rand_chacha::ChaCha20Rng;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use spake2::{Ed25519Group, Identity, Password, Spake2};

use super::content::{decode, encode, Token};
use super::invite::Invite;
use crate::crypto::random;
use crate::error::{CoreError, Result};

pub type SearchId = [u8; 16];

const CONTEXT: &[u8] = b"flare-search-v2";

/// "Somebody here is searching." Holds no name and no hint about the phrase.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Announcement {
    pub id: SearchId,
    pub share: Vec<u8>,
}

/// An invite that opens only if both people used the same phrase.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reply {
    pub to: SearchId,
    pub from: SearchId,
    pub share: Vec<u8>,
    pub locked_invite: Vec<u8>,
}

/// One running search. Kept in the encrypted database until it ends.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Search {
    pub id: SearchId,
    /// Shown in the app. For a phone search: the other person's number.
    pub label: String,
    /// The other person shows this token to be accepted without a request.
    pub token: Token,
    pub expires_at_ms: u64,
    secret: String,
    /// SPAKE2 keeps its state in memory only. The same seed gives the same state.
    seed: [u8; 32],
    attempts: u32,
    answered: HashSet<SearchId>,
}

impl Search {
    pub fn by_phrase(phrase: &str, min_chars: usize, expires_at_ms: u64) -> Result<Search> {
        let normal = phrase
            .to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if normal.chars().count() < min_chars {
            return Err(CoreError::Rejected("the phrase is too short"));
        }
        Ok(Search::new(
            phrase.trim().to_string(),
            format!("phrase:{normal}"),
            expires_at_ms,
        ))
    }

    /// Both people must know both numbers. Phone numbers are not secret, so a
    /// match proves only that the other person knows the two numbers.
    ///
    /// Only the last `digits` digits of each number are compared.
    pub fn by_phone(mine: &str, theirs: &str, digits: usize, expires_at_ms: u64) -> Result<Search> {
        let mut numbers = [last_digits(mine, digits)?, last_digits(theirs, digits)?];
        if numbers[0] == numbers[1] {
            return Err(CoreError::Rejected("the two phone numbers are the same"));
        }
        numbers.sort();
        Ok(Search::new(
            theirs.trim().to_string(),
            format!("phone:{}:{}", numbers[0], numbers[1]),
            expires_at_ms,
        ))
    }

    fn new(label: String, secret: String, expires_at_ms: u64) -> Search {
        Search {
            id: random(),
            label,
            token: random(),
            expires_at_ms,
            secret,
            seed: random(),
            attempts: 0,
            answered: HashSet::new(),
        }
    }

    fn state(&self) -> (Spake2<Ed25519Group>, Vec<u8>) {
        Spake2::<Ed25519Group>::start_symmetric_with_rng(
            &Password::new(self.secret.as_bytes()),
            &Identity::new(CONTEXT),
            ChaCha20Rng::from_seed(self.seed),
        )
    }

    pub fn announce(&self) -> Announcement {
        Announcement {
            id: self.id,
            share: self.state().1,
        }
    }

    /// Uses one attempt. False when this search must stop.
    pub fn use_attempt(&mut self, limit: u32) -> bool {
        self.attempts += 1;
        self.attempts <= limit
    }

    /// Only one phone of a pair answers. If both did, every search nearby would
    /// use two attempts of this one.
    pub fn should_answer(&self, theirs: &Announcement) -> bool {
        self.id < theirs.id && !self.answered.contains(&theirs.id)
    }

    /// Answers another person's announcement with an invite only they can open,
    /// and only if they used the same phrase.
    pub fn answer(&mut self, theirs: &Announcement, invite: &Invite) -> Result<Reply> {
        self.answered.insert(theirs.id);
        let (cipher, nonce) = self.cipher(&theirs.share, &self.id, &theirs.id)?;
        let locked_invite = cipher
            .encrypt(&nonce.into(), encode(invite)?.as_slice())
            .map_err(|_| CoreError::Crypto("locking the invite failed".into()))?;
        Ok(Reply {
            to: theirs.id,
            from: self.id,
            share: self.state().1,
            locked_invite,
        })
    }

    /// `None` means the other person used a different phrase.
    pub fn open(&self, reply: &Reply) -> Option<Invite> {
        let (cipher, nonce) = self.cipher(&reply.share, &reply.from, &self.id).ok()?;
        let plain = cipher
            .decrypt(&nonce.into(), reply.locked_invite.as_slice())
            .ok()?;
        decode(&plain).ok()
    }

    /// The key depends on the direction, so a reply sent back to its writer
    /// does not open.
    fn cipher(
        &self,
        share: &[u8],
        from: &SearchId,
        to: &SearchId,
    ) -> Result<(Aes256Gcm, [u8; 12])> {
        let shared = self
            .state()
            .0
            .finish(share)
            .map_err(|_| CoreError::InvalidData("unreadable search"))?;
        let mut out = [0u8; 32 + 12];
        Hkdf::<Sha256>::new(Some(CONTEXT), &shared)
            .expand(&[from.as_slice(), to.as_slice()].concat(), &mut out)
            .expect("44 bytes is a valid HKDF length");
        let mut nonce = [0u8; 12];
        nonce.copy_from_slice(&out[32..]);
        let cipher = Aes256Gcm::new_from_slice(&out[..32])
            .map_err(|_| CoreError::Crypto("bad key length".into()))?;
        Ok((cipher, nonce))
    }
}

fn last_digits(number: &str, count: usize) -> Result<String> {
    let digits: Vec<char> = number.chars().filter(char::is_ascii_digit).collect();
    let first = digits
        .len()
        .checked_sub(count)
        .ok_or(CoreError::Rejected("the phone number is too short"))?;
    Ok(digits[first..].iter().collect())
}
