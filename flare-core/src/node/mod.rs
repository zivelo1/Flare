//! One Flare phone: its identity, its contacts, its messages and its links.
//!
//! A `Node` does no radio work and starts no threads. The app calls it, then
//! reads `take_events` and `next_piece`.
//!
//! Rule for every change: first the database, in one transaction, then the
//! radio. A message that is shown as "waiting" is always stored.

mod contacts;
mod groups;
mod incoming;
mod messages;
mod searches;

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use libsignal_protocol::{IdentityKey, IdentityKeyPair};

use crate::config::{Config, MILLIS_PER_SECOND};
use crate::crypto::identity::{device_id, generate, to_hex};
use crate::crypto::seal::{self, PacketId, PairKey, SealTo};
use crate::crypto::store::Sessions;
use crate::crypto::{random, rng};
use crate::error::{CoreError, Result};
use crate::mesh::link::{LinkKind, Links};
use crate::mesh::relay::{Relay, Source};
use crate::protocol::content::{clean_name, decode, encode, Token};
use crate::protocol::invite::Invite;
use crate::protocol::search::Search;
use crate::storage::database::{OutboxKind, OutboxRow, Status};
use crate::storage::Database;

pub use groups::GroupInfo;
pub use messages::{Conversation, ConversationKind};
pub use searches::SearchInfo;

/// Returns the time in milliseconds since 1970. Tests use their own clock.
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

const SETTING_IDENTITY: &str = "identity";
const SETTING_REGISTRATION: &str = "registration";
const SETTING_NAME: &str = "name";
const SETTING_INVITES: &str = "invites";
/// Signal limits registration numbers to 14 bits.
const REGISTRATION_MASK: u32 = 0x3FFF;

/// Something the app should show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    MessageReceived {
        conversation_id: String,
        message_id: String,
    },
    StatusChanged {
        message_id: String,
        status: Status,
    },
    /// A person without an invite wants to talk to you.
    ContactRequest {
        contact_id: String,
    },
    /// The encrypted session with this person works now.
    ContactReady {
        contact_id: String,
    },
    GroupChanged {
        group_id: String,
    },
    SearchMatched {
        search_id: String,
        contact_id: String,
    },
    /// The search ended without a match: time is over, or too many attempts.
    SearchEnded {
        search_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    pub neighbours: u32,
    pub carried_packets: u32,
    pub carried_bytes: u64,
    /// Your messages that are not confirmed yet.
    pub undelivered: u32,
    /// Packets that were damaged, forged or repeated.
    pub refused_packets: u64,
    /// The time of this phone and the time of the phones near it do not match.
    pub clock_may_be_wrong: bool,
}

pub struct Node {
    db: Database,
    me: IdentityKeyPair,
    my_id: String,
    registration_id: u32,
    config: Config,
    clock: Clock,
    relay: Relay,
    links: Links,
    /// (contact, key) for every key that can open a packet to us.
    pair_keys: Vec<(String, PairKey)>,
    keys_changed: Cell<bool>,
    searches: RefCell<Vec<Search>>,
    events: RefCell<Vec<Event>>,
    /// Our packets that nobody needs any more.
    retired: RefCell<Vec<PacketId>>,
    refused_packets: u64,
}

impl Node {
    pub fn open(path: &str, key: &[u8], config: Config, clock: Clock) -> Result<Node> {
        Self::start(Database::open(path, key)?, config, clock)
    }

    pub fn start(db: Database, config: Config, clock: Clock) -> Result<Node> {
        let (me, registration_id) = db.atomic(|| load_identity(&db))?;
        let now = clock();
        let mut relay = Relay::default();
        for row in db.outbox_with_live_packet(now)? {
            if let Some(packet) = row.packet {
                let expires = row.packet_expires_at / MILLIS_PER_SECOND;
                relay.insert(
                    seal::packet_id(&packet),
                    packet,
                    expires,
                    Source::Own,
                    &config,
                );
            }
        }
        let searches = db
            .searches()?
            .iter()
            .map(|state| decode(state))
            .collect::<Result<Vec<Search>>>()?;
        let mut node = Node {
            my_id: device_id(me.identity_key()),
            me,
            registration_id,
            links: Links::new(now / MILLIS_PER_SECOND),
            db,
            config,
            clock,
            relay,
            pair_keys: Vec::new(),
            keys_changed: Cell::new(true),
            searches: RefCell::new(searches),
            events: RefCell::default(),
            retired: RefCell::default(),
            refused_packets: 0,
        };
        node.flush()?;
        Ok(node)
    }

