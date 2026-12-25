//! Groups: who is in, who decides, and what outsiders can do.

mod common;

use common::*;
use flare_core::config::Config;
use flare_core::crypto::identity::from_hex;
use flare_core::node::Event;
use flare_core::protocol::content::{Body, GroupMember, GroupState};
use flare_core::storage::database::{Relationship, Status};

/// Ana knows Ben and Cem. Ben and Cem do not know each other.
fn trip() -> (World, String) {
    let mut world = World::new(&["Ana", "Ben", "Cem"]);
    world.pair(0, 1);
    world.pair(0, 2);
    let members = [world.id(1), world.id(2)];
    let group = world.node(0).create_group("Trip", &members).unwrap();
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        world.connect(a, b);
    }
    (world, group.id)
}

#[test]
fn everybody_in_a_group_can_talk_to_everybody() {
    let (mut world, group) = trip();
    for phone in 0..3 {
        let info = world.node(phone).group(&group).unwrap();
        assert_eq!(info.name, "Trip");
        assert_eq!(info.members.len(), 3);
        assert_eq!(info.i_am_admin, phone == 0);
        world
            .node(phone)
            .send_text(&group, &format!("from {phone}"))
            .unwrap();
        world.wait(1000);
    }
    for phone in 0..3 {
        assert_eq!(world.texts(phone, &group), ["from 0", "from 1", "from 2"]);
    }
    // Ben and Cem have a session, but they are not in each other's contacts.
    let cem = world.id(2);
    assert!(world.node(1).contact(&cem).unwrap().has_session);
    assert_eq!(world.node(1).contacts().unwrap().len(), 1);
}

#[test]
fn a_group_message_is_delivered_when_everybody_has_it() {
    let (mut world, group) = trip();
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        world.disconnect(a, b);
    }
    let message = world.node(0).send_text(&group, "hello").unwrap().id;
    world.connect(0, 1);
    world.disconnect(0, 1);
    assert_ne!(world.status(0, &message), Status::Delivered);
    world.connect(0, 2);
    assert_eq!(world.status(0, &message), Status::Delivered);
}

#[test]
fn a_removed_member_gets_no_new_messages() {
    let (mut world, group) = trip();
    world.node(0).send_text(&group, "for all").unwrap();
    world.run();
    let cem = world.id(2);
    world.node(0).remove_group_member(&group, &cem).unwrap();
    world.run();
    world.node(0).send_text(&group, "without Cem").unwrap();
    world.node(1).send_text(&group, "really").unwrap();
    world.run();
    assert_eq!(world.texts(2, &group), ["for all"]);
    assert!(!world.node(2).group(&group).unwrap().active);
    assert!(world.node(2).send_text(&group, "hey").is_err());
    assert_eq!(world.node(1).group(&group).unwrap().members.len(), 2);

    world.node(0).add_group_member(&group, &cem).unwrap();
    world.run();
    world.node(2).send_text(&group, "back").unwrap();
    world.run();
    assert!(world.texts(1, &group).contains(&"back".to_string()));
}

#[test]
fn a_member_can_leave_and_the_creator_can_end_the_group() {
    let (mut world, group) = trip();
    world.node(1).leave_group(&group).unwrap();
    world.run();
    assert_eq!(world.node(0).group(&group).unwrap().members.len(), 2);
    assert_eq!(world.node(2).group(&group).unwrap().members.len(), 2);
    assert!(world.node(0).delete_group(&group).is_err());
    world.node(0).leave_group(&group).unwrap();
    world.run();
    assert!(!world.node(2).group(&group).unwrap().active);
    world.node(0).delete_group(&group).unwrap();
    assert!(world.node(0).groups().unwrap().is_empty());
}

/// A member list with everybody in it, and a new name.
fn state_of(world: &World, group: &str, revision: u32) -> GroupState {
    let members = [0, 1, 2]
        .into_iter()
        .map(|i| {
            let other = (i + 1) % 3;
            let id = world.id(i);
            GroupMember {
                identity_key: world.phones[other].node.contact(&id).unwrap().identity_key,
                name: "x".into(),
            }
        })
        .collect();
    GroupState {
        id: from_hex(group).unwrap(),
        name: "Taken over".into(),
        revision,
        members,
    }
}

