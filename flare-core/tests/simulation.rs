//! Crowds of simulated phones. People walk, links break in the middle, pieces
//! get lost, phones restart, clocks are wrong, and some people attack.
//!
//! The short versions run with every test. The long ones take minutes:
//!
//!   cargo test --release --test simulation -- --include-ignored --nocapture

mod common;

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use common::*;
use flare_core::node::Event;
use flare_core::protocol::content::MediaKind;
use flare_core::storage::database::Status;
use rand::rngs::StdRng;
use rand::{Rng, RngCore, SeedableRng};

const STEP: u64 = 10 * 1000;
const STEPS_PER_MINUTE: u64 = MINUTE / STEP;
/// Metres in one step: a slow walk.
const WALK: f64 = 10.0;
/// Pieces in one step. 100 pieces of 509 bytes in 10 seconds are 5 KB per
/// second, which is slow for Bluetooth.
const PIECES: usize = 100;
/// Android phones allow about 7 links at the same time.
const LINKS_PER_PHONE: usize = 6;
/// Pieces of an Android phone and of an iPhone.
const MTUS: [usize; 2] = [509, 182];

#[derive(Clone)]
struct Crowd {
    seed: u64,
    people: usize,
    /// Side of the square, in metres.
    side: f64,
    /// Radio range, in metres.
    range: f64,
    hours: u64,
    /// Hours at the end without new messages.
    quiet_hours: u64,
    friends_each: usize,
    groups: usize,
    messages: usize,
    /// Phones that send as much rubbish as they can.
    flooders: usize,
}

#[derive(Debug)]
struct Outcome {
    expected: usize,
    arrived: usize,
    /// Minutes until each message arrived, sorted.
    minutes: Vec<u64>,
    restarts: usize,
    broken_links: usize,
    largest_memory: u64,
}

impl Outcome {
    fn at(&self, percent: usize) -> u64 {
        let last = self.minutes.len().saturating_sub(1);
        self.minutes.get(last * percent / 100).copied().unwrap_or(0)
    }

    fn print(&self, name: &str, started: Instant) {
        println!(
            "{name}: {} of {} arrived; half after {} min, 95 % after {} min, last after {} min; \
             {} restarts, {} broken links, at most {} KB carried; {} s",
            self.arrived,
            self.expected,
            self.at(50),
            self.at(95),
            self.at(100),
            self.restarts,
            self.broken_links,
            self.largest_memory / 1024,
            started.elapsed().as_secs(),
        );
    }
}

struct Walker {
    at: (f64, f64),
    goal: (f64, f64),
}

impl Walker {
    fn step(&mut self, side: f64, rng: &mut StdRng) {
        let (dx, dy) = (self.goal.0 - self.at.0, self.goal.1 - self.at.1);
        let far = dx.hypot(dy);
        if far > WALK {
            self.at.0 += dx / far * WALK;
            self.at.1 += dy / far * WALK;
        } else if rng.random_bool(0.02) {
            // Most people stay for a while, then go somewhere else.
            self.goal = (rng.random_range(0.0..side), rng.random_range(0.0..side));
        }
    }
}

/// One message that must arrive at one person.
struct Expected {
    from: usize,
    id: String,
    to: usize,
    /// Conversation on the phone of the receiver.
    chat: String,
    sent_at: u64,
}

