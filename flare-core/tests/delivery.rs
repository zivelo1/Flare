//! Messages arrive: directly, over other phones, late, after a restart, and
//! over a bad connection.

mod common;

use common::*;
use flare_core::node::Event;
use flare_core::protocol::content::MediaKind;
use flare_core::storage::database::{Relationship, Status};

#[test]
fn one_scan_connects_both_people() {
    let mut world = World::new(&["Ana", "Ben"]);
    let invite = world.node(1).my_invite().unwrap();
    world.node(0).add_contact(&invite, true).unwrap();
    world.connect(0, 1);

    let (ana, ben) = (world.id(0), world.id(1));
    let seen_by_ana = world.node(0).contact(&ben).unwrap();
    assert_eq!(seen_by_ana.name(), "Ben");
    assert!(seen_by_ana.has_session && seen_by_ana.verified);
    let seen_by_ben = world.node(1).contact(&ana).unwrap();
    assert_eq!(seen_by_ben.name(), "Ana");
    assert_eq!(seen_by_ben.relationship, Relationship::Contact);
    assert!(seen_by_ben.has_session);
    assert!(!seen_by_ben.verified, "Ben did not check Ana's key himself");
    assert_eq!(
        world.node(0).safety_number(&ben).unwrap(),
        world.node(1).safety_number(&ana).unwrap()
    );
}

#[test]
fn a_conversation_with_all_statuses() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    let first = world.send(0, 1, "hello");
    assert_eq!(world.status(0, &first), Status::Waiting);
    world.connect(0, 1);
    assert_eq!(world.status(0, &first), Status::Delivered);
    let events = world.events(1);
    assert!(matches!(&events[..], [Event::MessageReceived { .. }]));

    let ana = world.id(0);
    assert_eq!(world.node(1).conversations().unwrap()[0].unread, 1);
    world.node(1).mark_read(&ana, true).unwrap();
    world.run();
    assert_eq!(world.status(0, &first), Status::Read);
    assert_eq!(world.node(1).conversations().unwrap()[0].unread, 0);

    for i in 0..50 {
        world.send(i % 2, 1 - i % 2, &format!("message {i}"));
        world.wait(1000);
    }
    assert_eq!(world.chat(0, 1).len(), 51);
    assert_eq!(world.chat(0, 1), world.chat(1, 0));
    assert_eq!(world.phones[0].node.stats().unwrap().undelivered, 0);
}

#[test]
fn read_receipts_are_sent_only_if_the_user_wants_it() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    let message = world.send(0, 1, "hello");
    world.connect(0, 1);
    let ana = world.id(0);
    world.node(1).mark_read(&ana, false).unwrap();
    world.run();
    assert_eq!(world.status(0, &message), Status::Delivered);
}

#[test]
fn messages_written_before_the_first_meeting_wait_for_the_keys() {
    let mut world = World::new(&["Ana", "Ben"]);
    let invite = world.node(1).my_invite().unwrap();
    world.node(0).add_contact(&invite, false).unwrap();
    let ids: Vec<String> = (0..3).map(|i| world.send(0, 1, &format!("{i}"))).collect();
    world.wait(HOUR);
    world.meet(0, 1);
    assert_eq!(world.chat(1, 0), ["0", "1", "2"]);
    for id in ids {
        assert_eq!(world.status(0, &id), Status::Delivered);
    }
}

#[test]
fn a_message_travels_over_phones_that_cannot_read_it() {
    // Ana and Dan are never close to each other.
    let mut world = World::new(&["Ana", "Ben", "Cem", "Dan"]);
    let invite = world.node(3).my_invite().unwrap();
    world.node(0).add_contact(&invite, false).unwrap();
    for (a, b) in [(0, 1), (1, 2), (2, 3)] {
        world.connect(a, b);
    }
    let message = world.send(0, 3, "over three hops");
    world.run();
    assert_eq!(world.chat(3, 0), ["over three hops"]);
    assert_eq!(world.status(0, &message), Status::Delivered);
    for carrier in [1, 2] {
        assert!(world.node(carrier).contacts().unwrap().is_empty());
        assert!(world.node(carrier).conversations().unwrap().is_empty());
        assert!(world.events(carrier).is_empty());
    }
}

