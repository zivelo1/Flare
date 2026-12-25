//! Flare Core: encrypted messages between phones without the internet.
//!
//! Both apps use this library for everything that must be correct: identity,
//! encryption, the message format, storage and the exchange between phones.
//! See `docs/ARCHITECTURE.md` for the design.

pub mod config;
pub mod crypto;
pub mod error;
pub mod ffi;
pub mod mesh;
pub mod node;
pub mod power;
pub mod protocol;
pub mod storage;
pub mod transport;

uniffi::setup_scaffolding!();
