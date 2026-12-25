//! The interface for the Kotlin and Swift apps. No logic lives here: it locks
//! the node, calls it, and changes the types.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::config::Config;
use crate::crypto::codes;
use crate::error::CoreError;
use crate::mesh::link::LinkKind;
use crate::node::{self, Node};
use crate::power::{PowerManager, PowerTier};
use crate::protocol::content::MediaKind;
use crate::protocol::invite::Invite;
use crate::storage::database as db;

/// Error for the apps. The text is for logs; the app shows its own words.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum FlareError {
    /// The database cannot be opened with this key, or it is damaged.
    #[error("{0}")]
    DatabaseLocked(String),
    #[error("{0}")]
    Storage(String),
    #[error("{0}")]
    Crypto(String),
    /// A code, a link or a message that does not follow the format.
    #[error("{0}")]
    InvalidData(String),
    /// The request is not allowed. The text says why.
    #[error("{0}")]
    Rejected(String),
}

impl From<CoreError> for FlareError {
    fn from(e: CoreError) -> Self {
        let text = e.to_string();
        match e {
            CoreError::DatabaseLocked(_) => FlareError::DatabaseLocked(text),
            CoreError::Storage(_) | CoreError::StoreFailed(_) => FlareError::Storage(text),
            CoreError::Crypto(_) => FlareError::Crypto(text),
            CoreError::InvalidData(_) => FlareError::InvalidData(text),
            CoreError::Rejected(_) => FlareError::Rejected(text),
        }
    }
}

type Result<T> = std::result::Result<T, FlareError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MessageStatus {
    Waiting,
    Sent,
    Delivered,
    Read,
    Failed,
}

