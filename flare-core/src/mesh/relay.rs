//! The packets this phone carries. In memory only: a phone that is taken away
//! holds no packets of other people.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use crate::config::Config;
use crate::crypto::seal::PacketId;

/// Who gave us a packet. Used to share the memory fairly.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Source {
    Own,
    /// Our packet that nobody needs any more. See [`Relay::release`].
    Released,
    Link(String),
}

struct Stored {
    bytes: Arc<Vec<u8>>,
    expires_at_secs: u64,
    source: Source,
    order: u64,
}

#[derive(Default)]
pub struct Relay {
    packets: HashMap<PacketId, Stored>,
    seen: HashMap<PacketId, u64>,
    seen_by_expiry: BTreeSet<(u64, PacketId)>,
    next_order: u64,
    relayed_bytes: usize,
}

impl Relay {
    pub fn has_seen(&self, id: &PacketId) -> bool {
        self.seen.contains_key(id)
    }

    pub fn get(&self, id: &PacketId) -> Option<Arc<Vec<u8>>> {
        self.packets.get(id).map(|p| Arc::clone(&p.bytes))
    }

    /// Adds a packet. False if it is already known.
    pub fn insert(
        &mut self,
        id: PacketId,
        bytes: Vec<u8>,
        expires_at_secs: u64,
        source: Source,
        config: &Config,
    ) -> bool {
        if self.has_seen(&id) {
            return false;
        }
        if source != Source::Own {
            self.relayed_bytes += bytes.len();
        }
        self.next_order += 1;
        self.packets.insert(
            id,
            Stored {
                bytes: Arc::new(bytes),
                expires_at_secs,
                source,
                order: self.next_order,
            },
        );
        self.remember(id, expires_at_secs, config);
        self.make_room(config);
        true
    }

    fn remember(&mut self, id: PacketId, expires_at_secs: u64, config: &Config) {
        self.seen.insert(id, expires_at_secs);
        self.seen_by_expiry.insert((expires_at_secs, id));
        while self.seen.len() > config.seen_max_ids {
            // Never forget a packet that is still here. It would be taken again
            // from the next neighbour, and go around without an end.
            let oldest = self
                .seen_by_expiry
                .iter()
                .find(|(_, id)| !self.packets.contains_key(id))
                .copied();
            let Some(oldest) = oldest else { return };
            self.seen_by_expiry.remove(&oldest);
            self.seen.remove(&oldest.1);
        }
    }

    /// Nobody needs this packet of ours any more. We still carry it like the
    /// packet of another person: a phone that drops it early shows that it
    /// wrote it.
    pub fn release(&mut self, id: &PacketId, config: &Config) {
        if let Some(packet) = self.packets.get_mut(id) {
            if packet.source == Source::Own {
                packet.source = Source::Released;
                self.relayed_bytes += packet.bytes.len();
                self.make_room(config);
            }
        }
    }

    /// Drops packets until the limits hold. The link that uses the most memory
    /// loses its oldest packet first, so one phone cannot push out all others.
    fn make_room(&mut self, config: &Config) {
        loop {
            let mut used: HashMap<&Source, usize> = HashMap::new();
            let mut count = 0;
            for packet in self.packets.values().filter(|p| p.source != Source::Own) {
                *used.entry(&packet.source).or_default() += packet.bytes.len();
                count += 1;
            }
            if self.relayed_bytes <= config.relay_budget_bytes && count <= config.relay_max_packets
            {
                return;
            }
            let Some(largest) = used
                .into_iter()
                .max_by_key(|(_, bytes)| *bytes)
                .map(|(source, _)| source.clone())
            else {
                return;
            };
            let oldest = self
                .packets
                .iter()
                .filter(|(_, p)| p.source == largest)
                .min_by_key(|(_, p)| p.order)
                .map(|(id, _)| *id);
            if let Some(id) = oldest {
                self.remove(&id);
            }
        }
    }

    /// Stops carrying a packet. It stays in the "seen" list.
    fn remove(&mut self, id: &PacketId) {
        if let Some(packet) = self.packets.remove(id) {
            if packet.source != Source::Own {
                self.relayed_bytes -= packet.bytes.len();
            }
        }
    }

    pub fn drop_expired(&mut self, now_secs: u64) {
        let expired: Vec<PacketId> = self
            .packets
            .iter()
            .filter(|(_, p)| p.expires_at_secs <= now_secs)
            .map(|(id, _)| *id)
            .collect();
        for id in expired {
            self.remove(&id);
        }
        while let Some(&(expiry, id)) = self.seen_by_expiry.first() {
            if expiry > now_secs {
                break;
            }
            self.seen_by_expiry.pop_first();
            self.seen.remove(&id);
        }
    }

    /// All packets, the newest first. Ours have no special place in the list:
    /// that would show a neighbour which ones they are.
    pub fn list(&self) -> Vec<PacketId> {
        let mut ids: Vec<(u64, PacketId)> =
            self.packets.iter().map(|(id, p)| (p.order, *id)).collect();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        ids.into_iter().map(|(_, id)| id).collect()
    }

    /// Number of packets and bytes carried for other people.
    pub fn carried(&self) -> (usize, usize) {
        let others = self
            .packets
            .values()
            .filter(|p| matches!(p.source, Source::Link(_)));
        others.fold((0, 0), |(count, bytes), p| {
            (count + 1, bytes + p.bytes.len())
        })
    }
}
