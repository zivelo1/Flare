//! Moving packets between phones.
//!
//! Every phone keeps the packets it has seen until they expire. When two phones
//! meet, each tells the other what it has, and each asks for what it misses.
//! There is no routing table and no hop counter, because both would show who
//! talks to whom.

pub mod chunk;
pub mod link;
pub mod relay;