fn simulate(crowd: &Crowd) -> Outcome {
    let mut rng = StdRng::seed_from_u64(crowd.seed);
    let total = crowd.people + crowd.flooders;
    let names: Vec<String> = (0..total).map(|i| format!("P{i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut world = World::new(&names);
    for phone in 0..total {
        let wrong = rng.random_range(-10 * MINUTE as i64..10 * MINUTE as i64);
        world.set_clock_wrong(phone, wrong);
    }

    // Friends scanned each other's code before.
    let mut friends = HashSet::new();
    for a in 0..crowd.people {
        for _ in 0..crowd.friends_each {
            let b = rng.random_range(0..crowd.people);
            if a != b && !friends.contains(&(a, b)) {
                world.pair(a, b);
                friends.insert((a, b));
                friends.insert((b, a));
            }
        }
    }
    let mut friends: Vec<(usize, usize)> = friends.into_iter().collect();
    friends.sort_unstable();

    // The founder of a group invites friends.
    let mut groups = vec![];
    for g in 0..crowd.groups {
        let founder = rng.random_range(0..crowd.people);
        let of_founder = friends.iter().filter(|(a, _)| *a == founder);
        let members: Vec<usize> = of_founder.map(|(_, b)| *b).collect();
        if members.is_empty() {
            continue;
        }
        let ids: Vec<String> = members.iter().map(|m| world.id(*m)).collect();
        let group = world.node(founder).create_group(&format!("G{g}"), &ids);
        groups.push((group.unwrap().id, founder, members));
    }

    let mut walkers: Vec<Walker> = (0..total)
        .map(|_| {
            let mut place = || {
                (
                    rng.random_range(0.0..crowd.side),
                    rng.random_range(0.0..crowd.side),
                )
            };
            Walker {
                at: place(),
                goal: place(),
            }
        })
        .collect();

    // A lost piece must cost only one packet, and only for a while.
    let mut loss = StdRng::seed_from_u64(crowd.seed + 1);
    world.interfere = Some(Box::new(move |_| !loss.random_bool(0.002)));

    let steps = crowd.hours * HOUR / STEP;
    let talking = (crowd.hours - crowd.quiet_hours) * HOUR / STEP;
    let mut send_at: Vec<u64> = (0..crowd.messages)
        .map(|_| rng.random_range(0..talking))
        .collect();
    send_at.sort_unstable();

    let mut expected: HashMap<(usize, Vec<u8>), Expected> = HashMap::new();
    let mut sent_ids = vec![];
    let mut minutes = vec![];
    let (mut restarts, mut broken_links, mut largest_memory) = (0, 0, 0);
    let mut next = 0;

    for step in 0..steps {
        world.pass(STEP);
        let now = world.now();

        while next < send_at.len() && send_at[next] <= step {
            // Every text is different, so a mix-up cannot stay hidden.
            let mut body = format!("message {next} ").into_bytes();
            let kind = rng.random_range(0..100);
            if kind < 80 || groups.is_empty() {
                let (from, to) = friends[rng.random_range(0..friends.len())];
                let to_id = world.id(to);
                let message = if kind < 5 {
                    body.resize(rng.random_range(20_000..60_000), 7);
                    world.node(from).send_media(&to_id, MediaKind::Voice, &body)
                } else {
                    body.resize(rng.random_range(body.len()..600), b'x');
                    let text = String::from_utf8(body.clone()).unwrap();
                    world.node(from).send_text(&to_id, &text)
                };
                let id = message.unwrap().id;
                sent_ids.push((from, id.clone()));
                let chat = world.id(from);
                expected.insert(
                    (to, body),
                    Expected {
                        from,
                        id,
                        to,
                        chat,
                        sent_at: now,
                    },
                );
            } else {
                let (id, founder, members) = &groups[rng.random_range(0..groups.len())];
                let text = String::from_utf8(body.clone()).unwrap();
                let message = world.node(*founder).send_text(id, &text).unwrap();
                sent_ids.push((*founder, message.id.clone()));
                for to in members {
                    let (to, chat) = (*to, id.clone());
                    expected.insert(
                        (to, body.clone()),
                        Expected {
                            from: *founder,
                            id: message.id.clone(),
                            to,
                            chat,
                            sent_at: now,
                        },
                    );
                }
            }
            next += 1;
        }

        for walker in &mut walkers {
            walker.step(crowd.side, &mut rng);
        }
        let near = |a: usize, b: usize| {
            let (a, b) = (&walkers[a].at, &walkers[b].at);
            (a.0 - b.0).hypot(a.1 - b.1) <= crowd.range
        };

        // Links end when people walk away, and sometimes without a reason.
        for (a, b) in world.open_links().to_vec() {
            if !near(a, b) || rng.random_bool(0.01) {
                world.disconnect(a, b);
                broken_links += 1;
            }
        }
        let mut degree = vec![0; total];
        let mut linked = HashSet::new();
        for (a, b) in world.open_links() {
            degree[*a] += 1;
            degree[*b] += 1;
            linked.insert((*a.min(b), *a.max(b)));
        }
        for a in 0..total {
            for b in a + 1..total {
                let free = degree[a] < LINKS_PER_PHONE && degree[b] < LINKS_PER_PHONE;
                let found = free && near(a, b) && !linked.contains(&(a, b));
                if found && rng.random_bool(0.5) && world.try_link(a, b) {
                    degree[a] += 1;
                    degree[b] += 1;
                }
            }
        }

        for flooder in crowd.people..total {
            flood(&mut world, flooder, &mut rng);
        }
        for (a, b) in world.open_links().to_vec() {
            world.run_link(a, b, PIECES, MTUS[(a + b) % MTUS.len()]);
        }

        if step % STEPS_PER_MINUTE == 0 {
            for phone in 0..total {
                world.node(phone).tick().unwrap();
                let stats = world.node(phone).stats().unwrap();
                largest_memory = largest_memory.max(stats.carried_bytes);
            }
        }
        for phone in 0..crowd.people {
            for event in world.events(phone) {
                let Event::MessageReceived {
                    message_id,
                    conversation_id,
                } = event
                else {
                    continue;
                };
                let body = world.node(phone).message(&message_id).unwrap().body;
                // `remove` also finds a message that arrives a second time.
                let found = expected.remove(&(phone, body));
                let found = found.expect("a message arrived twice or at a wrong person");
                assert_eq!(found.to, phone);
                assert_eq!(found.chat, conversation_id, "wrong conversation");
                minutes.push((now - found.sent_at) / MINUTE);
            }
        }
        // After the events: they are only in memory, and a restart ends them.
        if rng.random_bool(0.02) {
            world.restart(rng.random_range(0..crowd.people));
            restarts += 1;
        }
    }

    for lost in expected.values() {
        println!(
            "seed {}: phone {} did not get {} bytes from phone {}, sent {} min before the end, {:?}",
            crowd.seed,
            lost.to,
            world.node(lost.from).message(&lost.id).unwrap().body.len(),
            lost.from,
            (world.now() - lost.sent_at) / MINUTE,
            world.status(lost.from, &lost.id),
        );
    }
    let stored: usize = (0..crowd.people)
        .flat_map(|phone| {
            let chats = world.node(phone).conversations().unwrap();
            chats.into_iter().map(move |chat| (phone, chat.id))
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|(phone, chat)| {
            let messages = world.node(phone).messages(&chat).unwrap();
            messages.iter().filter(|m| m.status.is_none()).count()
        })
        .sum();
    assert_eq!(stored, minutes.len(), "stored messages");
    if expected.is_empty() {
        for (from, id) in &sent_ids {
            let status = world.status(*from, id);
            assert!(
                status != Status::Failed,
                "an arrived message is marked as failed"
            );
        }
    }
    minutes.sort_unstable();
    Outcome {
        expected: minutes.len() + expected.len(),
        arrived: minutes.len(),
        minutes,
        restarts,
        broken_links,
        largest_memory,
    }
}

/// Gives the neighbours of `flooder` packets that look real, as many as fit.
fn flood(world: &mut World, flooder: usize, rng: &mut StdRng) {
    let expires = (world.now() / 1000).div_ceil(3600) + 20;
    let links = world.open_links().to_vec();
    for (a, b) in links {
        let victim = match (a == flooder, b == flooder) {
            (true, false) => b,
            (false, true) => a,
            _ => continue,
        };
        for _ in 0..30 {
            let mut packet = vec![0u8; 1024];
            rng.fill_bytes(&mut packet);
            packet[0] = 2;
            packet[1..5].copy_from_slice(&(expires as u32).to_be_bytes());
            let name = link(flooder);
            world
                .node(victim)
                .receive(&name, &as_piece(&packet))
                .unwrap();
        }
    }
}

fn park(seed: u64) -> Crowd {
    Crowd {
        seed,
        people: 24,
        side: 150.0,
        range: 25.0,
        hours: 6,
        quiet_hours: 2,
        friends_each: 2,
        groups: 2,
        messages: 60,
        flooders: 0,
    }
}

/// Runs one crowd. Every message must arrive, exactly once.
fn all_arrive(name: &str, crowd: &Crowd) {
    let started = Instant::now();
    let outcome = simulate(crowd);
    outcome.print(name, started);
    assert_eq!(outcome.arrived, outcome.expected, "{name}");
}

#[test]
fn everything_arrives_once_in_a_crowd_that_walks() {
    all_arrive("park, 24 people", &park(1));
}

/// Two camps that never hear each other, and one person who walks between them.
#[test]
fn one_walker_connects_two_camps() {
    let names: Vec<String> = (0..9).map(|i| format!("P{i}")).collect();
    let mut world = World::new(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let (camps, walker) = ([[0, 1, 2, 3], [4, 5, 6, 7]], 8);
    // Each person in the north has one friend in the south.
    let friends = || std::iter::zip(camps[0], camps[1]);
    for (north, south) in friends() {
        world.pair(north, south);
    }
    for camp in camps {
        world.connect(camp[0], camp[1]);
        world.connect(camp[1], camp[2]);
        world.connect(camp[2], camp[3]);
    }
    for (north, south) in friends() {
        world.send(north, south, &format!("to the south {south}"));
        world.send(south, north, &format!("to the north {north}"));
    }
    // There and back: each camp gets the messages, then the receipts.
    for camp in [0, 1, 0, 1] {
        world.meet(walker, camps[camp][0]);
        world.wait(HOUR);
    }
    for (north, south) in friends() {
        // Both wrote in the same moment, so each order is right.
        let mut chat = world.chat(south, north);
        chat.sort();
        assert_eq!(
            chat,
            [
                format!("to the north {north}"),
                format!("to the south {south}")
            ]
        );
        for (phone, other) in [(north, south), (south, north)] {
            let id = world.id(other);
            let messages = world.node(phone).messages(&id).unwrap();
            let mine = messages.iter().find(|m| m.status.is_some()).unwrap();
            assert_eq!(mine.status, Some(Status::Delivered));
        }
    }
}

#[test]
#[ignore = "takes minutes"]
fn long_twenty_different_parks() {
    let mut lost = 0;
    for seed in 100..120 {
        let started = Instant::now();
        let outcome = simulate(&park(seed));
        outcome.print(&format!("park {seed}"), started);
        lost += outcome.expected - outcome.arrived;
    }
    assert_eq!(lost, 0);
}

#[test]
#[ignore = "takes minutes"]
fn long_festival_with_150_people() {
    let crowd = Crowd {
        people: 150,
        side: 250.0,
        hours: 10,
        quiet_hours: 3,
        groups: 10,
        messages: 600,
        ..park(2)
    };
    all_arrive("festival, 150 people", &crowd);
}

/// So few people that messages often wait for hours.
#[test]
#[ignore = "takes minutes"]
fn long_thin_town_for_three_days() {
    let crowd = Crowd {
        people: 30,
        side: 700.0,
        hours: 72,
        quiet_hours: 48,
        groups: 3,
        messages: 200,
        ..park(3)
    };
    all_arrive("thin town, 30 people, 3 days", &crowd);
}

/// Rubbish packets look like real ones, so attackers can slow the mesh down.
/// They must not be able to stop it. The senders try again for 7 days.
#[test]
#[ignore = "takes ten minutes"]
fn long_attackers_flood_the_park() {
    let started = Instant::now();
    let outcome = simulate(&Crowd {
        flooders: 4,
        ..park(4)
    });
    outcome.print("park with 4 attackers", started);
    assert!(outcome.arrived * 4 >= outcome.expected * 3);
}
