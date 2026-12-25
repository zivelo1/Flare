//! Damaged and hostile data at every door. Nothing may stop the app, and
//! everything must still work afterwards.

mod common;

use common::*;
use flare_core::crypto::seal::{seal, SealTo};
use flare_core::mesh::chunk::Outgoing;
use flare_core::mesh::link::LinkKind;
use flare_core::protocol::content::Body;
use flare_core::transport::compression::compress_payload;
use rand::rngs::StdRng;
use rand::{Rng, RngCore, SeedableRng};

const LINK: &str = "attacker";

fn random_bytes(rng: &mut StdRng, most: usize) -> Vec<u8> {
    let mut bytes = vec![0; rng.random_range(0..=most)];
    rng.fill_bytes(&mut bytes);
    bytes
}

/// Changes, cuts, repeats or extends a few places.
fn damage(rng: &mut StdRng, data: &[u8]) -> Vec<u8> {
    let mut data = data.to_vec();
    for _ in 0..rng.random_range(1..4) {
        if data.is_empty() {
            return random_bytes(rng, 8);
        }
        let at = rng.random_range(0..data.len());
        match rng.random_range(0..6) {
            0 => data[at] = rng.random(),
            1 => data[at] ^= 1 << rng.random_range(0..8),
            2 => data.truncate(at),
            // Lengths are often stored as large or small numbers.
            3 => data[at] = [0, 1, 0x7f, 0x80, 0xff][rng.random_range(0..5)],
            4 => data.extend(random_bytes(rng, 20)),
            _ => {
                let part = data[at..].to_vec();
                data.splice(at..at, part);
            }
        }
    }
    data
}

fn give_frame(world: &mut World, phone: usize, frame: Vec<u8>) {
    let mut outgoing = Outgoing::new(frame);
    while !outgoing.is_done() {
        let piece = outgoing.next(MTU);
        world.node(phone).receive(LINK, &piece).unwrap();
    }
}

/// Two friends, and an attacker with an open link to the second one.
fn friends() -> World {
    let mut world = World::new(&["Ana", "Ben"]);
    world.pair(0, 1);
    assert!(world.node(1).link_connected(LINK, LinkKind::Wifi));
    world
}

fn everything_still_works(world: &mut World, shown_before: usize) {
    world.node(1).link_disconnected(LINK);
    world.pass(2 * MINUTE);
    world.restart(1);
    let id = world.send(0, 1, "still here?");
    world.meet(0, 1);
    world.send(1, 0, "yes");
    world.meet(0, 1);
    assert_eq!(world.chat(1, 0).len(), shown_before + 2);
    assert_eq!(world.chat(0, 1).last().unwrap(), "yes");
    assert!(world.status(0, &id) as u8 >= 2);
}

#[test]
fn random_pieces_and_frames() {
    let mut rng = StdRng::seed_from_u64(1);
    let mut world = friends();
    for _ in 0..20_000 {
        let piece = random_bytes(&mut rng, 60);
        world.node(1).receive(LINK, &piece).unwrap();
        let mut frame = random_bytes(&mut rng, 200);
        // Most frames get a kind that exists.
        if let Some(kind) = frame.first_mut().filter(|_| rng.random_bool(0.8)) {
            *kind %= 8;
        }
        if !frame.is_empty() {
            give_frame(&mut world, 1, frame);
        }
    }
    everything_still_works(&mut world, 0);
}

#[test]
fn damaged_copies_of_real_traffic() {
    let mut rng = StdRng::seed_from_u64(2);
    let mut world = friends();
    world.air.clear();
    let group = {
        let ben = world.id(1);
        world.node(0).create_group("Two", &[ben]).unwrap().id
    };
    world.send(0, 1, "one");
    world.node(0).send_text(&group, "two").unwrap();
    world.node(0).send_text("broadcast", "three").unwrap();
    world.node(0).search_phrase("blue horse battery").unwrap();
    world.meet(0, 1);
    let traffic: Vec<Vec<u8>> = world.air.iter().map(|(_, piece)| piece.clone()).collect();
    assert!(traffic.len() > 5);
    for _ in 0..20_000 {
        let real = &traffic[rng.random_range(0..traffic.len())];
        let piece = damage(&mut rng, real);
        world.node(1).receive(LINK, &piece).unwrap();
    }
    everything_still_works(&mut world, 1);
}

/// Everybody can make public packets. Their content is not trusted.
#[test]
fn hostile_public_packets() {
    let mut rng = StdRng::seed_from_u64(3);
    let mut world = friends();
    let expires = world.now() / 1000 + 3600;
    for _ in 0..3_000 {
        let content = random_bytes(&mut rng, 300);
        let packet = seal(SealTo::Public, &content, expires).unwrap();
        world.node(1).receive(LINK, &as_piece(&packet)).unwrap();
    }
    assert!(world.texts(1, "broadcast").is_empty());
    everything_still_works(&mut world, 0);
}

/// A contact with a changed app can encrypt anything.
#[test]
fn hostile_content_from_a_contact() {
    let mut rng = StdRng::seed_from_u64(4);
    let mut world = friends();
    let mut shown = 0;
    for round in 0..600 {
        let id = rand::random();
        let body = match round % 3 {
            0 => Body::Text {
                group: None,
                text: "hello".into(),
            },
            1 => Body::Receipt {
                read: false,
                ids: vec![rand::random(); 3],
            },
            _ => Body::GroupLeave {
                group: rand::random(),
            },
        };
        let content = world.content(0, 1, id, body);
        let content = damage(&mut rng, &content);
        let plain = if rng.random_bool(0.8) {
            compress_payload(&content)
        } else {
            damage(&mut rng, &compress_payload(&content))
        };
        let packet = world.forge_raw(0, 1, id, &plain);
        world.node(1).receive(LINK, &as_piece(&packet)).unwrap();
        // Some changes only touch the text. Then the message is shown.
        shown = world.chat(1, 0).len();
        if round % 100 == 99 {
            world.pass(MINUTE);
        }
    }
    everything_still_works(&mut world, shown);
}

#[test]
fn damaged_invites() {
    let mut rng = StdRng::seed_from_u64(5);
    let mut world = World::new(&["Ana", "Ben"]);
    let invite = world.node(1).my_invite().unwrap();
    for _ in 0..5_000 {
        let bad = damage(&mut rng, invite.as_bytes());
        let bad = String::from_utf8_lossy(&bad).into_owned();
        // An answer or an error, but never a stop.
        let _ = world.node(0).add_contact(&bad, rng.random());
    }
    let id = world.id(1);
    world.node(0).add_contact(&invite, true).unwrap();
    assert_eq!(world.node(0).contact(&id).unwrap().id, id);
    world.meet(0, 1);
    world.send(0, 1, "hello");
    world.meet(0, 1);
    assert_eq!(world.chat(1, 0), ["hello"]);
}
