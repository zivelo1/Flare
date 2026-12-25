//! The text in a QR code or an invite link.
//!
//! `flare://add?v=2&k=<identity key>&t=<token>&n=<name>`
//!
//! It holds the identity key but no ID: the reader computes the ID from the key.
//! The encryption keys are too large for a QR code (about 1.8 KB), so the two
//! phones exchange them over the mesh.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use libsignal_protocol::IdentityKey;
use serde::{Deserialize, Serialize};

use super::content::{clean_name, Token};
use crate::crypto::identity::parse_key;
use crate::error::{CoreError, Result};

const PREFIX: &str = "flare://add?";
const VERSION: &str = "2";
/// Longer than any real invite, short enough to read safely.
const MAX_CHARS: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    pub identity_key: Vec<u8>,
    pub token: Token,
    pub name: String,
}

impl Invite {
    pub fn key(&self) -> Result<IdentityKey> {
        parse_key(&self.identity_key)
    }

    pub fn to_link(&self) -> String {
        format!(
            "{PREFIX}v={VERSION}&k={}&t={}&n={}",
            URL_SAFE_NO_PAD.encode(&self.identity_key),
            URL_SAFE_NO_PAD.encode(self.token),
            percent_encode(&self.name),
        )
    }

    pub fn from_link(link: &str) -> Result<Invite> {
        const BAD: CoreError = CoreError::InvalidData("this is not a Flare invite");
        let link = link.trim();
        if link.len() > MAX_CHARS {
            return Err(BAD);
        }
        let query = link.strip_prefix(PREFIX).ok_or(BAD)?;
        let field = |wanted: &str| {
            let mut values = query
                .split('&')
                .filter_map(|pair| pair.split_once('='))
                .filter(|(name, _)| *name == wanted)
                .map(|(_, value)| value);
            // A field that appears twice can be read in two ways. Refuse it.
            match (values.next(), values.next()) {
                (Some(value), None) => Ok(value),
                _ => Err(BAD),
            }
        };
        if field("v")? != VERSION {
            return Err(CoreError::InvalidData(
                "this invite is from another version of Flare",
            ));
        }
        let bytes = |value: &str| URL_SAFE_NO_PAD.decode(value).map_err(|_| BAD);
        let invite = Invite {
            identity_key: bytes(field("k")?)?,
            token: bytes(field("t")?)?.try_into().map_err(|_| BAD)?,
            name: clean_name(&percent_decode(field("n")?)?),
        };
        invite.key()?;
        Ok(invite)
    }
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn percent_decode(text: &str) -> Result<String> {
    const BAD: CoreError = CoreError::InvalidData("this is not a Flare invite");
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        if byte != b'%' {
            out.push(byte);
            continue;
        }
        let mut digit = || {
            bytes
                .next()
                .and_then(|b| char::from(b).to_digit(16))
                .ok_or(BAD)
        };
        out.push((digit()? * 16 + digit()?) as u8);
    }
    String::from_utf8(out).map_err(|_| BAD)
}
