//! One test for each fault that a review of version 2 found.

mod common;

use common::*;
use flare_core::config::Config;
use flare_core::crypto::identity::{from_hex, generate};
use flare_core::crypto::seal::{open, packet_id, seal, Opened, SealTo};
use flare_core::mesh::link::LinkKind;
use flare_core::node::Event;
use flare_core::power::{PowerManager, PowerTier};
use flare_core::protocol::content::{Body, Hello, MediaKind, OneTimeKeys};
use flare_core::storage::database::{Relationship, Status};
use flare_core::storage::Database;
use libsignal_protocol::IdentityKeyPair;

/// Ana made the group "Trip" with Ben and Cem. All three are connected.
fn trip() -> (World, String) {
    let mut world = World::new(&["Ana", "Ben", "Cem"]);
    world.pair(0, 1);
    world.pair(0, 2);
    let members = [world.id(1), world.id(2)];
    let group = world.node(0).create_group("Trip", &members).unwrap().id;
    world.connect(0, 1);
    world.connect(0, 2);
    world.connect(1, 2);
    (world, group)
}

/// Packets of strangers. `kind` makes them different from other calls.
fn junk(world: &World, kind: u8, count: u32, hours: u64) -> Vec<Vec<u8>> {
    let expires = world.now() / 1000 + hours * 3600;
    (0..count)
        .map(|i| seal(SealTo::Pair(&[kind; 32]), &i.to_be_bytes(), expires).unwrap())
        .collect()
}

/// Bytes that cannot be compressed, like a real photo.
fn photo() -> Vec<u8> {
    let mut x = 1u64;
    let next = |_| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x as u8
    };
    (0..60_000).map(next).collect()
}

// ── People ──────────────────────────────────────────────────────────

#[test]
fn deleting_a_contact_does_not_break_a_group_with_them() {
    let (mut world, group) = trip();
    let cem = world.id(2);
    world.send(0, 2, "private");
    world.run();
    world.node(0).delete_contact(&cem).unwrap();
    assert_eq!(world.node(0).contacts().unwrap().len(), 1);
    assert!(world.chat(0, 2).is_empty());

    let sent = world.node(0).send_text(&group, "hi").unwrap().id;
    world.run();
    assert_eq!(world.status(0, &sent), Status::Delivered);
    assert_eq!(world.texts(2, &group), ["hi"]);
    world.node(0).remove_group_member(&group, &cem).unwrap();
    world.run();
    assert!(!world.node(2).group(&group).unwrap().active);
    world.node(0).leave_group(&group).unwrap();
    world.node(0).delete_group(&group).unwrap();
}

#[test]
fn many_requests_do_not_push_a_group_member_out() {
    let (mut world, group) = trip();
    world.node(1).send_text(&group, "hi").unwrap();
    world.run();
    // Ben is a request on Cem's phone, and the oldest one.
    let direct = Body::Text {
        group: None,
        text: "psst".into(),
    };
    let packet = world.forge(1, 2, direct);
    world.inject(2, &packet);
    let invite = world.node(2).my_invite().unwrap();
    world.node(2).reset_invites().unwrap();
    for i in 0..Config::default().max_contact_requests {
        let stranger = world.add_phone(&format!("S{i}"), Config::default());
        world.node(stranger).add_contact(&invite, false).unwrap();
        world.meet(stranger, 2);
    }
    let sent = world.node(2).send_text(&group, "still here").unwrap().id;
    world.run();
    assert_eq!(world.status(2, &sent), Status::Delivered);
}

