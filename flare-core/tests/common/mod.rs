//! Simulated phones. Everything is real except the radio and the clock.
#![allow(dead_code)] // Every test file uses a different part.

use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::Arc;

use flare_core::config::Config;
use flare_core::crypto::seal::{seal, SealTo};
use flare_core::crypto::store::Sessions;
use flare_core::mesh::chunk::Incoming;
use flare_core::mesh::link::LinkKind;
use flare_core::node::{Event, Node};
use flare_core::protocol::content::{encode, Body, Content, MessageId, SessionMessage};
use flare_core::storage::database::{Message, Status};
use flare_core::storage::Database;
use flare_core::transport::compression::compress_payload;
use libsignal_protocol::IdentityKeyPair;

pub const MINUTE: u64 = 60 * 1000;
pub const HOUR: u64 = 60 * MINUTE;
pub const DAY: u64 = 24 * HOUR;
/// 1 January 2027. The simulation does not depend on the real date.
const START: u64 = 1_798_761_600_000;
/// Usable bytes per Bluetooth write between two modern phones.
pub const MTU: usize = 509;

pub struct Phone {
    pub node: Node,
    pub path: String,
    pub key: [u8; 32],
    config: Config,
    /// How wrong the clock of this phone is, in milliseconds.
    clock_error: Arc<AtomicI64>,
}

type Change = Box<dyn FnMut(&mut Vec<u8>) -> bool>;

pub struct World {
    pub phones: Vec<Phone>,
    links: Vec<(usize, usize)>,
    clock: Arc<AtomicU64>,
    folder: tempfile::TempDir,
    pub mtu: usize,
    /// Every piece that was sent, with its sender: what somebody with a radio
    /// receiver sees.
    pub air: Vec<(usize, Vec<u8>)>,
    /// Changes a piece on its way. Returns false to lose it.
    pub interfere: Option<Change>,
}

const FRAME_PACKET: u8 = 4;
const FIRST_PIECE: u8 = 0x80;
const MAX_FRAME: usize = 1 << 20;

/// One link piece that holds a whole packet.
pub fn as_piece(packet: &[u8]) -> Vec<u8> {
    let mut piece = vec![FIRST_PIECE];
    piece.extend_from_slice(&(packet.len() as u32 + 1).to_be_bytes());
    piece.push(FRAME_PACKET);
    piece.extend_from_slice(packet);
    piece
}

pub fn link(to: usize) -> String {
    format!("phone-{to}")
}

impl World {
    pub fn new(names: &[&str]) -> World {
        Self::with_config(names, Config::default())
    }

    pub fn with_config(names: &[&str], config: Config) -> World {
        let mut world = World {
            phones: vec![],
            links: vec![],
            clock: Arc::new(AtomicU64::new(START)),
            folder: tempfile::tempdir().unwrap(),
            mtu: MTU,
            air: vec![],
            interfere: None,
        };
        for name in names {
            world.add_phone(name, config.clone());
        }
        world
    }

    pub fn add_phone(&mut self, name: &str, config: Config) -> usize {
        let index = self.phones.len();
        let path = self.folder.path().join(format!("{index}.db"));
        let path = path.to_str().unwrap().to_string();
        let key = [index as u8 + 1; 32];
        let clock_error = Arc::new(AtomicI64::new(0));
        let clock = self.clock(&clock_error);
        let mut node = Node::open(&path, &key, config.clone(), clock).unwrap();
        node.set_name(name).unwrap();
        self.phones.push(Phone {
            node,
            path,
            key,
            config,
            clock_error,
        });
        index
    }

    fn clock(&self, error: &Arc<AtomicI64>) -> Arc<dyn Fn() -> u64 + Send + Sync> {
        let clock = Arc::clone(&self.clock);
        let error = Arc::clone(error);
        Arc::new(move || {
            let now = clock.load(Ordering::SeqCst);
            now.saturating_add_signed(error.load(Ordering::SeqCst))
        })
    }

    pub fn set_clock_wrong(&mut self, phone: usize, ms: i64) {
        self.phones[phone].clock_error.store(ms, Ordering::SeqCst);
    }

    /// Lets time pass. The phones do nothing.
    pub fn pass(&mut self, ms: u64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
    }

