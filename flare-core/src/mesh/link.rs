//! Open connections to neighbour phones, and what is waiting to be sent on each.
//!
//! The apps only move bytes. For every link they ask `next_piece` until it
//! returns nothing, and pass everything they receive to `receive`.

use std::collections::{HashMap, HashSet, VecDeque};

use super::chunk::{Incoming, Outgoing};
use super::relay::Relay;
use crate::config::Config;
use crate::crypto::random;
use crate::crypto::seal::{expiry_secs, packet_id, PacketId, PACKET_SIZES};

const LINK_VERSION: u8 = 2;
const SECONDS_PER_MINUTE: u64 = 60;
const ID: usize = std::mem::size_of::<PacketId>();

const FRAME_HELLO: u8 = 1;
const FRAME_HAVE: u8 = 2;
const FRAME_WANT: u8 = 3;
const FRAME_PACKET: u8 = 4;

type LinkToken = [u8; 8];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkKind {
    Bluetooth,
    Wifi,
}

enum Queued {
    Frame(Vec<u8>),
    Packet(PacketId),
}

/// Counts the bytes of the current minute.
#[derive(Default)]
struct Minute {
    number: u64,
    bytes: usize,
}

impl Minute {
    fn add(&mut self, bytes: usize, now_secs: u64) -> usize {
        let number = now_secs / SECONDS_PER_MINUTE;
        if number != self.number {
            *self = Minute { number, bytes: 0 };
        }
        self.bytes += bytes;
        self.bytes
    }
}

struct Link {
    kind: LinkKind,
    /// The neighbour's random token. Two links with the same token lead to the
    /// same phone.
    token: Option<LinkToken>,
    queue: VecDeque<Queued>,
    queued: HashSet<PacketId>,
    /// Packets to ask this neighbour for, in the order of its list.
    wanted: Vec<PacketId>,
    /// The same as `wanted`, and packets that came with an impossible time.
    /// They are not asked for again on this link.
    asked: HashSet<PacketId>,
    sending: Option<(Outgoing, Option<PacketId>)>,
    /// The radio has the last piece of this packet, but did not say yet that
    /// the piece is out.
    leaving: Option<PacketId>,
    incoming: Incoming,
    received: Minute,
    last_sync_secs: u64,
}

impl Link {
    fn send_frame(&mut self, kind: u8, body: &[u8]) {
        self.queue.push_back(Queued::Frame(frame(kind, body)));
    }

    fn send_hello(&mut self, token: &LinkToken) {
        let mut hello = vec![LINK_VERSION];
        hello.extend_from_slice(token);
        self.send_frame(FRAME_HELLO, &hello);
    }

    /// Offers packets, in as many frames as needed.
    fn offer(&mut self, ids: &[PacketId], config: &Config) {
        for part in ids.chunks(config.sync_max_ids) {
            self.send_frame(FRAME_HAVE, &part.concat());
        }
    }

    /// Remembers what to ask for. `next_piece` asks in one frame, so a neighbour
    /// that offers without an end cannot fill the memory of this phone.
    fn want(&mut self, id: PacketId, config: &Config) {
        if self.wanted.len() < config.relay_max_packets && self.asked.insert(id) {
            self.wanted.push(id);
        }
    }

    fn send_packet(&mut self, id: PacketId) {
        if self.queued.insert(id) {
            self.queue.push_back(Queued::Packet(id));
        }
    }

    fn is_idle(&self) -> bool {
        self.queue.is_empty() && self.wanted.is_empty() && self.sending.is_none()
    }

    fn next_piece(&mut self, mtu: usize, relay: &Relay, config: &Config) -> Option<Vec<u8>> {
        while self.sending.is_none() {
            if !self.wanted.is_empty() {
                let count = self.wanted.len().min(config.sync_max_ids);
                let ids: Vec<PacketId> = self.wanted.drain(..count).collect();
                for id in &ids {
                    self.asked.remove(id);
                }
                self.sending = Some((Outgoing::new(frame(FRAME_WANT, &ids.concat())), None));
                break;
            }
            match self.queue.pop_front()? {
                Queued::Frame(frame) => self.sending = Some((Outgoing::new(frame), None)),
                Queued::Packet(id) => {
                    self.queued.remove(&id);
                    // The packet may have expired while it waited.
                    if let Some(bytes) = relay.get(&id) {
                        self.sending = Some((Outgoing::new(frame(FRAME_PACKET, &bytes)), Some(id)));
                    }
                }
            }
        }
        let (outgoing, id) = self.sending.as_mut()?;
        let data = outgoing.next(mtu);
        if outgoing.is_done() {
            self.leaving = *id;
            self.sending = None;
        }
        Some(data)
    }
}