    // ── You ─────────────────────────────────────────────────────────

    pub fn my_id(&self) -> &str {
        &self.my_id
    }

    pub fn name(&self) -> Result<String> {
        let name = self.db.setting(SETTING_NAME)?.unwrap_or_default();
        String::from_utf8(name).map_err(|_| CoreError::InvalidData("the stored name is damaged"))
    }

    pub fn set_name(&mut self, name: &str) -> Result<()> {
        self.db
            .save_setting(SETTING_NAME, clean_name(name).as_bytes())
    }

    /// The link for your QR code. Anybody who has it can add you without a
    /// request until it expires.
    pub fn my_invite(&mut self) -> Result<String> {
        let now = self.now();
        let lifetime = self.config.invite_lifetime_secs * MILLIS_PER_SECOND;
        let mut tokens = self.invite_tokens(now)?;
        // A new token well before the old one ends, so a shared link stays
        // useful for at least half of the lifetime. Also a new one after the
        // user removed somebody: that person has the old one.
        let removed_at = self.db.last_dismissed_at()?;
        let fresh = tokens.last().filter(|(_, end)| {
            *end >= now + lifetime / 2 && self.token_made_at(*end) >= removed_at
        });
        let token = match fresh {
            Some((token, _)) => *token,
            None => {
                let token = random();
                tokens.push((token, now + lifetime));
                self.db.save_setting(SETTING_INVITES, &encode(&tokens)?)?;
                token
            }
        };
        Ok(self.invite_with(token)?.to_link())
    }

    /// Makes all invites you shared before useless.
    pub fn reset_invites(&mut self) -> Result<()> {
        self.db
            .save_setting(SETTING_INVITES, &encode(&Vec::<(Token, u64)>::new())?)
    }

    fn token_made_at(&self, end: u64) -> u64 {
        end.saturating_sub(self.config.invite_lifetime_secs * MILLIS_PER_SECOND)
    }

    fn invite_tokens(&self, now: u64) -> Result<Vec<(Token, u64)>> {
        let mut tokens: Vec<(Token, u64)> = match self.db.setting(SETTING_INVITES)? {
            Some(stored) => decode(&stored)?,
            None => Vec::new(),
        };
        tokens.retain(|(_, end)| *end > now);
        Ok(tokens)
    }

    fn invite_with(&self, token: Token) -> Result<Invite> {
        Ok(Invite {
            identity_key: self.me.identity_key().serialize().to_vec(),
            token,
            name: self.name()?,
        })
    }

    // ── Links to other phones ───────────────────────────────────────

    /// False if too many links are open.
    pub fn link_connected(&mut self, link: &str, kind: LinkKind) -> bool {
        let now = self.now_secs();
        self.links
            .connected(link, kind, &self.relay, now, &self.config)
    }

    pub fn link_disconnected(&mut self, link: &str) {
        self.links.disconnected(link);
    }

    /// See [`Links::extra`].
    pub fn extra_links(&self, links: &[String]) -> Vec<String> {
        self.links.extra(links).into_iter().cloned().collect()
    }

    pub fn link_send_failed(&mut self, link: &str) {
        self.links.send_failed(link);
    }

    pub fn links_waiting(&self) -> Vec<String> {
        self.links.waiting()
    }

    /// The next bytes for a link, at most `mtu` long. Ask again when the radio
    /// has sent them: this is also how a message becomes "sent".
    pub fn next_piece(&mut self, link: &str, mtu: usize) -> Result<Option<Vec<u8>>> {
        let next = self.links.next_piece(link, mtu, &self.relay, &self.config);
        if let Some(packet) = next.sent {
            match self.db.outbox_owner(&packet)? {
                Some((message, Some(contact))) => {
                    self.raise_status(&message, &contact, Status::Sent)?;
                }
                Some((message, None)) => self.change_public_status(&message, Status::Sent)?,
                None => {}
            }
        }
        Ok(next.piece)
    }

