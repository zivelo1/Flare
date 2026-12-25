//! Sending messages and reading conversations.

use super::{Event, Node};
use crate::config::MILLIS_PER_SECOND;
use crate::crypto::identity::{from_hex, to_hex};
use crate::error::{CoreError, Result};
use crate::protocol::content::{
    decode, encode, new_id, Body, Broadcast, Content, GroupId, MediaKind, MessageId, SessionMessage,
};
use crate::storage::database::{
    Contact, Message, MessageKind, NewOutboxRow, OutboxKind, OutboxRow, Relationship, Status,
    BROADCAST_CONVERSATION,
};
use crate::transport::compression::compress_payload;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationKind {
    Direct,
    Group,
    Broadcast,
}

/// How long to try.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Send {
    /// In one packet, which lives for `Config::packet_ttl_secs`.
    Once,
    /// In new packets until the other phone confirms it.
    UntilConfirmed,
}

#[derive(Debug, Clone)]
pub struct Conversation {
    pub id: String,
    pub kind: ConversationKind,
    pub title: String,
    pub verified: bool,
    /// False while the two phones have not exchanged keys yet.
    pub ready: bool,
    pub unread: u32,
    pub last: Option<Message>,
}

impl Node {
    pub fn send_text(&mut self, conversation: &str, text: &str) -> Result<Message> {
        if text.trim().is_empty() {
            return Err(CoreError::Rejected("the message is empty"));
        }
        if text.len() > self.config.max_text_bytes {
            return Err(CoreError::Rejected("the message is too long"));
        }
        if conversation == BROADCAST_CONVERSATION {
            return self.send_broadcast(text);
        }
        self.send(conversation, MessageKind::Text, text.as_bytes())
    }

    pub fn send_media(
        &mut self,
        conversation: &str,
        kind: MediaKind,
        data: &[u8],
    ) -> Result<Message> {
        if data.is_empty() || data.len() > self.config.max_media_bytes {
            return Err(CoreError::Rejected("the file is empty or too large"));
        }
        let kind = match kind {
            MediaKind::Voice => MessageKind::Voice,
            MediaKind::Image => MessageKind::Image,
        };
        self.send(conversation, kind, data)
    }

    fn send(&mut self, conversation: &str, kind: MessageKind, body: &[u8]) -> Result<Message> {
        let wire_id = new_id();
        let id = to_hex(&wire_id);
        self.atomic(|| {
            let receivers = self.receivers(conversation)?;
            let message = self.outgoing(&id, conversation, kind, body, None)?;
            let group = match self.db.group(conversation)? {
                Some(group) => Some(from_hex(&group.id)?),
                None => None,
            };
            let body = content_of(&message, group)?;
            self.db.add_message(&message, &receivers)?;
            for receiver in &receivers {
                self.queue(receiver, wire_id, &body, Send::UntilConfirmed, None)?;
                self.open_session(receiver)?;
            }
            Ok(())
        })?;
        self.flush()?;
        self.message(&id)
    }

    fn receivers(&self, conversation: &str) -> Result<Vec<String>> {
        if let Some(group) = self.db.group(conversation)? {
            if !group.active {
                return Err(CoreError::Rejected("you are not in this group any more"));
            }
            let members = self.db.group_members(conversation)?;
            return Ok(members
                .into_iter()
                .map(|(id, _)| id)
                .filter(|id| *id != self.my_id)
                .collect());
        }
        match self.contact(conversation)?.relationship {
            Relationship::Contact => Ok(vec![conversation.to_string()]),
            _ => Err(CoreError::Rejected("accept the contact request first")),
        }
    }

    fn outgoing(
        &self,
        id: &str,
        conversation: &str,
        kind: MessageKind,
        body: &[u8],
        status: Option<Status>,
    ) -> Result<Message> {
        Ok(Message {
            id: id.to_string(),
            wire_id: id.to_string(),
            conversation_id: conversation.to_string(),
            sender_id: self.my_id.clone(),
            sender_name: self.name()?,
            kind,
            body: body.to_vec(),
            sent_at: self.now(),
            outgoing: true,
            is_read: true,
            status,
        })
    }

    fn send_broadcast(&mut self, text: &str) -> Result<Message> {
        let id = new_id();
        let now = self.now();
        let broadcast = Broadcast {
            id,
            identity_key: self.me.identity_key().serialize().to_vec(),
            name: self.name()?,
            text: text.to_string(),
            sent_at_ms: now,
        };
        let payload = encode(&broadcast.sign(&self.me)?)?;
        self.atomic(|| {
            let message = self.outgoing(
                &to_hex(&id),
                BROADCAST_CONVERSATION,
                MessageKind::Text,
                text.as_bytes(),
                Some(Status::Waiting),
            )?;
            self.db.add_message(&message, &[])?;
            self.queue_public(&id, &payload)
        })?;
        self.flush()?;
        self.message(&to_hex(&id))
    }

    /// Public packets are sent once: they live as long as one packet.
    pub(super) fn queue_public(&self, id: &MessageId, payload: &[u8]) -> Result<()> {
        let now = self.now();
        self.db.add_outbox(&NewOutboxRow {
            contact_id: None,
            message_id: id,
            kind: OutboxKind::Public,
            payload,
            about: None,
            repeat: false,
            created_at: now,
            expires_at: now + self.config.message_lifetime_secs * MILLIS_PER_SECOND,
        })
    }