#[test]
fn a_deleted_person_comes_back_only_with_a_new_request() {
    let mut world = World::new(&["Ana", "Ben", "Carrier"]);
    let invite = world.node(0).my_invite().unwrap();
    world.node(1).add_contact(&invite, true).unwrap();
    world.connect(1, 2);
    world.connect(0, 2);
    let (ana, ben) = (world.id(0), world.id(1));
    world.wait(HOUR);
    world.node(0).delete_contact(&ben).unwrap();
    world.restart(0);
    world.connect(0, 2);
    // The carrier gives the old hello again.
    assert!(world.node(0).contact(&ben).is_err());

    // Nor does the old code, which Ben still has.
    let (old_invite, clock) = (invite, -(HOUR as i64));
    world.node(1).add_contact(&old_invite, true).unwrap();
    world.run();
    assert!(world.node(0).contacts().unwrap().is_empty());

    // Ben scans a new code: that is a new decision of both people. It works
    // also if his clock is behind.
    world.set_clock_wrong(1, clock);
    let invite = world.node(0).my_invite().unwrap();
    world.node(1).add_contact(&invite, true).unwrap();
    world.run();
    assert!(world.node(0).contact(&ben).unwrap().has_session);
    world.node(1).send_text(&ana, "hello again").unwrap();
    world.run();
    assert_eq!(world.chat(0, 1), ["hello again"]);
}

#[test]
fn a_declined_request_is_not_shown_again_every_day() {
    let mut world = World::new(&["Ana", "Ben"]);
    let invite = world.node(0).my_invite().unwrap();
    world.node(0).reset_invites().unwrap();
    world.node(1).add_contact(&invite, false).unwrap();
    let ben = world.id(1);
    let mut shown = 0;
    for _ in 0..8 {
        world.meet(0, 1);
        if !world.node(0).contact_requests().unwrap().is_empty() {
            shown += 1;
            world.node(0).decline_request(&ben).unwrap();
        }
        world.wait(DAY + 2 * HOUR);
    }
    assert_eq!(shown, 1);
}

#[test]
fn a_declined_group_member_cannot_come_back_with_an_old_message() {
    let (mut world, group) = trip();
    let ben = world.id(1);
    // Ben and Cem know each other only from the group.
    world.node(1).send_text(&group, "hi").unwrap();
    world.run();
    let old = Body::Text {
        group: None,
        text: "psst".into(),
    };
    let first = world.forge(1, 2, old.clone());
    let second = world.forge(1, 2, old);
    world.inject(2, &first);
    world.pass(MINUTE);
    world.node(2).decline_request(&ben).unwrap();
    world.inject(2, &second);
    let contact = world.node(2).contact(&ben).unwrap();
    assert_eq!(contact.relationship, Relationship::GroupPeer);
    assert!(world.chat(2, 1).is_empty());
}

#[test]
fn a_new_scan_repairs_a_session_that_only_one_phone_has() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    let ana = world.id(0);
    world.node(1).delete_contact(&ana).unwrap();
    world.wait(HOUR);
    // Written for the session that Ben does not have any more.
    let old = world.send(0, 1, "are you there?");
    world.meet(0, 1);
    assert_eq!(world.status(0, &old), Status::Sent);

    let invite = world.node(1).my_invite().unwrap();
    world.node(0).add_contact(&invite, true).unwrap();
    let new = world.send(0, 1, "are you ok?");
    world.connect(0, 1);
    assert_eq!(world.status(0, &old), Status::Delivered);
    assert_eq!(world.status(0, &new), Status::Delivered);
    assert_eq!(world.chat(1, 0), ["are you there?", "are you ok?"]);
}

#[test]
fn a_session_that_was_never_answered_starts_again() {
    for days in [6, 10, 13, 15, 31, 60] {
        let mut world = World::new(&["Ana", "Ben", "Cem"]);
        world.pair(0, 2);
        // Ben scans Ana's code. Ana's answer does not reach him.
        let invite = world.node(0).my_invite().unwrap();
        world.node(1).add_contact(&invite, true).unwrap();
        let hello = world.packets_of(1).pop().unwrap();
        world.inject(0, &hello);
        let (ben, cem) = (world.id(1), world.id(2));
        assert!(world.node(0).contact(&ben).unwrap().has_session);
        let members = [ben.clone(), cem];
        let group = world.node(0).create_group("Trip", &members).unwrap().id;
        for _ in 0..days {
            world.wait(DAY);
        }
        // Signal refuses to use an unanswered session after 30 days. That must
        // not stop the message to Cem.
        world.node(0).send_text(&group, "to all").unwrap();
        world.meet(0, 2);
        assert_eq!(world.texts(2, &group), ["to all"], "{days} days");

        let sent = world.send(0, 1, "hello Ben");
        world.connect(0, 1);
        for _ in 0..3 {
            world.wait(MINUTE);
        }
        assert_eq!(world.status(0, &sent), Status::Delivered, "{days} days");
        assert_eq!(world.texts(1, &group), ["to all"], "{days} days");
    }
}