#[test]
fn a_phone_carries_a_message_from_one_place_to_another() {
    let mut world = World::new(&["Ana", "Ben", "Courier"]);
    world.pair(0, 1);
    let message = world.send(0, 1, "carried");
    world.meet(0, 2);
    assert_eq!(world.status(0, &message), Status::Sent);
    world.wait(5 * HOUR);
    world.meet(2, 1);
    assert_eq!(world.chat(1, 0), ["carried"]);
    assert_eq!(world.status(0, &message), Status::Sent);
    // The confirmation travels back the same way.
    world.meet(2, 0);
    assert_eq!(world.status(0, &message), Status::Delivered);
}

#[test]
fn nothing_is_lost_when_the_app_restarts() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    let message = world.send(0, 1, "before the restart");
    world.restart(0);
    world.restart(1);
    world.meet(0, 1);
    assert_eq!(world.chat(1, 0), ["before the restart"]);
    assert_eq!(world.status(0, &message), Status::Delivered);
}

#[test]
fn a_message_is_sent_again_after_its_packet_expires() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    let message = world.send(0, 1, "three days late");
    for _ in 0..3 {
        world.wait(DAY);
    }
    world.meet(0, 1);
    assert_eq!(world.chat(1, 0), ["three days late"]);
    assert_eq!(world.status(0, &message), Status::Delivered);
}

#[test]
fn a_message_that_nobody_confirms_fails_and_the_sender_sees_it() {
    let mut world = World::new(&["Ana", "Ben", "Cem"]);
    world.pair(0, 1);
    let encrypted = world.send(0, 1, "Ben is gone");
    let invite = world.node(2).my_invite().unwrap();
    world.node(0).add_contact(&invite, false).unwrap();
    let never_met = world.send(0, 2, "Cem was never here");
    for _ in 0..9 {
        world.wait(DAY);
    }
    assert_eq!(world.status(0, &encrypted), Status::Failed);
    assert_eq!(world.status(0, &never_met), Status::Failed);
    let failed = |event: &Event| {
        matches!(
            event,
            Event::StatusChanged {
                status: Status::Failed,
                ..
            }
        )
    };
    assert_eq!(world.events(0).iter().filter(|e| failed(e)).count(), 2);
}

#[test]
fn a_lost_confirmation_is_sent_again_and_the_message_appears_once() {
    let mut world = World::new(&["Ana", "Ben", "Courier"]);
    world.pair(0, 1);
    let message = world.send(0, 1, "once");
    world.meet(0, 2);
    world.meet(2, 1);
    // The courier never comes back. Ana's packet and Ben's answer expire.
    world.wait(DAY + 2 * HOUR);
    assert_eq!(world.status(0, &message), Status::Sent);
    world.meet(0, 1);
    assert_eq!(world.status(0, &message), Status::Delivered);
    assert_eq!(world.chat(1, 0), ["once"]);
}

#[test]
fn both_people_scan_at_the_same_time() {
    let mut world = World::new(&["Ana", "Ben"]);
    let (a, b) = (
        world.node(0).my_invite().unwrap(),
        world.node(1).my_invite().unwrap(),
    );
    world.node(0).add_contact(&b, true).unwrap();
    world.node(1).add_contact(&a, true).unwrap();
    world.send(0, 1, "from Ana");
    world.send(1, 0, "from Ben");
    world.connect(0, 1);
    for i in 0..10 {
        world.send(i % 2, 1 - i % 2, &format!("{i}"));
        world.wait(1000);
    }
    assert_eq!(world.chat(0, 1).len(), 12);
    let mut left = world.chat(0, 1);
    let mut right = world.chat(1, 0);
    left.sort();
    right.sort();
    assert_eq!(left, right);
    assert_eq!(world.phones[0].node.stats().unwrap().undelivered, 0);
    assert_eq!(world.phones[1].node.stats().unwrap().undelivered, 0);
}

#[test]
fn a_deleted_contact_can_be_added_again() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    let (ana, ben) = (world.id(0), world.id(1));
    world.node(1).delete_contact(&ana).unwrap();
    assert!(world.node(1).contact(&ana).is_err());
    let lost = world.send(0, 1, "Ben cannot read this yet");
    world.meet(0, 1);
    assert_eq!(world.status(0, &lost), Status::Sent);

    world.wait(MINUTE);
    let invite = world.node(0).my_invite().unwrap();
    world.node(1).add_contact(&invite, false).unwrap();
    world.connect(0, 1);
    assert_eq!(world.status(0, &lost), Status::Delivered);
    assert_eq!(world.chat(1, 0), ["Ben cannot read this yet"]);
    world.node(1).send_text(&ana, "I am back").unwrap();
    world.run();
    assert!(world.texts(0, &ben).contains(&"I am back".to_string()));
}