    /// Puts a message for one contact into the outbox. It is encrypted when it
    /// goes into a packet, and again for each new packet: Signal keeps the keys
    /// for late messages only for a while.
    ///
    /// `about`: see [`NewOutboxRow::about`].
    pub(super) fn queue(
        &self,
        contact_id: &str,
        id: MessageId,
        body: &Body,
        send: Send,
        about: Option<&str>,
    ) -> Result<()> {
        let now = self.now();
        self.db.add_outbox(&NewOutboxRow {
            contact_id: Some(contact_id),
            message_id: &id,
            kind: OutboxKind::Session,
            payload: &encode(body)?,
            about,
            repeat: send == Send::UntilConfirmed,
            created_at: now,
            expires_at: now + self.config.message_lifetime_secs * MILLIS_PER_SECOND,
        })
    }

    pub(super) fn encrypt(&self, contact: &Contact, row: &OutboxRow) -> Result<Vec<u8>> {
        let id = from_hex(&row.message_id)?;
        let content = Content {
            id,
            sent_at_ms: row.created_at,
            seal_key: contact.inbound_key,
            body: decode(&row.payload)?,
        };
        // Compress first: encrypted data cannot be compressed.
        let plain = compress_payload(&encode(&content)?);
        let (ciphertext, starts_session) =
            self.sessions().encrypt(&contact.id, &plain, self.now())?;
        encode(&SessionMessage {
            id,
            starts_session,
            ciphertext,
        })
    }

    /// Tells the sender that a message arrived, if no receipt is on its way.
    pub(super) fn confirm(&self, contact_id: &str, id: &MessageId) -> Result<()> {
        let about = to_hex(id);
        if self.db.has_outbox_about(contact_id, &about)? {
            return Ok(());
        }
        let receipt = Body::Receipt {
            read: false,
            ids: vec![*id],
        };
        self.queue(contact_id, new_id(), &receipt, Send::Once, Some(&about))
    }

    // ── Reading ─────────────────────────────────────────────────────

    pub fn message(&self, id: &str) -> Result<Message> {
        self.db
            .message(id)?
            .ok_or(CoreError::Rejected("this message does not exist"))
    }

    /// Without the content of photos and sounds. `message` has it.
    pub fn messages(&self, conversation: &str) -> Result<Vec<Message>> {
        self.db.messages(conversation)
    }

    /// `tell_senders` sends read receipts. The user decides this in the settings.
    pub fn mark_read(&mut self, conversation: &str, tell_senders: bool) -> Result<()> {
        let is_broadcast = conversation == BROADCAST_CONVERSATION;
        self.atomic(|| {
            let mut by_sender = std::collections::BTreeMap::<String, Vec<MessageId>>::new();
            for (wire_id, sender) in self.db.mark_read(conversation)? {
                by_sender
                    .entry(sender)
                    .or_default()
                    .push(from_hex(&wire_id)?);
            }
            if !tell_senders || is_broadcast {
                return Ok(());
            }
            for (sender, ids) in by_sender {
                let can_answer = self
                    .db
                    .contact(&sender)?
                    .is_some_and(|c| c.has_session && c.relationship != Relationship::Request);
                if can_answer {
                    for part in ids.chunks(self.config.max_receipt_ids) {
                        let receipt = Body::Receipt {
                            read: true,
                            ids: part.to_vec(),
                        };
                        self.queue(&sender, new_id(), &receipt, Send::Once, None)?;
                    }
                }
            }
            Ok(())
        })?;
        self.flush()
    }

    /// All conversations, the newest first.
    pub fn conversations(&self) -> Result<Vec<Conversation>> {
        let mut list = Vec::new();
        for contact in self.contacts()? {
            list.push(Conversation {
                kind: ConversationKind::Direct,
                title: contact.name().to_string(),
                verified: contact.verified,
                ready: contact.has_session,
                unread: self.db.unread_count(&contact.id)?,
                last: self.db.last_message(&contact.id)?,
                id: contact.id,
            });
        }
        for group in self.db.groups()? {
            list.push(Conversation {
                kind: ConversationKind::Group,
                title: group.name,
                verified: false,
                ready: group.active,
                unread: self.db.unread_count(&group.id)?,
                last: self.db.last_message(&group.id)?,
                id: group.id,
            });
        }
        if let Some(last) = self.db.last_message(BROADCAST_CONVERSATION)? {
            list.push(Conversation {
                id: BROADCAST_CONVERSATION.to_string(),
                kind: ConversationKind::Broadcast,
                title: String::new(),
                verified: false,
                ready: true,
                unread: self.db.unread_count(BROADCAST_CONVERSATION)?,
                last: Some(last),
            });
        }
        list.sort_by_key(|c| std::cmp::Reverse(c.last.as_ref().map_or(0, |m| m.sent_at)));
        Ok(list)
    }

    pub fn delete_conversation(&mut self, conversation: &str) -> Result<()> {
        self.atomic(|| {
            self.retire(self.db.delete_conversation(conversation)?);
            Ok(())
        })?;
        self.flush()
    }

    pub(super) fn message_event(&self, conversation: &str, message: &str) {
        self.event(Event::MessageReceived {
            conversation_id: conversation.to_string(),
            message_id: message.to_string(),
        });
    }
}

fn content_of(message: &Message, group: Option<GroupId>) -> Result<Body> {
    let data = message.body.clone();
    let kind = match message.kind {
        MessageKind::Text => {
            let text = String::from_utf8(data)
                .map_err(|_| CoreError::InvalidData("the text is not UTF-8"))?;
            return Ok(Body::Text { group, text });
        }
        MessageKind::Voice => MediaKind::Voice,
        MessageKind::Image => MediaKind::Image,
    };
    Ok(Body::Media { group, kind, data })
}
