//! Packets from the mesh.

use super::{received_id, Event, Node};
use crate::config::{MILLIS_PER_SECOND, SECONDS_PER_HOUR};
use crate::crypto::identity::{device_id, to_hex};
use crate::crypto::random;
use crate::crypto::seal::{self, Opened, PairKey};
use crate::error::{CoreError, Result};
use crate::protocol::content::{
    clean_name, decode, encode, Body, Broadcast, Content, GroupId, MediaKind, MessageId, Public,
    SessionMessage,
};
use crate::storage::database::{
    Contact, Message, MessageKind, OutboxKind, Relationship, Status, BROADCAST_CONVERSATION,
};
use crate::transport::compression::decompress_payload;

/// A chat message that is decrypted and checked.
pub(super) struct Received {
    pub id: MessageId,
    pub sent_at_ms: u64,
    pub kind: MessageKind,
    pub body: Vec<u8>,
}

/// What a received message needs next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    /// Tell the sender that it arrived.
    Confirm,
    /// Nothing. Receipts are not confirmed: that would never end.
    Silent,
    /// The user cannot see it (yet), so it does not count as arrived. The sender
    /// repeats it.
    NotShown,
}

impl Node {
    pub(super) fn handle_packet(&self, packet: &[u8]) -> Result<()> {
        let keys: Vec<PairKey> = self.pair_keys.iter().map(|(_, key)| *key).collect();
        match seal::open(packet, &keys, self.me.private_key()) {
            None => Ok(()),
            Some(Opened::Pair(index, content)) => {
                let (contact, key) = &self.pair_keys[index];
                self.on_session_message(contact, key, &content)
            }
            Some(Opened::Hello(content)) => self.atomic(|| self.on_hello(&content)),
            Some(Opened::Public(content)) => match decode(&content)? {
                Public::Broadcast { body, signature } => {
                    self.atomic(|| self.on_broadcast(&body, &signature))
                }
                Public::Search(announcement) => self.atomic(|| self.on_announcement(&announcement)),
                Public::SearchReply(reply) => self.atomic(|| self.on_search_reply(&reply)),
            },
        }
    }

    fn on_session_message(&self, contact_id: &str, key: &PairKey, bytes: &[u8]) -> Result<()> {
        let message: SessionMessage = decode(bytes)?;
        let seen_id = received_id(contact_id, &message.id);
        if let Some(needs_receipt) = self.db.seen(&seen_id)? {
            // The sender repeats it, so our confirmation was lost.
            return match needs_receipt {
                true => self.atomic(|| self.confirm(contact_id, &message.id)),
                false => Ok(()),
            };
        }
        if !message.starts_session && !self.contact(contact_id)?.has_session {
            // The other phone still uses a session that this one does not have
            // any more. With a new hello it starts again and repeats this.
            return self.atomic(|| self.open_session(contact_id));
        }
        self.atomic(|| {
            let mut contact = self.contact(contact_id)?;
            let is_first = !contact.has_session;
            let (plain, answers_hello) = self.sessions().decrypt(contact_id, &message)?;
            let plain = decompress_payload(&plain)
                .map_err(|_| CoreError::InvalidData("unreadable message"))?;
            let content: Content = decode(&plain)?;
            if content.id != message.id {
                return Err(CoreError::InvalidData("a message has two IDs"));
            }
            if answers_hello {
                // Our hello did its work. The other phone may not have the old
                // session any more.
                self.retire(self.db.clear_outbox(contact_id, OutboxKind::Hello)?);
                self.retire(self.db.encrypt_again(contact_id)?);
            }

            let now = self.now();
            let latest = now + self.config.clock_skew_secs * MILLIS_PER_SECOND;
            // A repeated message is older than the newest key of its sender.
            if answers_hello || content.sent_at_ms >= contact.last_message_at {
                contact.outbound_key = Some(content.seal_key);
            }
            contact.last_message_at = contact.last_message_at.max(content.sent_at_ms.min(latest));
            contact.has_session = true;
            self.renew_inbound_key(&mut contact, key, now);
            self.db.update_contact(&contact)?;

            let outcome = self.on_content(contact, content)?;
            if outcome != Outcome::NotShown {
                self.db
                    .first_time_seen(&seen_id, outcome == Outcome::Confirm, now)?;
            }
            if outcome == Outcome::Confirm {
                self.confirm(contact_id, &message.id)?;
            }
            if is_first {
                self.session_ready(contact_id)?;
            }
            Ok(())
        })
    }