    /// Handles bytes from a link. Damaged and forged data is counted and
    /// dropped. An error means that this phone has a problem.
    pub fn receive(&mut self, link: &str, piece: &[u8]) -> Result<()> {
        let now = self.now_secs();
        let received = self
            .links
            .receive(link, piece, &self.relay, now, &self.config);
        let Some((id, packet, expires)) = received else {
            return Ok(());
        };
        self.relay.insert(
            id,
            packet.clone(),
            expires,
            Source::Link(link.to_string()),
            &self.config,
        );
        // Packets for us are passed on too. Otherwise a neighbour could see
        // which packets are ours.
        self.links
            .spread(id, packet.len(), Some(link), &self.config);
        match self.handle_packet(&packet) {
            Ok(()) => {}
            Err(CoreError::InvalidData(_) | CoreError::Crypto(_) | CoreError::Rejected(_)) => {
                self.refused_packets += 1;
            }
            Err(problem) => return Err(problem),
        }
        self.flush()
    }

    /// Call this about once a minute, and when the app starts.
    pub fn tick(&mut self) -> Result<()> {
        let now = self.now();
        let lifetime = self.config.message_lifetime_secs * MILLIS_PER_SECOND;
        self.relay.drop_expired(now / MILLIS_PER_SECOND);
        self.atomic(|| {
            self.end_old_searches(now)?;
            self.restart_unanswered_sessions(now)?;
            // A repeated message can arrive until its sender gives up.
            self.db.forget_before(now.saturating_sub(2 * lifetime))
        })?;
        self.flush()?;
        self.links
            .resync(&self.relay, now / MILLIS_PER_SECOND, &self.config);
        Ok(())
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        self.events.take()
    }

    pub fn stats(&self) -> Result<Stats> {
        let (packets, bytes) = self.relay.carried();
        Ok(Stats {
            neighbours: self.links.neighbours() as u32,
            carried_packets: packets as u32,
            carried_bytes: bytes as u64,
            undelivered: self.db.undelivered_count()?,
            refused_packets: self.refused_packets,
            clock_may_be_wrong: self.links.clock_may_be_wrong(&self.config),
        })
    }

    // ── Shared by the other files ───────────────────────────────────

    fn now(&self) -> u64 {
        (self.clock)()
    }

    fn now_secs(&self) -> u64 {
        self.now() / MILLIS_PER_SECOND
    }

    fn event(&self, event: Event) {
        self.events.borrow_mut().push(event);
    }