/// The next step of a link.
pub struct Next {
    /// The packet that is out completely. The radio asks for the next piece
    /// only when it could send the one before.
    pub sent: Option<PacketId>,
    pub piece: Option<Vec<u8>>,
}

pub struct Links {
    links: HashMap<String, Link>,
    token: LinkToken,
    token_since_secs: u64,
    received: HashMap<LinkKind, Minute>,
    /// Packets with an impossible time since the last good one.
    wrong_times: u32,
}

impl Links {
    pub fn new(now_secs: u64) -> Self {
        Links {
            links: HashMap::new(),
            token: random(),
            token_since_secs: now_secs,
            received: HashMap::new(),
            wrong_times: 0,
        }
    }

    pub fn connected(
        &mut self,
        name: &str,
        kind: LinkKind,
        relay: &Relay,
        now_secs: u64,
        config: &Config,
    ) -> bool {
        if self.links.len() >= config.max_links && !self.links.contains_key(name) {
            return false;
        }
        self.renew_token(now_secs, config);
        let mut link = Link {
            kind,
            token: None,
            queue: VecDeque::new(),
            queued: HashSet::new(),
            wanted: Vec::new(),
            asked: HashSet::new(),
            sending: None,
            leaving: None,
            incoming: Incoming::default(),
            received: Minute::default(),
            last_sync_secs: now_secs,
        };
        link.send_hello(&self.token);
        link.offer(&relay.list(), config);
        self.links.insert(name.to_string(), link);
        true
    }

    pub fn disconnected(&mut self, name: &str) {
        self.links.remove(name);
    }

    /// Changes an old token. Open links get the new one, so that a second link
    /// to the same phone is still visible as a second link. This tells a
    /// neighbour nothing new: it was connected the whole time.
    fn renew_token(&mut self, now_secs: u64, config: &Config) {
        if now_secs.abs_diff(self.token_since_secs) < config.link_token_lifetime_secs {
            return;
        }
        self.token = random();
        self.token_since_secs = now_secs;
        for link in self.links.values_mut() {
            link.send_hello(&self.token);
        }
    }

