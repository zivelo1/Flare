//! Proves that the post-quantum parts are really used: Kyber-1024 in the first
//! message, and the post-quantum ratchet in every message.

mod common;

use common::*;
use flare_core::crypto::store::Sessions;
use flare_core::storage::Database;
use libsignal_protocol::{IdentityKeyPair, PreKeySignalMessage, SignalMessage};

/// Encrypts with the real session of a phone and returns the raw message.
fn encrypt(world: &World, from: usize, to: usize) -> (Vec<u8>, bool) {
    let phone = &world.phones[from];
    let db = Database::open(&phone.path, &phone.key).unwrap();
    let me = db.setting("identity").unwrap().unwrap();
    let me = IdentityKeyPair::try_from(me.as_slice()).unwrap();
    let my_id = world.id(from);
    let sessions = Sessions {
        db: &db,
        me: &me,
        my_id: &my_id,
        registration_id: 1,
    };
    sessions
        .encrypt(&world.id(to), b"test", world.now())
        .unwrap()
}

/// Signal's message version that includes Kyber.
const PQXDH_VERSION: u8 = 4;
/// A Kyber-1024 ciphertext with its type byte.
const KYBER_CIPHERTEXT: usize = 1569;

#[test]
fn the_first_message_uses_kyber_and_every_message_uses_the_quantum_ratchet() {
    let mut world = World::new(&["Ana", "Ben"]);
    let invite = world.node(1).my_invite().unwrap();
    world.node(0).add_contact(&invite, false).unwrap();
    let hello = world.packets_of(0).remove(0);
    world.inject(1, &hello);
    let (first, starts_session) = encrypt(&world, 1, 0);
    assert!(starts_session);
    let first = PreKeySignalMessage::try_from(first.as_slice()).unwrap();
    assert_eq!(first.message_version(), PQXDH_VERSION);
    assert_eq!(first.kyber_ciphertext().unwrap().len(), KYBER_CIPHERTEXT);
    assert!(!first.message().pq_ratchet().is_empty());

    world.meet(0, 1);
    for (from, to) in [(0, 1), (1, 0)] {
        world.send(from, to, "hi");
        world.meet(0, 1);
        let (later, starts_session) = encrypt(&world, from, to);
        assert!(!starts_session);
        let later = SignalMessage::try_from(later.as_slice()).unwrap();
        assert!(!later.pq_ratchet().is_empty());
    }
}
