//! Cutting frames into Bluetooth pieces, and talking to a neighbour.

mod common;

use common::*;
use flare_core::mesh::chunk::{Incoming, Outgoing, MIN_MTU};
use flare_core::mesh::link::LinkKind;

const MAX: usize = 100_000;

fn cut(frame: &[u8], mtu: usize) -> Vec<Vec<u8>> {
    let mut outgoing = Outgoing::new(frame.to_vec());
    let mut pieces = vec![];
    while !outgoing.is_done() {
        pieces.push(outgoing.next(mtu));
    }
    pieces
}

#[test]
fn every_size_survives_cutting_and_joining() {
    for size in [1, 5, 6, 100, 509, 510, 4096, 65_537] {
        for mtu in [1, MIN_MTU, 20, 182, 509] {
            let frame: Vec<u8> = (0..size).map(|i| i as u8).collect();
            let mut incoming = Incoming::default();
            let pieces = cut(&frame, mtu);
            let last = pieces.len() - 1;
            for (i, piece) in pieces.iter().enumerate() {
                assert!(piece.len() <= mtu.max(MIN_MTU));
                let joined = incoming.add(piece, MAX);
                assert_eq!(joined.is_some(), i == last);
                if i == last {
                    assert_eq!(joined.unwrap(), frame);
                }
            }
        }
    }
}

#[test]
fn a_lost_repeated_or_swapped_piece_drops_the_frame_and_the_next_one_works() {
    let frame = vec![7u8; 1000];
    let good = cut(&frame, 100);
    let mut lost = good.clone();
    lost.remove(3);
    let mut repeated = good.clone();
    repeated.insert(3, good[3].clone());
    let mut swapped = good.clone();
    swapped.swap(3, 4);
    for bad in [lost, repeated, swapped] {
        let mut incoming = Incoming::default();
        assert!(bad.iter().all(|piece| incoming.add(piece, MAX).is_none()));
        let joined: Vec<_> = good
            .iter()
            .filter_map(|piece| incoming.add(piece, MAX))
            .collect();
        assert_eq!(joined.len(), 1);
        assert_eq!(joined[0], frame);
    }
}

#[test]
fn impossible_pieces_are_ignored() {
    let mut incoming = Incoming::default();
    let huge = [&[0x80][..], &u32::MAX.to_be_bytes(), b"x"].concat();
    let empty_frame = [&[0x80][..], &0u32.to_be_bytes()].concat();
    let too_much = [&[0x80][..], &1u32.to_be_bytes(), b"xyz"].concat();
    for piece in [
        &[][..],
        &[0x80],
        &[0x80, 0, 0],
        &[1, 2, 3],
        &huge,
        &empty_frame,
        &too_much,
    ] {
        assert!(incoming.add(piece, MAX).is_none());
    }
}

#[test]
fn a_phone_that_is_connected_twice_gets_each_packet_once() {
    let mut world = World::new(&["Ana", "Ben"]);
    // Both phones opened a connection at the same time.
    for name in ["x", "y"] {
        for phone in [0, 1] {
            world.node(phone).link_connected(name, LinkKind::Bluetooth);
        }
    }
    let run = |world: &mut World| {
        let mut packets = 0;
        loop {
            let mut moved = false;
            for name in ["x", "y"] {
                for (from, to) in [(0, 1), (1, 0)] {
                    if let Some(piece) = world.node(from).next_piece(name, 2000).unwrap() {
                        // 0x80, length, then 4: a frame with a packet.
                        packets += usize::from(piece.len() > 1000 && piece[5] == 4);
                        world.node(to).receive(name, &piece).unwrap();
                        moved = true;
                    }
                }
            }
            if !moved {
                return packets;
            }
        }
    };
    run(&mut world);
    assert_eq!(world.node(0).stats().unwrap().neighbours, 1);
    world.node(0).send_text("broadcast", "hello").unwrap();
    assert_eq!(run(&mut world), 1);
    assert_eq!(world.texts(1, "broadcast"), ["hello"]);
}

#[test]
fn the_number_of_links_is_limited() {
    let mut world = World::new(&["Ana"]);
    let opened = (0..100)
        .filter(|i| {
            world
                .node(0)
                .link_connected(&format!("{i}"), LinkKind::Bluetooth)
        })
        .count();
    assert_eq!(opened, 32);
    world.node(0).link_disconnected("5");
    assert!(world.node(0).link_connected("new", LinkKind::Bluetooth));
}

#[test]
fn the_link_token_changes_so_nobody_can_follow_a_phone() {
    let mut world = World::new(&["Ana"]);
    let hello = |world: &mut World| {
        world.node(0).link_connected("x", LinkKind::Bluetooth);
        world.node(0).next_piece("x", MTU).unwrap().unwrap()
    };
    let first = hello(&mut world);
    assert_eq!(hello(&mut world), first);
    world.wait(16 * MINUTE);
    let later = hello(&mut world);
    assert_ne!(later, first);
    let id = world.id(0);
    assert!(!contains(&later, id.as_bytes()));
}

#[test]
fn a_second_link_to_the_same_phone_is_found_also_after_the_token_changed() {
    let mut world = World::new(&["Ana", "Ben", "Cem"]);
    let talk = |world: &mut World, name: &str, a: usize, b: usize| loop {
        let mut moved = false;
        for (from, to) in [(a, b), (b, a)] {
            while let Some(piece) = world.node(from).next_piece(name, MTU).unwrap() {
                world.node(to).receive(name, &piece).unwrap();
                moved = true;
            }
        }
        if !moved {
            break;
        }
    };
    let open = |world: &mut World, name: &str, other: usize| {
        world.node(0).link_connected(name, LinkKind::Bluetooth);
        world.node(other).link_connected(name, LinkKind::Bluetooth);
        talk(world, name, 0, other);
    };
    open(&mut world, "ben-1", 1);
    open(&mut world, "cem", 2);
    // Ben gets a new Bluetooth address and a new token, and Ana connects again.
    world.wait(20 * MINUTE);
    open(&mut world, "ben-2", 1);
    talk(&mut world, "ben-1", 0, 1);
    talk(&mut world, "cem", 0, 2);

    assert_eq!(world.node(0).stats().unwrap().neighbours, 2);
    let names = ["ben-1", "cem", "ben-2", "unknown"].map(String::from);
    assert_eq!(world.node(0).extra_links(&names), ["ben-2"]);
}