#[test]
fn a_hello_with_an_impossible_time_does_not_crash_the_phone() {
    let mut world = World::new(&["Ana"]);
    let phone = &world.phones[0];
    let db = Database::open(&phone.path, &phone.key).unwrap();
    let ana = IdentityKeyPair::try_from(db.setting("identity").unwrap().unwrap().as_slice());
    let ana = ana.unwrap();
    let mallory = generate();
    let keys = OneTimeKeys::generate(&mallory).unwrap();
    let hello = Hello {
        identity_key: mallory.identity_key().serialize().to_vec(),
        name: "Mallory".into(),
        registration_id: 1,
        pre_key_id: 1,
        signed_pre_key: keys.signed.public_key.serialize().to_vec(),
        signed_pre_key_signature: keys.signed_signature,
        kyber_pre_key: keys.kyber.public_key.serialize().to_vec(),
        kyber_pre_key_signature: keys.kyber_signature,
        seal_key: [1; 32],
        token: None,
        created_at_ms: u64::MAX,
    };
    let signed = hello.sign(&mallory, ana.identity_key()).unwrap();
    let expires = world.now() / 1000 + 3600;
    let packet = seal(SealTo::Hello(ana.identity_key()), &signed, expires).unwrap();
    world.inject(0, &packet);
    assert_eq!(world.node(0).stats().unwrap().refused_packets, 1);
    assert!(world.node(0).contact_requests().unwrap().is_empty());
}

// ── Messages ────────────────────────────────────────────────────────

#[test]
fn receipts_are_not_confirmed_again_after_a_restart() {
    let mut world = World::new(&["Ana", "Ben", "Carrier"]);
    world.pair(0, 1);
    world.connect(0, 2);
    world.connect(1, 2);
    for i in 0..10 {
        world.send(0, 1, &format!("{i}"));
        world.wait(1000);
    }
    let before = world.node(2).stats().unwrap().carried_packets;
    for round in 0..12 {
        let phone = round % 2;
        world.restart(phone);
        world.connect(phone, 2);
        world.wait(MINUTE);
    }
    assert_eq!(world.node(2).stats().unwrap().carried_packets, before);
}

#[test]
fn a_neighbour_with_thousands_of_newer_packets_still_offers_the_old_ones() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    world.send(0, 1, "help me");
    let count = Config::default().sync_max_ids as u32 + 50;
    world.node(0).link_connected("crowd", LinkKind::Wifi);
    for packet in junk(&world, 3, count, 20) {
        world.node(0).receive("crowd", &as_piece(&packet)).unwrap();
    }
    world.node(0).link_disconnected("crowd");
    world.connect(0, 1);
    // Two million bytes fit into the first minute. The rest comes after it.
    world.wait(MINUTE);
    assert_eq!(world.chat(1, 0), ["help me"]);
}

#[test]
fn a_message_is_sent_only_when_the_radio_has_sent_the_last_piece() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    let node = world.node(0);
    node.link_connected("l", LinkKind::Bluetooth);
    while node.next_piece("l", MTU).unwrap().is_some() {}
    let sent = world.send(0, 1, "text");
    // 1024 bytes in pieces of 509 bytes: the third one is the last.
    for _ in 0..3 {
        assert!(world.node(0).next_piece("l", MTU).unwrap().is_some());
    }
    assert_eq!(world.status(0, &sent), Status::Waiting);
    // The app must ask again to report it.
    assert_eq!(world.node(0).links_waiting(), ["l"]);
    world.node(0).link_send_failed("l");
    assert!(world.node(0).links_waiting().is_empty());
    assert_eq!(world.status(0, &sent), Status::Waiting);
    world.node(0).link_disconnected("l");

    world.connect(0, 1);
    assert_eq!(world.status(0, &sent), Status::Delivered);
    world.disconnect(0, 1);

    // The radio took everything, and no receipt came back.
    let node = world.node(0);
    node.link_connected("l", LinkKind::Bluetooth);
    while node.next_piece("l", MTU).unwrap().is_some() {}
    let sent = world.send(0, 1, "text");
    while world.node(0).next_piece("l", MTU).unwrap().is_some() {}
    assert_eq!(world.status(0, &sent), Status::Sent);
}