    pub fn now(&self) -> u64 {
        self.clock.load(Ordering::SeqCst)
    }

    /// Lets time pass and runs the regular work of every phone.
    pub fn wait(&mut self, ms: u64) {
        self.clock.fetch_add(ms, Ordering::SeqCst);
        for phone in &mut self.phones {
            phone.node.tick().unwrap();
        }
        self.run();
    }

    /// The packets that `phone` gives to a new neighbour.
    pub fn packets_of(&mut self, phone: usize) -> Vec<Vec<u8>> {
        let spy = self.add_phone("Spy", Config::default());
        self.air.clear();
        self.meet(phone, spy);
        let mut reader = Incoming::default();
        let sent = self.air.iter().filter(|(from, _)| *from == phone);
        sent.filter_map(|(_, piece)| reader.add(piece, MAX_FRAME))
            .filter(|frame| frame[0] == FRAME_PACKET)
            .map(|frame| frame[1..].to_vec())
            .collect()
    }

    /// Gives a packet to a phone, as any neighbour can.
    pub fn inject(&mut self, phone: usize, packet: &[u8]) {
        let node = self.node(phone);
        node.link_connected("attacker", LinkKind::Wifi);
        node.receive("attacker", &as_piece(packet)).unwrap();
        node.link_disconnected("attacker");
    }

    /// A packet with any content from `from` to `to`. It uses the real keys of
    /// `from`, like a contact with a changed app.
    pub fn forge(&mut self, from: usize, to: usize, body: Body) -> Vec<u8> {
        let id = rand::random();
        let plain = self.content(from, to, id, body);
        self.forge_raw(from, to, id, &compress_payload(&plain))
    }

    /// The bytes of a message before it is encrypted.
    pub fn content(&mut self, from: usize, to: usize, id: MessageId, body: Body) -> Vec<u8> {
        let to_id = self.id(to);
        let phone = &self.phones[from];
        let db = Database::open(&phone.path, &phone.key).unwrap();
        let contact = db.contact(&to_id).unwrap().unwrap();
        encode(&Content {
            id,
            sent_at_ms: self.now(),
            seal_key: contact.inbound_key,
            body,
        })
        .unwrap()
    }

    /// Like `forge`, but with any bytes in place of the content.
    pub fn forge_raw(&mut self, from: usize, to: usize, id: MessageId, plain: &[u8]) -> Vec<u8> {
        let to_id = self.id(to);
        let from_id = self.id(from);
        let phone = &self.phones[from];
        let db = Database::open(&phone.path, &phone.key).unwrap();
        let me = db.setting("identity").unwrap().unwrap();
        let me = IdentityKeyPair::try_from(me.as_slice()).unwrap();
        let contact = db.contact(&to_id).unwrap().unwrap();
        let sessions = Sessions {
            db: &db,
            me: &me,
            my_id: &from_id,
            registration_id: 1,
        };
        let (ciphertext, starts_session) = sessions.encrypt(&to_id, plain, self.now()).unwrap();
        let message = SessionMessage {
            id,
            starts_session,
            ciphertext,
        };
        let key = contact.outbound_key.unwrap();
        let expires = self.now() / 1000 + 3600;
        seal(SealTo::Pair(&key), &encode(&message).unwrap(), expires).unwrap()
    }

    /// Closes the app and opens it again.
    pub fn restart(&mut self, index: usize) {
        self.disconnect_all(index);
        let clock = self.clock(&Arc::clone(&self.phones[index].clock_error));
        let phone = &mut self.phones[index];
        phone.node = Node::open(&phone.path, &phone.key, phone.config.clone(), clock).unwrap();
    }

    pub fn connect(&mut self, a: usize, b: usize) {
        assert!(self.phones[a]
            .node
            .link_connected(&link(b), LinkKind::Bluetooth));
        assert!(self.phones[b]
            .node
            .link_connected(&link(a), LinkKind::Bluetooth));
        self.links.push((a, b));
        self.run();
    }

    pub fn disconnect(&mut self, a: usize, b: usize) {
        self.links.retain(|pair| *pair != (a, b) && *pair != (b, a));
        self.phones[a].node.link_disconnected(&link(b));
        self.phones[b].node.link_disconnected(&link(a));
    }

