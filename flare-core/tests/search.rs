//! Finding people with a shared phrase or two phone numbers.

mod common;

use common::*;
use flare_core::config::Config;
use flare_core::crypto::random;
use flare_core::crypto::seal::{seal, SealTo};
use flare_core::node::Event;
use flare_core::protocol::content::{encode, Public};
use flare_core::protocol::invite::Invite;
use flare_core::protocol::search::Search;
use flare_core::storage::database::Relationship;

#[test]
fn two_people_with_the_same_phrase_find_each_other() {
    let mut world = World::new(&["Ana", "Carrier", "Ben"]);
    world.connect(0, 1);
    world.connect(1, 2);
    world.node(0).search_phrase("Blue  Horse RIVER").unwrap();
    world.run();
    world.node(2).search_phrase("blue horse river ").unwrap();
    world.run();

    let (ana, ben) = (world.id(0), world.id(2));
    for (phone, other) in [(0, &ben), (2, &ana)] {
        let contact = world.node(phone).contact(other).unwrap();
        assert!(contact.has_session);
        assert!(!contact.verified, "a phrase does not prove who it is");
        assert_eq!(contact.relationship, Relationship::Contact);
        assert!(world.node(phone).searches().is_empty());
        let events = world.events(phone);
        let matched =
            |e: &Event| matches!(e, Event::SearchMatched { contact_id, .. } if contact_id == other);
        assert_eq!(events.iter().filter(|e| matched(e)).count(), 1);
    }
    world.node(0).send_text(&ben, "found you").unwrap();
    world.run();
    assert_eq!(world.texts(2, &ana), ["found you"]);
    assert!(world.node(1).contacts().unwrap().is_empty());
    let air: Vec<u8> = world.air.iter().flat_map(|(_, p)| p.clone()).collect();
    assert!(!contains(&air, b"horse"));
}

#[test]
fn different_phrases_do_not_match() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.connect(0, 1);
    world.node(0).search_phrase("blue horse river").unwrap();
    world.node(1).search_phrase("blue horse rivers").unwrap();
    world.run();
    for phone in [0, 1] {
        assert!(world.node(phone).contacts().unwrap().is_empty());
        assert!(world.node(phone).contact_requests().unwrap().is_empty());
        assert_eq!(world.node(phone).searches().len(), 1);
    }
}

#[test]
fn two_people_find_each_other_with_their_phone_numbers() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.connect(0, 1);
    // The same numbers, with and without the country code.
    let (ana, ben) = ("+49 151 2345 6789", "0171-9876-5432");
    world.node(0).search_phone(ana, "+49 171 98765432").unwrap();
    world.node(1).search_phone(ben, "0151 23456789").unwrap();
    world.run();
    assert_eq!(world.node(0).contacts().unwrap().len(), 1);
    assert_eq!(world.node(1).contacts().unwrap().len(), 1);
    assert!(world.node(0).search_phone(ana, ana).is_err());
    assert!(world.node(0).search_phone(ana, "123").is_err());
}

#[test]
fn short_phrases_and_too_many_searches_are_refused() {
    let mut world = World::new(&["Ana"]);
    assert!(world.node(0).search_phrase("  a b c  ").is_err());
    for i in 0..5 {
        world
            .node(0)
            .search_phrase(&format!("phrase number {i}"))
            .unwrap();
    }
    assert!(world.node(0).search_phrase("one too many").is_err());
    let first = world.node(0).searches()[0].id.clone();
    world.node(0).cancel_search(&first).unwrap();
    assert_eq!(world.node(0).searches().len(), 4);
}

#[test]
fn a_search_ends_after_a_day_and_survives_a_restart() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.node(0).search_phrase("blue horse river").unwrap();
    world.restart(0);
    assert_eq!(world.node(0).searches().len(), 1);
    world.node(1).search_phrase("blue horse river").unwrap();
    world.connect(0, 1);
    assert_eq!(world.node(0).contacts().unwrap().len(), 1);

    world.node(0).search_phrase("nobody knows this").unwrap();
    world.clear_events();
    world.wait(DAY + HOUR);
    assert!(world.node(0).searches().is_empty());
    assert!(matches!(&world.events(0)[..], [Event::SearchEnded { .. }]));
}