#[test]
fn a_public_message_shows_if_somebody_got_it() {
    let mut world = World::new(&["Ana", "Ben"]);
    let first = world.node(0).send_text("broadcast", "north gate").unwrap();
    assert_eq!(first.status, Some(Status::Waiting));
    world.meet(0, 1);
    assert_eq!(world.status(0, &first.id), Status::Sent);

    let second = world.node(0).send_text("broadcast", "south gate").unwrap();
    world.events(0);
    world.wait(DAY + 2 * HOUR);
    assert_eq!(world.status(0, &second.id), Status::Failed);
    let failed = Event::StatusChanged {
        message_id: second.id,
        status: Status::Failed,
    };
    assert_eq!(world.events(0), [failed]);
    // The first one is still "sent".
    assert_eq!(world.status(0, &first.id), Status::Sent);

    // In a group with nobody else there is nothing to wait for.
    let group = world.node(0).create_group("Empty", &[]).unwrap().id;
    let alone = world.node(0).send_text(&group, "x").unwrap();
    assert_eq!(alone.status, None);
}

#[test]
fn a_photo_that_many_short_messages_overtook_still_arrives() {
    for rounds in [2, 3, 5, 6, 8, 12] {
        let mut world = World::new(&["Ana", "Ben"]);
        world.pair(0, 1);
        let ben = world.id(1);
        world.connect(0, 1);
        // One piece of the photo is lost.
        let mut long_pieces = 0;
        world.interfere = Some(Box::new(move |piece| {
            long_pieces += usize::from(piece.len() == MTU);
            long_pieces != 40
        }));
        let node = world.node(0);
        let sent = node.send_media(&ben, MediaKind::Image, &photo()).unwrap();
        world.run();
        world.interfere = None;
        assert_eq!(world.status(0, &sent.id), Status::Sent);
        for i in 0..rounds {
            world.send(0, 1, &format!("{i}"));
            world.run();
            world.pass(1000);
        }
        for _ in 0..3 {
            world.wait(MINUTE);
        }
        let status = world.status(0, &sent.id);
        assert_eq!(status, Status::Delivered, "{rounds} messages");
        assert_eq!(world.node(1).stats().unwrap().refused_packets, 0);
    }
}

#[test]
fn the_largest_photo_fits_into_the_first_message_of_a_session() {
    let mut world = World::new(&["Ana", "Ben"]);
    let invite = world.node(1).my_invite().unwrap();
    world.node(0).add_contact(&invite, true).unwrap();
    let ben = world.id(1);
    let node = world.node(0);
    let sent = node.send_media(&ben, MediaKind::Image, &photo()).unwrap();
    world.connect(0, 1);
    assert_eq!(world.status(0, &sent.id), Status::Delivered);
}

#[test]
fn an_old_public_message_cannot_be_played_again() {
    let mut world = World::new(&["Ana", "Ben", "New"]);
    let text = "police at the north gate, go south";
    world.node(0).send_text("broadcast", text).unwrap();
    let packet = world.packets_of(0).pop().unwrap();
    let anybody = generate();
    let Some(Opened::Public(content)) = open(&packet, &[], anybody.private_key()) else {
        panic!("everybody can read a public message");
    };
    world.inject(1, &packet);
    assert_eq!(world.texts(1, "broadcast"), [text]);
    for _ in 0..15 {
        world.wait(DAY);
    }
    let expires = world.now() / 1000 + 3600;
    let again = seal(SealTo::Public, &content, expires).unwrap();
    world.inject(1, &again);
    world.inject(2, &again);
    assert_eq!(world.texts(1, "broadcast"), [text]);
    assert!(world.texts(2, "broadcast").is_empty());
}