#[test]
fn only_the_creator_can_change_a_group() {
    let (mut world, group) = trip();
    let ben = world.id(1);
    let cem = world.id(2);
    assert!(world.node(1).remove_group_member(&group, &cem).is_err());
    assert!(world.node(0).remove_group_member(&group, &ben).is_ok());
    world.run();

    // Ben changes his app and sends the member lists anyway.
    let (mut world, group) = trip();
    world
        .node(1)
        .send_text(&group, "opens the sessions")
        .unwrap();
    world.run();
    let state = state_of(&world, &group, 99);
    for target in [0, 2] {
        let packet = world.forge(1, target, Body::Group(state.clone()));
        world.inject(target, &packet);
        assert_eq!(world.node(target).group(&group).unwrap().name, "Trip");
    }
    // An old list from the creator cannot come back.
    let old = state_of(&world, &group, 1);
    let packet = world.forge(0, 1, Body::Group(old));
    world.inject(1, &packet);
    assert_eq!(world.node(1).group(&group).unwrap().name, "Trip");
}

#[test]
fn an_outsider_cannot_write_into_a_group() {
    let (mut world, group) = trip();
    let outsider = world.add_phone("Mallory", Config::default());
    world.pair(0, outsider);
    let text = Body::Text {
        group: Some(from_hex(&group).unwrap()),
        text: "I was never invited".into(),
    };
    let packet = world.forge(outsider, 0, text);
    world.inject(0, &packet);
    assert!(world.texts(0, &group).is_empty());
    assert!(world.events(0).is_empty());
}

#[test]
fn a_direct_message_from_a_group_member_is_a_request() {
    let (mut world, group) = trip();
    world.node(1).send_text(&group, "hi").unwrap();
    world.run();
    world.clear_events();
    let packet = world.forge(
        1,
        2,
        Body::Text {
            group: None,
            text: "psst".into(),
        },
    );
    world.inject(2, &packet);
    let ben = world.id(1);
    assert!(world.events(2).contains(&Event::ContactRequest {
        contact_id: ben.clone()
    }));
    assert!(world.node(2).send_text(&ben, "yes?").is_err());

    world.node(2).decline_request(&ben).unwrap();
    assert!(world.chat(2, 1).is_empty());
    let contact = world.node(2).contact(&ben).unwrap();
    assert_eq!(contact.relationship, Relationship::GroupPeer);
    // The group still works.
    world.node(1).send_text(&group, "still here").unwrap();
    world.run();
    assert_eq!(world.texts(2, &group).last().unwrap(), "still here");
}

#[test]
fn a_stranger_cannot_put_you_into_a_group() {
    let mut world = World::new(&["Ana", "Stranger"]);
    let invite = world.node(0).my_invite().unwrap();
    world.node(0).reset_invites().unwrap();
    world.node(1).add_contact(&invite, false).unwrap();
    let ana = world.id(0);
    world.node(1).create_group("Spam", &[ana]).unwrap();
    world.connect(0, 1);
    assert!(world.node(0).groups().unwrap().is_empty());
}

#[test]
fn a_message_that_is_faster_than_the_member_list_is_not_lost() {
    let mut world = World::new(&["Ana", "Ben", "Cem"]);
    world.pair(0, 1);
    world.pair(0, 2);
    world.pair(1, 2);
    let members = [world.id(1), world.id(2)];
    let group = world.node(0).create_group("Trip", &members).unwrap().id;
    // Ben learns about the group. Cem does not, but gets Ben's message.
    world.meet(0, 1);
    world.node(1).send_text(&group, "first!").unwrap();
    let packet = {
        let text = Body::Text {
            group: Some(from_hex(&group).unwrap()),
            text: "fast".into(),
        };
        world.forge(1, 2, text)
    };
    world.inject(2, &packet);
    assert!(world.node(2).groups().unwrap().is_empty());
    world.meet(0, 2);
    assert_eq!(world.texts(2, &group), ["fast"]);
}

#[test]
fn a_group_has_a_size_limit() {
    let config = Config {
        max_group_members: 2,
        ..Config::default()
    };
    let mut world = World::with_config(&["Ana", "Ben", "Cem"], config);
    world.pair(0, 1);
    world.pair(0, 2);
    let members = [world.id(1), world.id(2)];
    assert!(world.node(0).create_group("Big", &members).is_err());
    assert!(world.node(0).groups().unwrap().is_empty());
    assert!(world.node(0).create_group("", &members[..1]).is_err());
    assert!(world.node(0).create_group("Small", &members[..1]).is_ok());
}