    /// Changes the key for the outside of the packets to us from time to time.
    /// Somebody who takes this phone later cannot find out which recorded
    /// packets were for us.
    fn renew_inbound_key(&self, contact: &mut Contact, used: &PairKey, now: u64) {
        if *used != contact.inbound_key {
            return;
        }
        let lifetime = self.config.seal_key_lifetime_secs * MILLIS_PER_SECOND;
        if contact.inbound_used_at == 0 {
            contact.inbound_used_at = now;
        } else if contact.inbound_used_at.saturating_add(lifetime) <= now {
            contact.old_inbound_key = Some(contact.inbound_key);
            contact.inbound_key = random();
            contact.inbound_used_at = 0;
            self.keys_changed.set(true);
        }
    }

    fn on_content(&self, mut contact: Contact, content: Content) -> Result<Outcome> {
        let received = |kind, body| Received {
            id: content.id,
            sent_at_ms: content.sent_at_ms,
            kind,
            body,
        };
        match content.body {
            Body::Receipt { read, ids } => {
                self.on_receipt(&contact.id, read, &ids)?;
                Ok(Outcome::Silent)
            }
            Body::Welcome { name } => {
                contact.profile_name = clean_name(&name);
                self.db.update_contact(&contact)?;
                Ok(Outcome::Confirm)
            }
            Body::Text { group, text } => {
                if text.len() > self.config.max_text_bytes {
                    return Err(CoreError::InvalidData("a text is too long"));
                }
                let message = received(MessageKind::Text, text.into_bytes());
                self.on_chat(&contact, group, message)
            }
            Body::Media { group, kind, data } => {
                if data.len() > self.config.max_media_bytes {
                    return Err(CoreError::InvalidData("a file is too large"));
                }
                let kind = match kind {
                    MediaKind::Voice => MessageKind::Voice,
                    MediaKind::Image => MessageKind::Image,
                };
                self.on_chat(&contact, group, received(kind, data))
            }
            Body::Group(state) => {
                self.on_group_state(&contact, state)?;
                Ok(Outcome::Confirm)
            }
            Body::GroupLeave { group } => {
                self.on_group_leave(&contact.id, &group)?;
                Ok(Outcome::Confirm)
            }
        }
    }

    /// A receipt comes through the encrypted session, so only the receiver of a
    /// message can confirm it, and only for itself.
    fn on_receipt(&self, contact_id: &str, read: bool, ids: &[MessageId]) -> Result<()> {
        if ids.len() > self.config.max_receipt_ids {
            return Err(CoreError::InvalidData("a receipt is too long"));
        }
        let status = if read {
            Status::Read
        } else {
            Status::Delivered
        };
        for id in ids {
            let id = to_hex(id);
            if let Some((row, packet)) = self.db.confirm_outbox(&id, contact_id)? {
                self.retire(packet.into_iter().collect());
                let limit = self.config.overtaken_limit;
                self.retire(self.db.overtake(contact_id, row, limit)?);
            }
            self.raise_status(&id, contact_id, status)?;
        }
        Ok(())
    }

    fn on_chat(
        &self,
        contact: &Contact,
        group: Option<GroupId>,
        message: Received,
    ) -> Result<Outcome> {
        let Some(group) = group else {
            if contact.relationship == Relationship::Contact {
                self.store_received(&contact.id, contact, message)?;
                return Ok(Outcome::Confirm);
            }
            let dismissal = self.db.dismissal(&contact.id)?;
            if dismissal.is_some_and(|d| d.is_after(message.sent_at_ms)) {
                return Ok(Outcome::NotShown);
            }
            // Somebody you know only from a group writes to you directly.
            let mut contact = contact.clone();
            contact.relationship = Relationship::Request;
            self.db.update_contact(&contact)?;
            self.store_received(&contact.id, &contact, message)?;
            self.event(Event::ContactRequest {
                contact_id: contact.id,
            });
            return Ok(Outcome::Confirm);
        };
        self.on_group_chat(contact, &group, message)
    }

