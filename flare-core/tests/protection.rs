//! Attacks that must fail.

mod common;

use common::*;
use flare_core::config::Config;
use flare_core::crypto::identity::{device_id, from_hex, generate, safety_number};
use flare_core::crypto::seal::{open, packet_id, seal, Opened, SealTo, PACKET_SIZES};
use flare_core::mesh::link::LinkKind;
use flare_core::node::Event;
use flare_core::protocol::content::{encode, Body, Broadcast, Hello, OneTimeKeys, Public};
use flare_core::protocol::invite::Invite;
use flare_core::storage::database::{Relationship, Status};

#[test]
fn carriers_see_no_names_no_ids_and_no_text() {
    let mut world = World::new(&["Ana-Maria", "Benjamin"]);
    let invite = world.node(1).my_invite().unwrap();
    world.node(0).add_contact(&invite, false).unwrap();
    world.send(0, 1, "the secret meeting point");
    world.connect(0, 1);
    world.send(1, 0, "the secret answer");
    world.run();
    let air: Vec<u8> = world
        .air
        .iter()
        .flat_map(|(_, piece)| piece.clone())
        .collect();
    let keys: Vec<Vec<u8>> = [0, 1]
        .map(|i| {
            let other = world.id(1 - i);
            world.node(i).contact(&other).unwrap().identity_key
        })
        .into();
    for secret in [
        b"secret".as_slice(),
        b"Ana-Maria",
        b"Benjamin",
        world.id(0).as_bytes(),
        world.id(1).as_bytes(),
        &keys[0][1..],
        &keys[1][1..],
    ] {
        assert!(!contains(&air, secret));
    }
}

#[test]
fn all_packets_have_one_of_four_sizes() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    let mut sizes = vec![];
    for text in ["a", "yes", &"long ".repeat(40)] {
        world.send(0, 1, text);
        for packet in world.packets_of(0) {
            assert!(PACKET_SIZES.contains(&packet.len()));
            sizes.push(packet.len());
        }
    }
    assert!(!sizes.is_empty());
}

#[test]
fn a_packet_opens_only_with_the_right_key() {
    let (ana, ben) = (generate(), generate());
    let (key, other) = ([7u8; 32], [8u8; 32]);
    let expires = 1_800_000_000;

    let pair = seal(SealTo::Pair(&key), b"hi", expires).unwrap();
    let opened = open(&pair, &[other, key], ana.private_key());
    assert_eq!(opened, Some(Opened::Pair(1, b"hi".to_vec())));
    assert_eq!(open(&pair, &[other], ana.private_key()), None);

    let hello = seal(SealTo::Hello(ana.identity_key()), b"hi", expires).unwrap();
    assert_eq!(
        open(&hello, &[key], ana.private_key()),
        Some(Opened::Hello(b"hi".to_vec()))
    );
    assert_eq!(open(&hello, &[key], ben.private_key()), None);

    // Every single changed byte is noticed, the expiry time included.
    for position in (0..pair.len()).step_by(7).chain(0..53) {
        let mut changed = pair.clone();
        changed[position] ^= 1;
        assert_eq!(open(&changed, &[key], ana.private_key()), None);
    }
    assert!(seal(SealTo::Public, &vec![0; 65_536], expires).is_err());
}

#[test]
fn the_same_text_gives_a_different_packet_every_time() {
    let key = [7u8; 32];
    let a = seal(SealTo::Pair(&key), b"hi", 1_800_000_000).unwrap();
    let b = seal(SealTo::Pair(&key), b"hi", 1_800_000_000).unwrap();
    assert_ne!(packet_id(&a), packet_id(&b));
    let same = a[5..].iter().zip(&b[5..]).filter(|(x, y)| x == y).count();
    // Random bytes agree in 1 of 256 places. 1019 bytes: about 4.
    assert!(same < 30, "{same} equal bytes");
}