#[test]
fn a_phone_with_a_wrong_clock_says_so() {
    for hours in [-48, -26, 26, 48] {
        let mut world = World::new(&["Ana", "Ben", "Cem"]);
        world.pair(1, 2);
        for i in 0..5 {
            world.send(1, 2, &format!("{i}"));
        }
        world.set_clock_wrong(0, hours * HOUR as i64);
        assert!(!world.node(0).stats().unwrap().clock_may_be_wrong);
        world.connect(0, 1);
        assert!(
            world.node(0).stats().unwrap().clock_may_be_wrong,
            "{hours} hours"
        );
        // The refused packets are not sent again every minute.
        world.air.clear();
        world.wait(2 * MINUTE);
        let bytes: usize = world.air.iter().map(|(_, piece)| piece.len()).sum();
        assert!(bytes < 1024, "{bytes} bytes in two minutes");

        world.set_clock_wrong(0, 0);
        world.disconnect(0, 1);
        world.connect(0, 1);
        assert!(!world.node(0).stats().unwrap().clock_may_be_wrong);
    }
}

// ── Groups ──────────────────────────────────────────────────────────

#[test]
fn a_group_that_you_left_does_not_come_back() {
    let mut world = World::new(&["Ana", "Ben", "Cem"]);
    world.pair(0, 1);
    world.pair(0, 2);
    let (ben, cem) = (world.id(1), world.id(2));
    let group = world.node(0).create_group("Trip", &[ben]).unwrap().id;
    world.meet(0, 1);
    world.node(1).leave_group(&group).unwrap();
    world.wait(MINUTE);
    // Ana does not know it yet, and sends a new list with Ben in it.
    world.node(0).add_group_member(&group, &cem).unwrap();
    world.connect(0, 1);
    world.connect(0, 2);
    assert!(!world.node(1).group(&group).unwrap().active);
    assert_eq!(world.node(0).group(&group).unwrap().members.len(), 2);
    assert_eq!(world.node(2).group(&group).unwrap().members.len(), 2);
}

#[test]
fn a_message_to_a_group_that_removed_you_is_not_delivered() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    let (ana, ben) = (world.id(0), world.id(1));
    let members = std::slice::from_ref(&ben);
    let group = world.node(0).create_group("Trip", members).unwrap().id;
    world.meet(0, 1);
    world.node(0).remove_group_member(&group, &ben).unwrap();
    // The news gets lost: Ben deletes Ana and adds her again.
    world.node(1).delete_contact(&ana).unwrap();
    world.wait(MINUTE);
    let sent = world.node(1).send_text(&group, "secret plan").unwrap().id;
    let invite = world.node(0).my_invite().unwrap();
    world.node(1).add_contact(&invite, true).unwrap();
    world.connect(0, 1);
    assert!(world.texts(0, &group).is_empty());
    assert_ne!(world.status(1, &sent), Status::Delivered);
    // Ana's phone tells him.
    assert!(!world.node(1).group(&group).unwrap().active);
    for _ in 0..8 {
        world.wait(DAY);
    }
    assert_eq!(world.status(1, &sent), Status::Failed);
}

#[test]
fn a_message_counts_as_delivered_only_when_the_group_is_known() {
    let mut world = World::new(&["Ana", "Ben", "Cem"]);
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        world.pair(a, b);
    }
    let members = [world.id(1), world.id(2)];
    let group = world.node(0).create_group("Trip", &members).unwrap().id;
    world.meet(0, 1);
    let first = world.node(1).send_text(&group, "first").unwrap().id;
    world.connect(1, 2);
    // Cem has the message, but not the member list. He cannot see it.
    assert_eq!(world.status(1, &first), Status::Sent);
    for _ in 0..3 {
        world.wait(DAY);
    }
    let second = world.node(1).send_text(&group, "second").unwrap().id;
    world.connect(0, 2);
    assert_eq!(world.texts(2, &group), ["first", "second"]);
    for _ in 0..3 {
        world.wait(MINUTE);
    }
    // Ana is still missing for "delivered", so look at Ben's list for Cem.
    world.meet(0, 1);
    for message in [first, second] {
        assert_eq!(world.status(1, &message), Status::Delivered);
    }
}