impl From<db::Status> for MessageStatus {
    fn from(status: db::Status) -> Self {
        match status {
            db::Status::Waiting => MessageStatus::Waiting,
            db::Status::Sent => MessageStatus::Sent,
            db::Status::Delivered => MessageStatus::Delivered,
            db::Status::Read => MessageStatus::Read,
            db::Status::Failed => MessageStatus::Failed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MessageKind {
    Text,
    Voice,
    Image,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MediaType {
    Voice,
    Image,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct ChatMessage {
    pub id: String,
    pub conversation_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub kind: MessageKind,
    /// The text. Empty for voice and images.
    pub text: String,
    /// The file. Empty for text, and in lists.
    pub data: Vec<u8>,
    pub sent_at_ms: u64,
    pub outgoing: bool,
    pub is_read: bool,
    /// Only for messages you sent.
    pub status: Option<MessageStatus>,
}

impl TryFrom<db::Message> for ChatMessage {
    type Error = FlareError;

    fn try_from(m: db::Message) -> Result<Self> {
        let (kind, text, data) = match m.kind {
            db::MessageKind::Text => {
                let text = String::from_utf8(m.body)
                    .map_err(|_| FlareError::Storage("a stored message is damaged".into()))?;
                (MessageKind::Text, text, Vec::new())
            }
            db::MessageKind::Voice => (MessageKind::Voice, String::new(), m.body),
            db::MessageKind::Image => (MessageKind::Image, String::new(), m.body),
        };
        Ok(ChatMessage {
            id: m.id,
            conversation_id: m.conversation_id,
            sender_id: m.sender_id,
            sender_name: m.sender_name,
            kind,
            text,
            data,
            sent_at_ms: m.sent_at,
            outgoing: m.outgoing,
            is_read: m.is_read,
            status: m.status.map(Into::into),
        })
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Contact {
    pub id: String,
    /// The name to show: your name for this person, or the name they chose.
    pub name: String,
    pub profile_name: String,
    pub verified: bool,
    /// The two phones have exchanged keys.
    pub ready: bool,
    pub created_at_ms: u64,
}

impl From<db::Contact> for Contact {
    fn from(c: db::Contact) -> Self {
        Contact {
            name: c.name().to_string(),
            id: c.id,
            profile_name: c.profile_name,
            verified: c.verified,
            ready: c.has_session,
            created_at_ms: c.created_at,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct InvitePreview {
    pub id: String,
    pub name: String,
    pub already_a_contact: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ConversationKind {
    Direct,
    Group,
    Broadcast,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Conversation {
    pub id: String,
    pub kind: ConversationKind,
    /// Empty for the public broadcast: the app uses its own words.
    pub title: String,
    pub verified: bool,
    pub ready: bool,
    pub unread: u32,
    pub last_message: Option<ChatMessage>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GroupMember {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct GroupInfo {
    pub id: String,
    pub name: String,
    pub i_am_admin: bool,
    pub active: bool,
    pub members: Vec<GroupMember>,
}

impl From<node::GroupInfo> for GroupInfo {
    fn from(g: node::GroupInfo) -> Self {
        GroupInfo {
            id: g.id,
            name: g.name,
            i_am_admin: g.i_am_admin,
            active: g.active,
            members: g
                .members
                .into_iter()
                .map(|(id, name)| GroupMember { id, name })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct Search {
    pub id: String,
    pub label: String,
    pub expires_at_ms: u64,
}

impl From<node::SearchInfo> for Search {
    fn from(s: node::SearchInfo) -> Self {
        Search {
            id: s.id,
            label: s.label,
            expires_at_ms: s.expires_at_ms,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LinkType {
    Bluetooth,
    Wifi,
}

#[derive(Debug, Clone, uniffi::Enum)]
pub enum FlareEvent {
    MessageReceived {
        conversation_id: String,
        message_id: String,
    },
    StatusChanged {
        message_id: String,
        status: MessageStatus,
    },
    ContactRequest {
        contact_id: String,
    },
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
    SearchEnded {
        search_id: String,
    },
}

impl From<node::Event> for FlareEvent {
    fn from(event: node::Event) -> Self {
        use node::Event;
        match event {
            Event::MessageReceived {
                conversation_id,
                message_id,
            } => FlareEvent::MessageReceived {
                conversation_id,
                message_id,
            },
            Event::StatusChanged { message_id, status } => FlareEvent::StatusChanged {
                message_id,
                status: status.into(),
            },
            Event::ContactRequest { contact_id } => FlareEvent::ContactRequest { contact_id },
            Event::ContactReady { contact_id } => FlareEvent::ContactReady { contact_id },
            Event::GroupChanged { group_id } => FlareEvent::GroupChanged { group_id },
            Event::SearchMatched {
                search_id,
                contact_id,
            } => FlareEvent::SearchMatched {
                search_id,
                contact_id,
            },
            Event::SearchEnded { search_id } => FlareEvent::SearchEnded { search_id },
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MeshStats {
    pub neighbours: u32,
    pub carried_packets: u32,
    pub carried_bytes: u64,
    pub undelivered: u32,
    pub refused_packets: u64,
    /// The time of this phone and the time of the phones near it do not match,
    /// so they refuse each other's messages.
    pub clock_may_be_wrong: bool,
}

/// What the phone's radio should do now to save battery.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PowerPlan {
    /// "high", "balanced", "low_power" or "ultra_low".
    pub tier: String,
    pub burst_scan_ms: u32,
    pub burst_sleep_ms: u32,
    pub use_burst_mode: bool,
}

#[derive(uniffi::Object)]
pub struct FlareNode {
    node: Mutex<Node>,
    power: PowerManager,
}

fn system_time_ms() -> u64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the phone's clock is set before 1970");
    since.as_millis() as u64
}

impl FlareNode {
    /// If a call panicked, the node may be half changed in memory. Continuing
    /// would hide that, so every later call fails loudly too.
    fn node(&self) -> MutexGuard<'_, Node> {
        self.node.lock().expect("an earlier call failed")
    }
}

#[uniffi::export]
impl FlareNode {
    /// Opens the database at `path`, or creates it. `key` is 32 random bytes
    /// from the phone's protected storage.
    #[uniffi::constructor]
    pub fn open(path: String, key: Vec<u8>) -> Result<Arc<Self>> {
        let node = Node::open(&path, &key, Config::default(), Arc::new(system_time_ms))?;
        let power = PowerManager::with_defaults();
        power.on_start(seconds());
        Ok(Arc::new(FlareNode {
            node: Mutex::new(node),
            power,
        }))
    }

    // ── You ─────────────────────────────────────────────────────────

    pub fn my_id(&self) -> String {
        self.node().my_id().to_string()
    }

    pub fn my_name(&self) -> Result<String> {
        Ok(self.node().name()?)
    }

    pub fn set_my_name(&self, name: String) -> Result<()> {
        Ok(self.node().set_name(&name)?)
    }

    /// The text for your QR code and your invite link.
    pub fn my_invite(&self) -> Result<String> {
        Ok(self.node().my_invite()?)
    }

    pub fn reset_invites(&self) -> Result<()> {
        Ok(self.node().reset_invites()?)
    }

    // ── Contacts ────────────────────────────────────────────────────

    /// Reads an invite without adding the person, so the app can ask first.
    pub fn preview_invite(&self, link: String) -> Result<InvitePreview> {
        let invite = Invite::from_link(&link)?;
        let id = crate::crypto::identity::device_id(&invite.key()?);
        let already_a_contact = self.node().contacts()?.iter().any(|c| c.id == id);
        Ok(InvitePreview {
            id,
            name: invite.name,
            already_a_contact,
        })
    }

    pub fn add_contact(&self, link: String, in_person: bool) -> Result<Contact> {
        Ok(self.node().add_contact(&link, in_person)?.into())
    }

    pub fn contacts(&self) -> Result<Vec<Contact>> {
        Ok(self
            .node()
            .contacts()?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    pub fn contact(&self, id: String) -> Result<Contact> {
        Ok(self.node().contact(&id)?.into())
    }

    pub fn contact_requests(&self) -> Result<Vec<Contact>> {
        let requests = self.node().contact_requests()?;
        Ok(requests.into_iter().map(Into::into).collect())
    }

    pub fn accept_request(&self, id: String) -> Result<()> {
        Ok(self.node().accept_request(&id)?)
    }

    pub fn decline_request(&self, id: String) -> Result<()> {
        Ok(self.node().decline_request(&id)?)
    }

    pub fn rename_contact(&self, id: String, name: String) -> Result<()> {
        Ok(self.node().rename_contact(&id, &name)?)
    }

    pub fn set_verified(&self, id: String, verified: bool) -> Result<()> {
        Ok(self.node().set_verified(&id, verified)?)
    }

    pub fn safety_number(&self, id: String) -> Result<String> {
        Ok(self.node().safety_number(&id)?)
    }

    pub fn delete_contact(&self, id: String) -> Result<()> {
        Ok(self.node().delete_contact(&id)?)
    }

    // ── Messages ────────────────────────────────────────────────────

    pub fn send_text(&self, conversation_id: String, text: String) -> Result<ChatMessage> {
        self.node().send_text(&conversation_id, &text)?.try_into()
    }

    pub fn send_media(
        &self,
        conversation_id: String,
        kind: MediaType,
        data: Vec<u8>,
    ) -> Result<ChatMessage> {
        let kind = match kind {
            MediaType::Voice => MediaKind::Voice,
            MediaType::Image => MediaKind::Image,
        };
        self.node()
            .send_media(&conversation_id, kind, &data)?
            .try_into()
    }

    pub fn conversations(&self) -> Result<Vec<Conversation>> {
        let conversations = self.node().conversations()?;
        conversations
            .into_iter()
            .map(|c| {
                Ok(Conversation {
                    id: c.id,
                    kind: match c.kind {
                        node::ConversationKind::Direct => ConversationKind::Direct,
                        node::ConversationKind::Group => ConversationKind::Group,
                        node::ConversationKind::Broadcast => ConversationKind::Broadcast,
                    },
                    title: c.title,
                    verified: c.verified,
                    ready: c.ready,
                    unread: c.unread,
                    last_message: c.last.map(TryInto::try_into).transpose()?,
                })
            })
            .collect()
    }

    /// `data` is empty in this list. `message` gives a photo or a sound.
    pub fn messages(&self, conversation_id: String) -> Result<Vec<ChatMessage>> {
        let messages = self.node().messages(&conversation_id)?;
        messages.into_iter().map(TryInto::try_into).collect()
    }

    pub fn message(&self, id: String) -> Result<ChatMessage> {
        self.node().message(&id)?.try_into()
    }

    pub fn mark_read(&self, conversation_id: String, tell_senders: bool) -> Result<()> {
        Ok(self.node().mark_read(&conversation_id, tell_senders)?)
    }

    pub fn delete_conversation(&self, conversation_id: String) -> Result<()> {
        Ok(self.node().delete_conversation(&conversation_id)?)
    }

    // ── Groups ──────────────────────────────────────────────────────

    pub fn create_group(&self, name: String, member_ids: Vec<String>) -> Result<GroupInfo> {
        Ok(self.node().create_group(&name, &member_ids)?.into())
    }

    pub fn groups(&self) -> Result<Vec<GroupInfo>> {
        Ok(self.node().groups()?.into_iter().map(Into::into).collect())
    }

    pub fn group(&self, id: String) -> Result<GroupInfo> {
        Ok(self.node().group(&id)?.into())
    }

    pub fn add_group_member(&self, group_id: String, contact_id: String) -> Result<()> {
        Ok(self.node().add_group_member(&group_id, &contact_id)?)
    }

    pub fn remove_group_member(&self, group_id: String, member_id: String) -> Result<()> {
        Ok(self.node().remove_group_member(&group_id, &member_id)?)
    }

    pub fn leave_group(&self, group_id: String) -> Result<()> {
        Ok(self.node().leave_group(&group_id)?)
    }

    pub fn delete_group(&self, group_id: String) -> Result<()> {
        Ok(self.node().delete_group(&group_id)?)
    }

    // ── Searches ────────────────────────────────────────────────────

    pub fn search_phrase(&self, phrase: String) -> Result<Search> {
        Ok(self.node().search_phrase(&phrase)?.into())
    }

    pub fn search_phone(&self, my_number: String, their_number: String) -> Result<Search> {
        Ok(self.node().search_phone(&my_number, &their_number)?.into())
    }

    pub fn searches(&self) -> Vec<Search> {
        self.node().searches().into_iter().map(Into::into).collect()
    }

    pub fn cancel_search(&self, id: String) -> Result<()> {
        Ok(self.node().cancel_search(&id)?)
    }

    // ── Links to other phones ───────────────────────────────────────

    /// False if too many links are open; the app should close this one.
    pub fn link_connected(&self, link: String, kind: LinkType) -> bool {
        let kind = match kind {
            LinkType::Bluetooth => LinkKind::Bluetooth,
            LinkType::Wifi => LinkKind::Wifi,
        };
        self.node().link_connected(&link, kind)
    }

    pub fn link_disconnected(&self, link: String) {
        self.node().link_disconnected(&link);
    }

    /// Phones change their Bluetooth address, so an app can open a second link
    /// to the same phone. Give the links that the app opened, the oldest first.
    /// The result is the ones that it should close.
    pub fn extra_links(&self, links: Vec<String>) -> Vec<String> {
        self.node().extra_links(&links)
    }

    pub fn link_send_failed(&self, link: String) {
        self.node().link_send_failed(&link);
    }

    /// Links that have something to send.
    pub fn links_waiting(&self) -> Vec<String> {
        self.node().links_waiting()
    }

    /// The next bytes to send on a link, at most `mtu` long. Ask again when the
    /// radio has sent them, also if you expect nothing more: this tells the core
    /// that the message is out.
    pub fn next_piece(&self, link: String, mtu: u32) -> Result<Option<Vec<u8>>> {
        Ok(self.node().next_piece(&link, mtu as usize)?)
    }

    pub fn receive(&self, link: String, piece: Vec<u8>) -> Result<()> {
        Ok(self.node().receive(&link, &piece)?)
    }

    /// Call this once a minute and when the app starts.
    pub fn tick(&self) -> Result<()> {
        Ok(self.node().tick()?)
    }

    pub fn take_events(&self) -> Vec<FlareEvent> {
        let events = self.node().take_events();
        events.into_iter().map(Into::into).collect()
    }

    pub fn stats(&self) -> Result<MeshStats> {
        let stats = self.node().stats()?;
        Ok(MeshStats {
            neighbours: stats.neighbours,
            carried_packets: stats.carried_packets,
            carried_bytes: stats.carried_bytes,
            undelivered: stats.undelivered,
            refused_packets: stats.refused_packets,
            clock_may_be_wrong: stats.clock_may_be_wrong,
        })
    }

    // ── Battery ─────────────────────────────────────────────────────

    pub fn set_battery(&self, percent: u8) {
        self.power.update_battery(percent);
    }

    pub fn set_battery_saver(&self, on: bool) {
        self.power.set_user_battery_saver(on);
    }

    pub fn peer_discovered(&self) {
        self.power.on_peer_discovered(seconds());
    }

    pub fn data_moved(&self) {
        self.power.on_data_activity(seconds());
    }

    pub fn power_plan(&self) -> Result<PowerPlan> {
        let (neighbours, waiting) = {
            let node = self.node();
            (node.stats()?.neighbours, !node.links_waiting().is_empty())
        };
        self.power.update_connected_peers(neighbours);
        self.power.set_has_pending_outbound(waiting);
        let plan = self.power.evaluate(seconds());
        Ok(PowerPlan {
            tier: match plan.tier {
                PowerTier::High => "high",
                PowerTier::Balanced => "balanced",
                PowerTier::LowPower => "low_power",
                PowerTier::UltraLow => "ultra_low",
            }
            .to_string(),
            burst_scan_ms: plan.burst_scan_duration_ms,
            burst_sleep_ms: plan.burst_sleep_duration_ms,
            use_burst_mode: plan.use_burst_mode,
        })
    }
}

fn seconds() -> i64 {
    (system_time_ms() / crate::config::MILLIS_PER_SECOND) as i64
}

/// The conversation ID of the public broadcast.
#[uniffi::export]
pub fn broadcast_conversation() -> String {
    db::BROADCAST_CONVERSATION.to_string()
}

/// Largest photo or voice message, in bytes.
#[uniffi::export]
pub fn max_media_bytes() -> u32 {
    Config::default().max_media_bytes as u32
}

/// Shortest search phrase, in characters.
#[uniffi::export]
pub fn min_phrase_chars() -> u32 {
    Config::default().min_phrase_chars as u32
}

/// Most people in one group, yourself included.
#[uniffi::export]
pub fn max_group_members() -> u32 {
    Config::default().max_group_members as u32
}

/// Slow, salted hash of an app-lock code.
#[uniffi::export]
pub fn hash_lock_code(code: String) -> Result<String> {
    Ok(codes::hash(&code)?)
}

#[uniffi::export]
pub fn verify_lock_code(code: String, stored: String) -> Result<bool> {
    Ok(codes::verify(&code, &stored)?)
}