#[test]
fn an_invite_cannot_carry_a_false_id_or_a_bad_key() {
    let mut world = World::new(&["Ana", "Ben"]);
    let good = world.node(1).my_invite().unwrap();
    let ben = world.id(1);
    let invite = Invite::from_link(&good).unwrap();
    assert_eq!(device_id(&invite.key().unwrap()), ben);
    assert!(!good.contains(&ben), "the ID is computed, never sent");
    assert!(good.len() < 200, "{} characters", good.len());

    let key = good.split("k=").nth(1).unwrap().split('&').next().unwrap();
    for bad in [
        String::new(),
        "flare://add?".into(),
        "https://example.com".into(),
        good.replace("v=2", "v=1"),
        good.replace(key, "AAAA"),
        good.replace(key, &"A".repeat(44)),
        format!("{good}&k={key}"),
        format!("{good}{}", "x".repeat(2000)),
        good.replace("n=Ben", "n=%ZZ"),
        good.replace("n=Ben", "n=%FF"),
    ] {
        assert!(world.node(0).add_contact(&bad, false).is_err(), "{bad}");
    }
    let own = world.node(0).my_invite().unwrap();
    assert!(world.node(0).add_contact(&own, false).is_err());
    assert!(world.node(0).contacts().unwrap().is_empty());
}

#[test]
fn names_from_other_people_cannot_trick_the_screen() {
    let mut world = World::new(&["Ana", "x"]);
    world
        .node(1)
        .set_name("  Be\u{202E}n\n\u{200B}\u{0007}  ")
        .unwrap();
    let invite = world.node(1).my_invite().unwrap();
    let contact = world.node(0).add_contact(&invite, false).unwrap();
    assert_eq!(contact.name(), "Ben");
    world.node(1).set_name(&"é".repeat(500)).unwrap();
    assert_eq!(world.node(1).name().unwrap().chars().count(), 64);
}

#[test]
fn a_stranger_becomes_a_request_and_cannot_write() {
    let mut world = World::new(&["Ana", "Stranger"]);
    // The stranger knows Ana's key, but her invite is not valid any more.
    let invite = world.node(0).my_invite().unwrap();
    world.node(0).reset_invites().unwrap();
    world.node(1).add_contact(&invite, false).unwrap();
    let message = world.send(1, 0, "buy this");
    world.connect(0, 1);

    let stranger = world.id(1);
    assert_eq!(
        world.events(0),
        [Event::ContactRequest {
            contact_id: stranger.clone()
        }]
    );
    assert!(world.node(0).contacts().unwrap().is_empty());
    assert_eq!(world.node(0).contact_requests().unwrap().len(), 1);
    assert!(world.chat(0, 1).is_empty());
    assert!(world.node(0).send_text(&stranger, "who?").is_err());
    // The stranger learns nothing: the message only counts as sent, or waits.
    assert_eq!(world.status(1, &message), Status::Waiting);

    world.node(0).accept_request(&stranger).unwrap();
    world.run();
    assert_eq!(world.chat(0, 1), ["buy this"]);
    assert_eq!(world.status(1, &message), Status::Delivered);
}

#[test]
fn a_declined_request_leaves_nothing_behind() {
    let mut world = World::new(&["Ana", "Stranger"]);
    let invite = world.node(0).my_invite().unwrap();
    world.node(0).reset_invites().unwrap();
    world.node(1).add_contact(&invite, false).unwrap();
    world.meet(0, 1);
    let stranger = world.id(1);
    world.node(0).decline_request(&stranger).unwrap();
    assert!(world.node(0).contact(&stranger).is_err());
}

#[test]
fn many_requests_cannot_fill_the_phone() {
    let config = Config {
        max_contact_requests: 3,
        ..Config::default()
    };
    let mut world = World::with_config(&["Ana"], config);
    let invite = world.node(0).my_invite().unwrap();
    world.node(0).reset_invites().unwrap();
    for i in 0..6 {
        let stranger = world.add_phone(&format!("Stranger {i}"), Config::default());
        world.node(stranger).add_contact(&invite, false).unwrap();
        world.wait(1000);
        world.meet(0, stranger);
    }
    let names: Vec<String> = world
        .node(0)
        .contact_requests()
        .unwrap()
        .iter()
        .map(|c| c.name().to_string())
        .collect();
    assert_eq!(names, ["Stranger 3", "Stranger 4", "Stranger 5"]);
}