#[test]
fn a_stranger_to_the_group_cannot_make_everybody_send() {
    let mut world = World::new(&["Ana", "Ben", "Cem"]);
    world.pair(0, 1);
    world.pair(0, 2);
    let members = [world.id(1)];
    let group = world.node(0).create_group("Trip", &members).unwrap().id;
    world.connect(0, 1);
    for _ in 0..10 {
        let leave = Body::GroupLeave {
            group: from_hex(&group).unwrap(),
        };
        let packet = world.forge(2, 0, leave);
        world.events(0);
        world.inject(0, &packet);
        assert!(world.events(0).is_empty());
    }
    assert_eq!(world.node(0).group(&group).unwrap().members.len(), 2);
}

#[test]
fn a_member_cannot_replace_a_held_message_of_another_member() {
    let mut world = World::new(&["Ana", "Ben", "Mallory"]);
    world.pair(0, 1);
    world.pair(0, 2);
    let (ben, mallory) = (world.id(1), world.id(2));
    let phone = &world.phones[0];
    let db = Database::open(&phone.path, &phone.key).unwrap();
    let (id, group) = ([1; 16], [7; 16]);
    db.hold_message(&id, &group, &mallory, b"mallory", 1, 200)
        .unwrap();
    db.hold_message(&id, &group, &ben, b"ben", 2, 200).unwrap();
    let held = db.take_held(&"07".repeat(16)).unwrap();
    assert_eq!(
        held,
        [(mallory, b"mallory".to_vec()), (ben, b"ben".to_vec())]
    );
}

// ── Neighbours ──────────────────────────────────────────────────────

#[test]
fn a_full_memory_does_not_make_packets_go_around_without_an_end() {
    let config = Config {
        seen_max_ids: 100,
        relay_max_packets: 50,
        ..Config::default()
    };
    let mut world = World::with_config(&["Ana", "Ben", "Cem"], config);
    for packet in junk(&world, 3, 120, 30) {
        for phone in 0..3 {
            world.inject(phone, &packet);
        }
    }
    for (a, b) in [(0, 1), (1, 2), (0, 2)] {
        world.connect(a, b);
    }
    world.air.clear();
    let honest = junk(&world, 9, 1, 1).pop().unwrap();
    world.inject(0, &honest);
    // This would never return before.
    world.run();
    let pieces = world.air.len();
    assert!(pieces <= 6 * 3, "{pieces} pieces for one packet");
    // The same packet again changes nothing.
    let before = world.node(0).stats().unwrap();
    world.inject(0, &honest);
    assert_eq!(world.node(0).stats().unwrap(), before);
}

#[test]
fn the_memory_is_empty_after_all_packets_expired() {
    let config = Config {
        seen_max_ids: 100,
        relay_max_packets: 50,
        relay_budget_bytes: 200 * 1024,
        ..Config::default()
    };
    let mut world = World::with_config(&["Ana"], config);
    for packet in junk(&world, 3, 300, 24) {
        world.inject(0, &packet);
        world.inject(0, &packet);
    }
    let full = world.node(0).stats().unwrap();
    assert_eq!(full.carried_packets, 50);
    assert_eq!(full.carried_bytes, 50 * 1024);
    world.wait(2 * DAY);
    let empty = world.node(0).stats().unwrap();
    assert_eq!((empty.carried_packets, empty.carried_bytes), (0, 0));
}