#[test]
fn photos_and_voice_arrive_unchanged_and_stay_visible_for_the_sender() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    let (ana, ben) = (world.id(0), world.id(1));
    let photo: Vec<u8> = (0..60_000u32).map(|i| (i * 31 % 251) as u8).collect();
    let sent = world
        .node(0)
        .send_media(&ben, MediaKind::Image, &photo)
        .unwrap();
    world.wait(1000);
    world
        .node(0)
        .send_media(&ben, MediaKind::Voice, b"voice")
        .unwrap();
    world.connect(0, 1);
    // The list has no photos and sounds, so a long chat needs little memory.
    let list = world.node(1).messages(&ana).unwrap();
    assert!(list.iter().all(|m| m.body.is_empty()));
    let received = |i: usize| world.phones[1].node.message(&list[i].id).unwrap().body;
    assert_eq!(received(0), photo);
    assert_eq!(received(1), b"voice");
    assert_eq!(world.node(0).message(&sent.id).unwrap().body, photo);
    assert_eq!(world.status(0, &sent.id), Status::Delivered);
    let too_large = vec![1u8; 60_001];
    assert!(world
        .node(0)
        .send_media(&ben, MediaKind::Image, &too_large)
        .is_err());
}

#[test]
fn messages_arrive_over_a_connection_that_loses_pieces() {
    for mtu in [20, 182, MTU] {
        let mut world = World::new(&["Ana", "Ben"]);
        world.pair(0, 1);
        world.mtu = mtu;
        let mut count = 0u32;
        // Every 13th piece is lost.
        world.interfere = Some(Box::new(move |_| {
            count += 1;
            !count.is_multiple_of(13)
        }));
        let ids: Vec<String> = (0..5).map(|i| world.send(0, 1, &format!("{i}"))).collect();
        world.connect(0, 1);
        for _ in 0..200 {
            world.wait(MINUTE);
        }
        let delivered = ids
            .iter()
            .filter(|id| world.status(0, id) == Status::Delivered)
            .count();
        if mtu > 20 {
            assert_eq!(delivered, 5, "with {mtu} bytes per piece");
        }
        // With 20 bytes per piece a packet needs 54 pieces, so losing every
        // 13th piece stops everything. It must fail without damage.
        world.interfere = None;
        world.wait(MINUTE);
        world.wait(MINUTE);
        assert_eq!(world.chat(1, 0).len(), 5, "with {mtu} bytes per piece");
    }
}

#[test]
fn a_broadcast_reaches_everybody_once() {
    let mut world = World::new(&["Ana", "Ben", "Cem"]);
    world.connect(0, 1);
    world.connect(1, 2);
    world.connect(0, 2);
    world
        .node(0)
        .send_text("broadcast", "water at the north gate")
        .unwrap();
    world.run();
    for phone in [1, 2] {
        let messages = world.node(phone).messages("broadcast").unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].sender_name, "Ana");
        assert_eq!(messages[0].body, b"water at the north gate");
    }
}

#[test]
fn a_crowd_of_twelve_phones_delivers_everything() {
    const PHONES: usize = 12;
    let names: Vec<String> = (0..PHONES).map(|i| format!("Person {i}")).collect();
    let mut world = World::new(&names.iter().map(String::as_str).collect::<Vec<_>>());
    // A ring: each phone reaches only its two neighbours.
    for i in 0..PHONES {
        let invite = world.node((i + 6) % PHONES).my_invite().unwrap();
        world.node(i).add_contact(&invite, false).unwrap();
        world.connect(i, (i + 1) % PHONES);
    }
    let sent: Vec<(usize, String)> = (0..PHONES)
        .map(|i| (i, world.send(i, (i + 6) % PHONES, &format!("from {i}"))))
        .collect();
    world.run();
    for (phone, message) in sent {
        assert_eq!(world.status(phone, &message), Status::Delivered);
    }
}