    /// The links in `names` that lead to a phone which an earlier one in
    /// `names` reaches too.
    pub fn extra<'a>(&self, names: &'a [String]) -> Vec<&'a String> {
        let mut reached = HashSet::new();
        let is_extra = |name: &&String| {
            let token = self.links.get(*name).and_then(|link| link.token);
            token.is_some_and(|token| !reached.insert(token))
        };
        names.iter().filter(is_extra).collect()
    }

    /// The radio could not send the last piece. Drop the unfinished frame.
    pub fn send_failed(&mut self, name: &str) {
        if let Some(link) = self.links.get_mut(name) {
            link.sending = None;
            link.leaving = None;
            // Ask for a new exchange soon; it repairs what was lost.
            link.last_sync_secs = 0;
        }
    }

    pub fn next_piece(&mut self, name: &str, mtu: usize, relay: &Relay, config: &Config) -> Next {
        let Some(link) = self.links.get_mut(name) else {
            return Next {
                sent: None,
                piece: None,
            };
        };
        Next {
            sent: link.leaving.take(),
            piece: link.next_piece(mtu, relay, config),
        }
    }

    /// Links that have something to send or to report.
    pub fn waiting(&self) -> Vec<String> {
        self.links
            .iter()
            .filter(|(_, link)| !link.is_idle() || link.leaving.is_some())
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Number of different neighbour phones.
    pub fn neighbours(&self) -> usize {
        let tokens: HashSet<&LinkToken> = self
            .links
            .values()
            .filter_map(|l| l.token.as_ref())
            .collect();
        tokens.len()
    }

    /// Only packets with an impossible time arrive. Then this phone gets nothing
    /// from the others, and they get nothing from it.
    pub fn clock_may_be_wrong(&self, config: &Config) -> bool {
        self.wrong_times >= config.clock_warning_packets
    }

    /// Handles received bytes. Returns a new, well-formed packet if there is one.
    pub fn receive(
        &mut self,
        name: &str,
        piece: &[u8],
        relay: &Relay,
        now_secs: u64,
        config: &Config,
    ) -> Option<(PacketId, Vec<u8>, u64)> {
        const LARGEST_PACKET: usize = PACKET_SIZES[PACKET_SIZES.len() - 1];
        let max_frame = 1 + LARGEST_PACKET.max(config.sync_max_ids * ID);
        let link = self.links.get_mut(name)?;
        let (limit, limit_for_all) = match link.kind {
            LinkKind::Bluetooth => (
                config.bluetooth_bytes_per_minute,
                config.all_bluetooth_bytes_per_minute,
            ),
            LinkKind::Wifi => (
                config.wifi_bytes_per_minute,
                config.all_wifi_bytes_per_minute,
            ),
        };
        let from_link = link.received.add(piece.len(), now_secs);
        let from_all = self.received.entry(link.kind).or_default();
        let is_crowded = from_all.add(piece.len(), now_secs) > limit_for_all;
        if from_link > limit || (is_crowded && from_link > limit_for_all / config.max_links) {
            link.incoming = Incoming::default();
            return None;
        }
        let frame = link.incoming.add(piece, max_frame)?;
        let (kind, body) = frame.split_first()?;
        match *kind {
            FRAME_HELLO => {
                if body.first() == Some(&LINK_VERSION) {
                    link.token = body[1..].try_into().ok();
                }
                None
            }
            FRAME_HAVE => {
                for id in ids(body).filter(|id| !relay.has_seen(id)) {
                    link.want(id, config);
                }
                None
            }
            FRAME_WANT => {
                for id in ids(body).filter(|id| relay.get(id).is_some()) {
                    link.send_packet(id);
                }
                None
            }
            FRAME_PACKET => {
                let expires = expiry_secs(body).ok()?;
                let latest = now_secs
                    + config.packet_ttl_secs
                    + crate::config::SECONDS_PER_HOUR
                    + config.clock_skew_secs;
                let id = packet_id(body);
                if expires <= now_secs || expires > latest {
                    self.wrong_times = self.wrong_times.saturating_add(1);
                    if link.asked.len() < config.seen_max_ids {
                        link.asked.insert(id);
                    }
                    return None;
                }
                self.wrong_times = 0;
                if relay.has_seen(&id) {
                    return None;
                }
                Some((id, body.to_vec(), expires))
            }
            _ => None,
        }
    }

    /// Offers a new packet to all neighbours except the one that sent it.
    pub fn spread(&mut self, id: PacketId, size: usize, from: Option<&str>, config: &Config) {
        let from_token = from.and_then(|name| self.links.get(name)?.token);
        let mut reached: HashSet<LinkToken> = from_token.into_iter().collect();
        for (name, link) in &mut self.links {
            if Some(name.as_str()) == from {
                continue;
            }
            // Send once to a phone that is connected twice.
            if let Some(token) = link.token {
                if !reached.insert(token) {
                    continue;
                }
            }
            if size <= config.push_max_bytes {
                link.send_packet(id);
            } else {
                link.offer(&[id], config);
            }
        }
    }

    /// Regular work for links that stay open for a long time: a new token, and
    /// the "have" list again.
    pub fn resync(&mut self, relay: &Relay, now_secs: u64, config: &Config) {
        self.renew_token(now_secs, config);
        let packets = relay.list();
        for link in self.links.values_mut() {
            if link.is_idle()
                && now_secs.abs_diff(link.last_sync_secs) >= config.resync_interval_secs
            {
                link.last_sync_secs = now_secs;
                link.offer(&packets, config);
            }
        }
    }
}

fn frame(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(1 + body.len());
    frame.push(kind);
    frame.extend_from_slice(body);
    frame
}

fn ids(body: &[u8]) -> impl Iterator<Item = PacketId> + '_ {
    body.chunks_exact(ID).map(|chunk| {
        let mut id = PacketId::default();
        id.copy_from_slice(chunk);
        id
    })
}