#[test]
fn an_old_invite_stops_working() {
    let mut world = World::new(&["Ana", "Ben"]);
    let invite = world.node(0).my_invite().unwrap();
    for _ in 0..8 {
        world.wait(DAY);
    }
    world.node(1).add_contact(&invite, false).unwrap();
    world.connect(0, 1);
    assert!(world.node(0).contacts().unwrap().is_empty());
    assert_eq!(world.node(0).contact_requests().unwrap().len(), 1);
}

fn hello_from(
    sender: &libsignal_protocol::IdentityKeyPair,
    token: Option<[u8; 16]>,
    now: u64,
) -> Hello {
    let keys = OneTimeKeys::generate(sender).unwrap();
    Hello {
        identity_key: sender.identity_key().serialize().to_vec(),
        name: "Mallory".into(),
        registration_id: 1,
        pre_key_id: 1,
        signed_pre_key: keys.signed.public_key.serialize().to_vec(),
        signed_pre_key_signature: keys.signed_signature,
        kyber_pre_key: keys.kyber.public_key.serialize().to_vec(),
        kyber_pre_key_signature: keys.kyber_signature,
        seal_key: [9; 32],
        token,
        created_at_ms: now,
    }
}

#[test]
fn a_hello_cannot_be_forged_forwarded_or_used_with_another_key() {
    let mut world = World::new(&["Ana", "Ben"]);
    let (ana, ben) = (world.id(0), world.id(1));
    let invite = Invite::from_link(&world.node(0).my_invite().unwrap()).unwrap();
    let anas_key = invite.key().unwrap();
    let mallory = generate();
    let token = Some(invite.token);
    let now = world.now();
    let expires = now / 1000 + 3600;
    let send = |world: &mut World, bytes: &[u8]| {
        let packet = seal(SealTo::Hello(&anas_key), bytes, expires).unwrap();
        world.inject(0, &packet);
    };

    // Signed for somebody else, then forwarded to Ana.
    let bens_key = generate();
    let hello = hello_from(&mallory, token, now);
    send(
        &mut world,
        &hello.sign(&mallory, bens_key.identity_key()).unwrap(),
    );
    // Ben's key inside, Mallory's signature.
    let mut stolen = hello_from(&mallory, token, now);
    let bens_invite = Invite::from_link(&world.node(1).my_invite().unwrap()).unwrap();
    stolen.identity_key = bens_invite.identity_key;
    send(&mut world, &stolen.sign(&mallory, &anas_key).unwrap());
    // From the past and from the future.
    for time in [now - 30 * DAY, now + 2 * DAY] {
        let hello = hello_from(&mallory, token, time);
        send(&mut world, &hello.sign(&mallory, &anas_key).unwrap());
    }
    // Encryption keys that Mallory did not sign.
    let mut swapped = hello_from(&mallory, token, now);
    swapped.kyber_pre_key = hello_from(&mallory, token, now).kyber_pre_key;
    send(&mut world, &swapped.sign(&mallory, &anas_key).unwrap());
    // Noise.
    send(&mut world, b"noise");

    assert!(world.node(0).contacts().unwrap().is_empty());
    assert!(world.node(0).contact_requests().unwrap().is_empty());
    assert!(world.node(0).contact(&ben).is_err());
    assert!(world.events(0).is_empty());
    assert_eq!(world.node(0).stats().unwrap().refused_packets, 6);

    // The same hello, made correctly, works. So the checks above are real.
    let hello = hello_from(&mallory, token, now);
    send(&mut world, &hello.sign(&mallory, &anas_key).unwrap());
    assert_eq!(world.node(0).contacts().unwrap().len(), 1);
    assert_ne!(ana, ben);
}