    fn disconnect_all(&mut self, index: usize) {
        for (a, b) in self.links.clone() {
            if a == index || b == index {
                self.disconnect(a, b);
            }
        }
    }

    /// Two phones are close to each other for a moment.
    pub fn meet(&mut self, a: usize, b: usize) {
        self.connect(a, b);
        self.disconnect(a, b);
    }

    /// Moves data until no phone has anything to send.
    pub fn run(&mut self) {
        loop {
            let mut moved = false;
            for (a, b) in self.links.clone() {
                moved |= self.carry(a, b);
                moved |= self.carry(b, a);
            }
            if !moved {
                return;
            }
        }
    }

    /// Opens a link without moving data. False if one of the phones is full.
    pub fn try_link(&mut self, a: usize, b: usize) -> bool {
        if !self.node(a).link_connected(&link(b), LinkKind::Bluetooth) {
            return false;
        }
        if !self.node(b).link_connected(&link(a), LinkKind::Bluetooth) {
            self.node(a).link_disconnected(&link(b));
            return false;
        }
        self.links.push((a, b));
        true
    }

    pub fn open_links(&self) -> &[(usize, usize)] {
        &self.links
    }

    /// Moves at most `pieces` in each direction over one link, like a radio
    /// that has only a short time.
    pub fn run_link(&mut self, a: usize, b: usize, pieces: usize, mtu: usize) {
        for _ in 0..pieces {
            let there = self.carry_with(a, b, mtu);
            let back = self.carry_with(b, a, mtu);
            if !there && !back {
                break;
            }
        }
        self.air.clear();
    }

    fn carry(&mut self, from: usize, to: usize) -> bool {
        self.carry_with(from, to, self.mtu)
    }

    fn carry_with(&mut self, from: usize, to: usize, mtu: usize) -> bool {
        let piece = self.phones[from].node.next_piece(&link(to), mtu);
        let Some(mut piece) = piece.unwrap() else {
            return false;
        };
        assert!(piece.len() <= mtu);
        let arrives = match &mut self.interfere {
            Some(change) => change(&mut piece),
            None => true,
        };
        self.air.push((from, piece.clone()));
        if arrives {
            self.phones[to].node.receive(&link(from), &piece).unwrap();
        }
        true
    }

    pub fn node(&mut self, index: usize) -> &mut Node {
        &mut self.phones[index].node
    }

    pub fn id(&self, index: usize) -> String {
        self.phones[index].node.my_id().to_string()
    }

    /// `scanner` scans the QR code of `shower`, and they are close to each other.
    pub fn pair(&mut self, scanner: usize, shower: usize) {
        let invite = self.node(shower).my_invite().unwrap();
        self.node(scanner).add_contact(&invite, true).unwrap();
        self.meet(scanner, shower);
        for (me, other) in [(scanner, shower), (shower, scanner)] {
            let id = self.id(other);
            assert!(self.node(me).contact(&id).unwrap().has_session);
        }
        self.clear_events();
    }

    pub fn send(&mut self, from: usize, to: usize, text: &str) -> String {
        let id = self.id(to);
        self.node(from).send_text(&id, text).unwrap().id
    }

    pub fn status(&self, phone: usize, message: &str) -> Status {
        let message = self.phones[phone].node.message(message).unwrap();
        message.status.unwrap()
    }

    /// All texts in a conversation, oldest first.
    pub fn texts(&self, phone: usize, conversation: &str) -> Vec<String> {
        texts(self.phones[phone].node.messages(conversation).unwrap())
    }

    /// Texts that `phone` has in its direct chat with `other`.
    pub fn chat(&self, phone: usize, other: usize) -> Vec<String> {
        self.texts(phone, &self.id(other))
    }

    pub fn events(&mut self, phone: usize) -> Vec<Event> {
        self.node(phone).take_events()
    }

    pub fn clear_events(&mut self) {
        for phone in &mut self.phones {
            phone.node.take_events();
        }
    }
}

pub fn texts(messages: Vec<Message>) -> Vec<String> {
    messages
        .into_iter()
        .map(|m| String::from_utf8(m.body).unwrap())
        .collect()
}

pub fn contains(data: &[u8], part: &[u8]) -> bool {
    data.windows(part.len()).any(|window| window == part)
}