    pub(super) fn store_received(
        &self,
        conversation: &str,
        contact: &Contact,
        message: Received,
    ) -> Result<()> {
        let id = received_id(&contact.id, &message.id);
        if self.db.message(&id)?.is_some() {
            return Err(CoreError::InvalidData("a message ID is used twice"));
        }
        self.db.add_message(
            &Message {
                id: id.clone(),
                wire_id: to_hex(&message.id),
                conversation_id: conversation.to_string(),
                sender_id: contact.id.clone(),
                sender_name: contact.name().to_string(),
                kind: message.kind,
                body: message.body,
                // A wrong clock must not push a message into the future.
                sent_at: message.sent_at_ms.min(self.now()),
                outgoing: false,
                is_read: false,
                status: None,
            },
            &[],
        )?;
        self.message_event(conversation, &id);
        Ok(())
    }

    pub(super) fn hold(&self, contact_id: &str, group: &GroupId, message: &Received) -> Result<()> {
        let stored = encode(&(
            message.id,
            message.sent_at_ms,
            message.kind as u8,
            &message.body,
        ))?;
        self.db.hold_message(
            &message.id,
            group,
            contact_id,
            &stored,
            self.now(),
            self.config.max_held_messages,
        )
    }

    pub(super) fn unhold(bytes: &[u8]) -> Result<Received> {
        let (id, sent_at_ms, kind, body): (MessageId, u64, u8, Vec<u8>) = decode(bytes)?;
        let kind = [MessageKind::Text, MessageKind::Voice, MessageKind::Image]
            .into_iter()
            .find(|known| *known as u8 == kind)
            .ok_or(CoreError::InvalidData("a held message is damaged"))?;
        Ok(Received {
            id,
            sent_at_ms,
            kind,
            body,
        })
    }

    fn on_broadcast(&self, body: &[u8], signature: &[u8]) -> Result<()> {
        let (broadcast, key) = Broadcast::verify(body, signature)?;
        let sender = device_id(&key);
        if broadcast.text.len() > self.config.max_text_bytes || broadcast.text.trim().is_empty() {
            return Err(CoreError::InvalidData("a broadcast is empty or too long"));
        }
        // Public messages have no session, so anybody can put an old one into a
        // new packet. "The road is safe" must not come back a week later.
        let now = self.now();
        let skew = self.config.clock_skew_secs * MILLIS_PER_SECOND;
        let lifetime = (self.config.packet_ttl_secs + SECONDS_PER_HOUR) * MILLIS_PER_SECOND;
        let sent_at = broadcast.sent_at_ms;
        if sent_at.saturating_add(lifetime + skew) < now || sent_at > now + skew {
            return Err(CoreError::InvalidData("a broadcast is not current"));
        }
        let id = received_id(&sender, &broadcast.id);
        if sender == self.my_id || !self.db.first_time_seen(&id, false, now)? {
            return Ok(());
        }
        // For a contact, show the name you know, not the name in the message.
        let name = match self.db.contact(&sender)? {
            Some(contact) if contact.relationship == Relationship::Contact => {
                contact.name().to_string()
            }
            _ => clean_name(&broadcast.name),
        };
        self.db.add_message(
            &Message {
                id: id.clone(),
                wire_id: to_hex(&broadcast.id),
                conversation_id: BROADCAST_CONVERSATION.to_string(),
                sender_id: sender,
                sender_name: name,
                kind: MessageKind::Text,
                body: broadcast.text.into_bytes(),
                sent_at: sent_at.min(now),
                outgoing: false,
                is_read: false,
                status: None,
            },
            &[],
        )?;
        self.db
            .keep_newest(BROADCAST_CONVERSATION, self.config.max_broadcast_messages)?;
        self.message_event(BROADCAST_CONVERSATION, &id);
        Ok(())
    }
}