#[test]
fn a_recorded_packet_does_nothing_the_second_time() {
    let mut world = World::new(&["Ana", "Ben"]);
    let invite = world.node(1).my_invite().unwrap();
    world.node(0).add_contact(&invite, false).unwrap();
    world.send(0, 1, "pay 100");
    let recorded_hello = world.packets_of(0);
    assert_eq!(recorded_hello.len(), 1);
    world.meet(0, 1);
    world.send(0, 1, "second");
    let recorded = world.packets_of(0);
    world.meet(0, 1);
    assert_eq!(world.chat(1, 0), ["pay 100", "second"]);
    world.clear_events();

    // After a restart the phone has forgotten which packets it has seen.
    world.restart(1);
    for packet in recorded_hello.iter().chain(&recorded) {
        world.inject(1, packet);
    }
    assert_eq!(world.chat(1, 0), ["pay 100", "second"]);
    assert!(world.events(1).is_empty());
    world.send(1, 0, "still works");
    world.meet(0, 1);
    assert!(world.chat(0, 1).contains(&"still works".to_string()));
}

#[test]
fn a_changed_packet_is_dropped() {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    let message = world.send(0, 1, "original");
    // The newest packet comes first.
    let packet = world.packets_of(0).remove(0);
    for position in [0, 1, 4, 5, 40, 60, 500, 1023] {
        let mut changed = packet.clone();
        changed[position] ^= 0x01;
        world.inject(1, &changed);
    }
    assert!(world.chat(1, 0).is_empty());
    assert_ne!(world.status(0, &message), Status::Delivered);
    world.inject(1, &packet);
    assert_eq!(world.chat(1, 0), ["original"]);
}

#[test]
fn a_contact_can_confirm_only_messages_sent_to_them() {
    let mut world = World::new(&["Ana", "Ben", "Mallory"]);
    world.pair(0, 1);
    world.pair(0, 2);
    let to_ben = world.send(0, 1, "for Ben");
    // Mallory's phone confirms Ben's message. The ID comes from Ana's database
    // here; in real life Mallory cannot know it.
    let forged = Body::Receipt {
        read: true,
        ids: vec![from_hex(&to_ben).unwrap()],
    };
    let packet = world.forge(2, 0, forged);
    world.inject(0, &packet);
    assert_eq!(world.node(0).stats().unwrap().refused_packets, 0);
    assert_eq!(world.status(0, &to_ben), Status::Waiting);
    world.meet(0, 1);
    assert_eq!(world.status(0, &to_ben), Status::Delivered);
}

#[test]
fn a_broadcast_cannot_be_forged() {
    let mut world = World::new(&["Ana", "Ben"]);
    let mallory = generate();
    let broadcast = |key: Vec<u8>, text: &str| Broadcast {
        id: [1; 16],
        identity_key: key,
        name: "Ben".into(),
        text: text.into(),
        sent_at_ms: 0,
    };
    let bens_key = Invite::from_link(&world.node(1).my_invite().unwrap())
        .unwrap()
        .identity_key;
    let expires = world.now() / 1000 + 3600;
    let forged = broadcast(bens_key, "go home").sign(&mallory).unwrap();
    let packet = seal(SealTo::Public, &encode(&forged).unwrap(), expires).unwrap();
    world.inject(0, &packet);
    assert!(world.node(0).messages("broadcast").unwrap().is_empty());

    let own = broadcast(mallory.identity_key().serialize().to_vec(), "signed");
    let Public::Broadcast { body, signature } = own.sign(&mallory).unwrap() else {
        panic!("a broadcast is a broadcast");
    };
    assert!(Broadcast::verify(&body, &signature).is_ok());
    let mut changed = body.clone();
    *changed.last_mut().unwrap() ^= 1;
    assert!(Broadcast::verify(&changed, &signature).is_err());
}