    /// One database transaction. If it fails, its events are dropped too.
    fn atomic<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        let events = self.events.borrow().len();
        let retired = self.retired.borrow().len();
        let searches = self.searches.borrow().clone();
        let result = self.db.atomic(work);
        if result.is_err() {
            self.events.borrow_mut().truncate(events);
            self.retired.borrow_mut().truncate(retired);
            *self.searches.borrow_mut() = searches;
        }
        result
    }

    fn sessions(&self) -> Sessions<'_> {
        Sessions {
            db: &self.db,
            me: &self.me,
            my_id: &self.my_id,
            registration_id: self.registration_id,
        }
    }

    fn raise_status(&self, message: &str, contact: &str, status: Status) -> Result<()> {
        if self.db.raise_status(message, contact, status)? {
            self.report_status(message)?;
        }
        Ok(())
    }

    fn fail(&self, message: &str, contact: &str) -> Result<()> {
        if self.db.fail_delivery(message, contact)? {
            self.report_status(message)?;
        }
        Ok(())
    }

    /// A public message has no receivers that could confirm it.
    fn change_public_status(&self, message: &str, status: Status) -> Result<()> {
        if self.db.change_status(message, Status::Waiting, status)? {
            self.report_status(message)?;
        }
        Ok(())
    }

    fn report_status(&self, message: &str) -> Result<()> {
        if let Some(status) = self.db.message(message)?.and_then(|m| m.status) {
            self.event(Event::StatusChanged {
                message_id: message.to_string(),
                status,
            });
        }
        Ok(())
    }

    /// Puts everything in the outbox that has no live packet into a new one, and
    /// offers it to the neighbours. Every public function that writes to the
    /// outbox ends here.
    fn flush(&mut self) -> Result<()> {
        loop {
            for id in self.retired.take() {
                self.relay.release(&id, &self.config);
            }
            if self.keys_changed.replace(false) {
                self.pair_keys = self.all_pair_keys()?;
            }
            let due = self.db.outbox_due(self.now())?;
            if due.is_empty() {
                return Ok(());
            }
            for row in due {
                self.send_row(row)?;
            }
            // A session that broke has added new rows.
        }
    }

    fn all_pair_keys(&self) -> Result<Vec<(String, PairKey)>> {
        let mut keys = Vec::new();
        for contact in self.db.contacts()? {
            let all = [Some(contact.inbound_key), contact.old_inbound_key];
            for key in all.into_iter().chain([Some(contact.first_key)]).flatten() {
                keys.push((contact.id.clone(), key));
            }
        }
        Ok(keys)
    }

    fn send_row(&mut self, row: OutboxRow) -> Result<()> {
        let now = self.now();
        let is_over = row.packet.is_some() && !row.repeat;
        if is_over || row.expires_at <= now {
            return self.atomic(|| {
                self.retire(row.packet.iter().map(|p| seal::packet_id(p)).collect());
                self.db.delete_outbox(row.id)?;
                match &row.contact_id {
                    Some(contact) => {
                        if let Some(about) = &row.about {
                            self.renew_state(contact, about)?;
                        }
                        self.fail(&row.message_id, contact)
                    }
                    None => self.change_public_status(&row.message_id, Status::Failed),
                }
            });
        }
        let Some((packet, id, expires)) = self.atomic(|| self.pack(&row, now))? else {
            return Ok(());
        };
        let size = packet.len();
        self.relay
            .insert(id, packet, expires, Source::Own, &self.config);
        self.links.spread(id, size, None, &self.config);
        Ok(())
    }

    /// Makes the packet for a row. `None` if the row must wait for a new session.
    fn pack(&self, row: &OutboxRow, now: u64) -> Result<Option<(Vec<u8>, PacketId, u64)>> {
        let contact = match &row.contact_id {
            Some(id) => self.db.contact(id)?,
            None => None,
        };
        let ends = now / MILLIS_PER_SECOND + self.config.packet_ttl_secs;
        let packet = match (row.kind, &contact) {
            (OutboxKind::Public, _) => seal::seal(SealTo::Public, &row.payload, ends)?,
            (OutboxKind::Hello, Some(contact)) => {
                let identity = IdentityKey::decode(&contact.identity_key)?;
                seal::seal(SealTo::Hello(&identity), &row.payload, ends)?
            }
            (OutboxKind::Session, Some(contact)) => {
                let key = contact
                    .outbound_key
                    .ok_or(CoreError::Rejected("a session has no sealing key"))?;
                match self.encrypt(contact, row) {
                    Ok(message) => seal::seal(SealTo::Pair(&key), &message, ends)?,
                    Err(CoreError::Crypto(_)) => {
                        // One broken session must not stop the messages to all
                        // the other people.
                        self.restart_session(&contact.id)?;
                        return Ok(None);
                    }
                    Err(problem) => return Err(problem),
                }
            }
            (_, None) => return Err(CoreError::Rejected("an outbox row has no contact")),
        };
        let expires = seal::expiry_secs(&packet)?;
        let id = seal::packet_id(&packet);
        self.db
            .set_outbox_packet(row.id, &packet, &id, expires * MILLIS_PER_SECOND)?;
        Ok(Some((packet, id, expires)))
    }

    /// Our packets that nobody needs any more.
    fn retire(&self, packets: Vec<PacketId>) {
        self.retired.borrow_mut().extend(packets);
    }
}

fn load_identity(db: &Database) -> Result<(IdentityKeyPair, u32)> {
    let stored = (
        db.setting(SETTING_IDENTITY)?,
        db.setting(SETTING_REGISTRATION)?,
    );
    match stored {
        (Some(identity), Some(registration)) => {
            let me = IdentityKeyPair::try_from(identity.as_slice())?;
            Ok((me, decode(&registration)?))
        }
        (None, None) => {
            let me = generate();
            let registration = rand::Rng::random::<u32>(&mut rng()) & REGISTRATION_MASK;
            db.save_setting(SETTING_IDENTITY, &me.serialize())?;
            db.save_setting(SETTING_REGISTRATION, &encode(&registration)?)?;
            Ok((me, registration))
        }
        // Never replace half an identity with a new one: that would cut the
        // user off from all contacts without a word.
        _ => Err(CoreError::DatabaseLocked("the identity is damaged".into())),
    }
}

/// The local ID of a message from another person. It contains the sender, so
/// nobody can take the ID of somebody else's message.
fn received_id(sender: &str, wire_id: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    const BYTES: usize = 16;
    let digest = Sha256::new()
        .chain_update(sender.as_bytes())
        .chain_update(wire_id)
        .finalize();
    to_hex(&digest[..BYTES])
}