#[test]
fn a_neighbour_that_offers_without_an_end_does_not_fill_the_memory() {
    let mut world = World::new(&["Ana"]);
    let config = Config::default();
    world.node(0).link_connected("x", LinkKind::Wifi);
    let mut number = 0u64;
    for _ in 0..500 {
        let mut frame = vec![2]; // "I have"
        for _ in 0..config.sync_max_ids {
            number += 1;
            let id = number.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            frame.extend_from_slice(&id.to_be_bytes());
        }
        let mut piece = vec![0x80];
        piece.extend_from_slice(&(frame.len() as u32).to_be_bytes());
        piece.extend_from_slice(&frame);
        world.node(0).receive("x", &piece).unwrap();
    }
    let mut waiting = 0;
    while let Some(piece) = world.node(0).next_piece("x", 1 << 20).unwrap() {
        waiting += piece.len();
    }
    // 8 bytes for each packet that fits into the memory, and a little more.
    assert!(waiting <= 9 * config.relay_max_packets, "{waiting} bytes");
}

#[test]
fn many_links_together_have_a_limit() {
    let config = Config {
        all_wifi_bytes_per_minute: 64 * 1024,
        max_links: 8,
        ..Config::default()
    };
    let mut world = World::with_config(&["Ana"], config);
    // The attacker uses the whole limit under several names.
    for (i, packet) in junk(&world, 3, 200, 1).iter().enumerate() {
        let name = format!("attacker{}", i % 4);
        if i < 4 {
            world.node(0).link_connected(&name, LinkKind::Wifi);
        }
        world.node(0).receive(&name, &as_piece(packet)).unwrap();
    }
    let taken = world.node(0).stats().unwrap().carried_packets;
    assert!(taken <= 64, "{taken} packets");
    // Another phone still has its share.
    world.node(0).link_connected("ben", LinkKind::Wifi);
    let honest = junk(&world, 9, 1, 1).pop().unwrap();
    world.node(0).receive("ben", &as_piece(&honest)).unwrap();
    let stats = world.node(0).stats().unwrap();
    assert_eq!(stats.carried_packets, taken + 1);
    // Bluetooth has its own limit, and the next minute starts at zero.
    world.pass(MINUTE);
    let next = junk(&world, 5, 1, 1).pop().unwrap();
    world
        .node(0)
        .receive("attacker0", &as_piece(&next))
        .unwrap();
    assert_eq!(world.node(0).stats().unwrap().carried_packets, taken + 2);
}

#[test]
fn the_author_carries_a_packet_as_long_as_the_others() {
    let mut world = World::new(&["Ana", "Ben", "Carrier"]);
    world.pair(0, 1);
    world.connect(0, 2);
    let sent = world.send(0, 1, "x");
    world.run();
    let packets = |world: &mut World, phone| -> Vec<_> {
        let packets = world.packets_of(phone);
        packets.iter().map(|p| packet_id(p)).collect()
    };
    let ids = packets(&mut world, 0);
    world.connect(1, 2);
    assert_eq!(world.status(0, &sent), Status::Delivered);
    // A phone that drops a packet after the receipt shows that it wrote it.
    let after = packets(&mut world, 0);
    assert!(ids.iter().all(|id| after.contains(id)));
    // It does not count as a packet of another person.
    let undelivered = world.node(0).stats().unwrap().undelivered;
    assert_eq!(undelivered, 0);
}

#[test]
fn the_keys_for_the_outside_of_packets_change() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    let ben = world.id(1);
    let before = world.node(0).contact(&ben).unwrap();
    world.connect(0, 1);
    let mut sent = vec![];
    for i in 0..200 {
        // Some messages are late: they still use the old key.
        if i % 10 == 0 {
            world.disconnect(0, 1);
        }
        if i % 10 == 5 {
            world.connect(0, 1);
        }
        sent.push((i % 2, world.send(i % 2, 1 - i % 2, "x")));
        world.wait(HOUR);
    }
    let after = world.node(0).contact(&ben).unwrap();
    assert_ne!(after.inbound_key, before.inbound_key);
    assert_ne!(after.outbound_key, before.outbound_key);
    assert_ne!(after.old_inbound_key, Some(before.inbound_key));
    for (phone, message) in sent {
        assert_eq!(world.status(phone, &message), Status::Delivered);
    }
    for phone in 0..2 {
        assert_eq!(world.node(phone).stats().unwrap().refused_packets, 0);
    }
}

// ── Searches ────────────────────────────────────────────────────────