#[test]
fn a_flood_from_one_neighbour_does_not_push_out_the_others() {
    let config = Config {
        relay_budget_bytes: 20 * 1024,
        ..Config::default()
    };
    let mut world = World::with_config(&["Carrier", "Ana", "Ben"], config);
    world.pair(1, 2);
    world.send(1, 2, "important");
    world.meet(1, 0);
    let expires = world.now() / 1000 + 3600;
    world.node(0).link_connected("attacker", LinkKind::Wifi);
    for i in 0..100u32 {
        let junk = seal(SealTo::Pair(&[3; 32]), &i.to_be_bytes(), expires).unwrap();
        world.node(0).receive("attacker", &as_piece(&junk)).unwrap();
    }
    let stats = world.node(0).stats().unwrap();
    assert!(stats.carried_bytes <= 20 * 1024);
    world.meet(0, 2);
    assert_eq!(world.chat(2, 1), ["important"]);
}

#[test]
fn a_neighbour_cannot_send_more_than_its_share() {
    let config = Config {
        bluetooth_bytes_per_minute: 10 * 1024,
        ..Config::default()
    };
    let mut world = World::with_config(&["Ana"], config);
    let expires = world.now() / 1000 + 3600;
    world.node(0).link_connected("x", LinkKind::Bluetooth);
    for i in 0..50u32 {
        let junk = seal(SealTo::Pair(&[3; 32]), &i.to_be_bytes(), expires).unwrap();
        world.node(0).receive("x", &as_piece(&junk)).unwrap();
    }
    assert!(world.node(0).stats().unwrap().carried_packets <= 10);
}

#[test]
fn packets_with_an_impossible_lifetime_are_refused() {
    let mut world = World::new(&["Ana"]);
    let now = world.now() / 1000;
    for expires in [now - 7200, now + 60 * 24 * 3600] {
        let packet = seal(SealTo::Pair(&[3; 32]), b"x", expires).unwrap();
        world.inject(0, &packet);
    }
    assert_eq!(world.node(0).stats().unwrap().carried_packets, 0);
}

#[test]
fn random_bytes_on_a_link_never_crash_a_phone() {
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};
    let mut rng = StdRng::seed_from_u64(42);
    let mut world = World::new(&["Ana"]);
    world.node(0).link_connected("x", LinkKind::Wifi);
    for _ in 0..20_000 {
        let mut piece = vec![0u8; rng.random_range(0..600)];
        rng.fill(piece.as_mut_slice());
        if rng.random_bool(0.5) && piece.len() > 6 {
            // A correct header, so that the content is reached too.
            let length = piece.len() as u32 - 5;
            piece[0] = 0x80;
            piece[1..5].copy_from_slice(&length.to_be_bytes());
            piece[5] = rng.random_range(0..6);
        }
        world.node(0).receive("x", &piece).unwrap();
    }
    world.node(0).tick().unwrap();
}

#[test]
fn the_safety_number_changes_with_the_key() {
    let (ana, ben, mallory) = (generate(), generate(), generate());
    let number = safety_number(ana.identity_key(), ben.identity_key()).unwrap();
    assert_eq!(number.len(), 60);
    assert!(number.bytes().all(|b| b.is_ascii_digit()));
    let swapped = safety_number(ana.identity_key(), mallory.identity_key()).unwrap();
    assert_ne!(number, swapped);
}

#[test]
fn group_peers_and_strangers_do_not_become_contacts_alone() {
    let mut world = World::new(&["Ana", "Ben", "Cem"]);
    world.pair(0, 1);
    world.pair(0, 2);
    let members = vec![world.id(1), world.id(2)];
    world.node(0).create_group("Trip", &members).unwrap();
    world.connect(0, 1);
    world.connect(0, 2);
    let cem = world.id(2);
    let seen_by_ben = world.node(1).contact(&cem).unwrap();
    assert_eq!(seen_by_ben.relationship, Relationship::GroupPeer);
    assert_eq!(world.node(1).contacts().unwrap().len(), 1);
}