fn public_packet(world: &World, message: &Public) -> Vec<u8> {
    let expires = world.now() / 1000 + 3600;
    seal(SealTo::Public, &encode(message).unwrap(), expires).unwrap()
}

/// The attack on the old version: record the search, then take the place of the
/// other person. Without the phrase, nothing the attacker sends is accepted.
#[test]
fn an_attacker_without_the_phrase_cannot_answer_a_search() {
    let mut world = World::new(&["Ana", "Mallory"]);
    let mallory = Invite::from_link(&world.node(1).my_invite().unwrap()).unwrap();
    world.node(0).search_phrase("blue horse river").unwrap();
    let packet = world.packets_of(0).pop().unwrap();
    let Some(flare_core::crypto::seal::Opened::Public(bytes)) = flare_core::crypto::seal::open(
        &packet,
        &[],
        flare_core::crypto::identity::generate().private_key(),
    ) else {
        panic!("a search is a public packet");
    };
    let Public::Search(announcement) = flare_core::protocol::content::decode(&bytes).unwrap()
    else {
        panic!("Ana published a search");
    };

    let mut guess = Search::by_phrase("wrong guess here", 8, u64::MAX).unwrap();
    let answer = guess.answer(&announcement, &mallory).unwrap();
    let packet = public_packet(&world, &Public::SearchReply(answer));
    world.inject(0, &packet);

    // Send Ana's own share back to her.
    let mut mirror = guess.answer(&announcement, &mallory).unwrap();
    mirror.share = announcement.share.clone();
    let packet = public_packet(&world, &Public::SearchReply(mirror));
    world.inject(0, &packet);
    assert!(world.node(0).contacts().unwrap().is_empty());
    assert_eq!(world.node(0).searches().len(), 1);

    // The same steps with the right phrase work. So the check above is real.
    let mut right = Search::by_phrase("blue horse river", 8, u64::MAX).unwrap();
    let answer = right.answer(&announcement, &mallory).unwrap();
    let packet = public_packet(&world, &Public::SearchReply(answer));
    world.inject(0, &packet);
    assert_eq!(world.node(0).contacts().unwrap().len(), 1);
}

#[test]
fn an_attacker_has_a_limited_number_of_guesses() {
    let config = Config {
        max_search_attempts: 4,
        ..Config::default()
    };
    let mut world = World::with_config(&["Ana"], config);
    world.node(0).search_phrase("blue horse river").unwrap();
    world.clear_events();
    for i in 0..10 {
        let mut guess = Search::by_phrase(&format!("guess number {i}"), 8, u64::MAX).unwrap();
        // The phone with the smaller ID answers. The attacker chooses the ID.
        guess.id = [255 - i; 16];
        let packet = public_packet(&world, &Public::Search(guess.announce()));
        world.inject(0, &packet);
    }
    assert!(world.node(0).searches().is_empty());
    assert!(matches!(&world.events(0)[..], [Event::SearchEnded { .. }]));
    let answers = world.packets_of(0).len();
    assert!(answers <= 4 + 1 + 10, "{answers} packets");
}

#[test]
fn a_search_message_with_rubbish_is_refused() {
    let mut world = World::new(&["Ana"]);
    world.node(0).search_phrase("blue horse river").unwrap();
    for share in [
        vec![],
        vec![0; 33],
        vec![0x53; 33],
        vec![0xFF; 33],
        vec![1; 5000],
    ] {
        let announcement = flare_core::protocol::search::Announcement {
            id: random(),
            share,
        };
        let packet = public_packet(&world, &Public::Search(announcement));
        world.inject(0, &packet);
    }
    assert!(world.node(0).contacts().unwrap().is_empty());
}