#[test]
fn friends_find_each_other_in_a_crowd_of_searches() {
    let others = 30;
    let names: Vec<String> = (0..others + 2).map(|i| format!("P{i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut world = World::new(&names);
    for i in 0..others {
        let phrase = format!("unrelated phrase {i}");
        world.node(i).search_phrase(&phrase).unwrap();
    }
    for friend in [others, others + 1] {
        world
            .node(friend)
            .search_phrase("blue horse river")
            .unwrap();
    }
    // The two friends are at the two ends of the crowd.
    world.connect(others, 0);
    for i in 0..others - 1 {
        world.connect(i, i + 1);
    }
    world.connect(others - 1, others + 1);
    for friend in [others, others + 1] {
        assert_eq!(world.node(friend).contacts().unwrap().len(), 1);
    }
}

#[test]
fn short_phone_numbers_match_with_and_without_the_country_code() {
    for (country, first, second) in [
        ("+852", "9123 4567", "6765 4321"),    // Hong Kong: 8 digits
        ("+354", "581 2345", "692 2345"),      // Iceland: 7 digits
        ("+972", "52-123-4567", "54-7654321"), // Israel: 9 digits, or 10 with a 0
    ] {
        let mut world = World::new(&["Ana", "Ben"]);
        world.connect(0, 1);
        let full = |number: &str| format!("{country} {number}");
        world
            .node(0)
            .search_phone(&full(first), &full(second))
            .unwrap();
        world.node(1).search_phone(second, first).unwrap();
        world.run();
        assert_eq!(world.node(0).contacts().unwrap().len(), 1, "{country}");
        assert_eq!(world.node(1).contacts().unwrap().len(), 1, "{country}");
    }
}

#[test]
fn a_cancelled_search_finds_nobody() {
    let mut world = World::new(&["Ana", "Ben"]);
    let search = world.node(0).search_phrase("blue horse river").unwrap();
    world.node(0).cancel_search(&search.id).unwrap();
    world.node(1).search_phrase("blue horse river").unwrap();
    world.connect(0, 1);
    for _ in 0..3 {
        world.wait(MINUTE);
    }
    for phone in 0..2 {
        assert!(world.node(phone).contacts().unwrap().is_empty());
    }
    // The announcement is not made again when its packet ends.
    world.wait(2 * DAY);
    assert!(world.packets_of(0).is_empty());
}

// ── Battery ─────────────────────────────────────────────────────────

const SECOND: i64 = 1_798_761_600;

#[test]
fn the_strongest_search_has_a_limit_and_then_a_rest() {
    let power = PowerManager::with_defaults();
    power.update_connected_peers(1);
    // A neighbour that is slow to take the data.
    power.set_has_pending_outbound(true);
    let limit = i64::from(power.config().high_duration_limit_secs);
    let mut in_a_row = 0;
    let mut total = 0;
    for second in 0..600 {
        power.on_data_activity(SECOND + second);
        if power.evaluate(SECOND + second).tier == PowerTier::High {
            in_a_row += 1;
            total += 1;
        } else {
            in_a_row = 0;
        }
        assert!(in_a_row <= limit, "{in_a_row} seconds in a row");
    }
    assert!((270..=330).contains(&total), "{total} of 600 seconds");
}

#[test]
fn a_clock_that_is_set_back_does_not_keep_the_radio_busy() {
    let power = PowerManager::with_defaults();
    power.on_data_activity(SECOND);
    power.evaluate(SECOND);
    let yesterday = SECOND - 24 * 3600;
    power.evaluate(yesterday);
    let later = power.evaluate(yesterday + 3600);
    assert_eq!(later.tier, PowerTier::LowPower);
}

#[test]
fn the_first_minute_searches_without_rests() {
    let power = PowerManager::with_defaults();
    power.on_start(SECOND);
    let first = power.evaluate(SECOND + 1);
    assert_eq!(first.tier, PowerTier::Balanced);
    assert!(!first.use_burst_mode);
    assert_eq!(power.evaluate(SECOND + 61).tier, PowerTier::LowPower);
}
