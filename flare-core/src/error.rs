//! One error type for the whole core.

use libsignal_protocol::SignalProtocolError;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    /// The database file cannot be opened with this key, or it is damaged.
    #[error("the database cannot be opened: {0}")]
    DatabaseLocked(String),
    #[error("storage error: {0}")]
    Storage(#[from] rusqlite::Error),
    #[error("storage error: {0}")]
    StoreFailed(String),
    #[error("encryption error: {0}")]
    Crypto(String),
    /// Data from another phone, a link or a QR code that does not follow the format.
    #[error("invalid data: {0}")]
    InvalidData(&'static str),
    /// The caller asked for something that is not allowed or does not exist.
    #[error("{0}")]
    Rejected(&'static str),
}

pub type Result<T> = std::result::Result<T, CoreError>;

impl From<SignalProtocolError> for CoreError {
    fn from(e: SignalProtocolError) -> Self {
        match e {
            // Our own database failed while libsignal was using it.
            SignalProtocolError::ApplicationCallbackError(place, cause) => {
                CoreError::StoreFailed(format!("{place}: {cause}"))
            }
            other => CoreError::Crypto(other.to_string()),
        }
    }
}

/// libsignal does not export the name of its key error type, so this goes
/// through `SignalProtocolError`.
pub fn bad_key(e: impl Into<SignalProtocolError>) -> CoreError {
    CoreError::from(e.into())
}
