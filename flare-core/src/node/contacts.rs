//! Adding people, answering requests, and starting encrypted sessions.

use libsignal_protocol::{
    GenericSignedPreKey, IdentityKey, KyberPreKeyRecord, SignedPreKeyRecord, Timestamp,
};

use super::messages::Send;
use super::{Event, Node};
use crate::config::MILLIS_PER_SECOND;
use crate::crypto::identity::{device_id, parse_key, safety_number};
use crate::crypto::random;
use crate::error::{CoreError, Result};
use crate::protocol::content::{clean_name, new_id, Body, Hello, OneTimeKeys, Token};
use crate::protocol::invite::Invite;
use crate::storage::database::{Contact, Dismissal, NewOutboxRow, OutboxKind, Relationship};

impl Node {
    /// Adds a person from a QR code or a link. `in_person` means that you
    /// scanned the code from the person's own phone.
    pub fn add_contact(&mut self, link: &str, in_person: bool) -> Result<Contact> {
        let invite = Invite::from_link(link)?;
        let id = self.atomic(|| self.add_invited(&invite, in_person))?;
        self.flush()?;
        self.contact(&id)
    }

    pub(super) fn add_invited(&self, invite: &Invite, in_person: bool) -> Result<String> {
        let key = invite.key()?;
        let id = device_id(&key);
        if id == self.my_id {
            return Err(CoreError::Rejected("this is your own invite"));
        }
        let mut contact = match self.db.contact(&id)? {
            Some(contact) => contact,
            None => self.new_contact(&key, &invite.name, Relationship::Contact)?,
        };
        contact.relationship = Relationship::Contact;
        contact.verified |= in_person;
        contact.invite_token = Some(invite.token);
        self.db.update_contact(&contact)?;
        self.db.forget_dismissed(&id)?;
        // Also if a session exists: the other phone may have lost it, and the
        // user scans the code again because nothing arrives.
        self.say_hello(contact)?;
        Ok(id)
    }

    pub(super) fn new_contact(
        &self,
        key: &IdentityKey,
        name: &str,
        relationship: Relationship,
    ) -> Result<Contact> {
        let contact = Contact {
            id: device_id(key),
            identity_key: key.serialize().to_vec(),
            profile_name: clean_name(name),
            alias: None,
            relationship,
            verified: false,
            created_at: self.now(),
            first_key: random(),
            inbound_key: random(),
            old_inbound_key: None,
            inbound_used_at: 0,
            outbound_key: None,
            invite_token: None,
            waiting_hello: None,
            last_hello_at: 0,
            last_message_at: 0,
            has_session: false,
        };
        self.db.add_contact(&contact)?;
        self.keys_changed.set(true);
        Ok(contact)
    }

    /// Accepted contacts, in the order they were added.
    pub fn contacts(&self) -> Result<Vec<Contact>> {
        self.contacts_with(Relationship::Contact)
    }

    pub fn contact_requests(&self) -> Result<Vec<Contact>> {
        self.contacts_with(Relationship::Request)
    }

    fn contacts_with(&self, relationship: Relationship) -> Result<Vec<Contact>> {
        let mut contacts = self.db.contacts()?;
        contacts.retain(|c| c.relationship == relationship);
        Ok(contacts)
    }

    pub fn contact(&self, id: &str) -> Result<Contact> {
        self.db
            .contact(id)?
            .ok_or(CoreError::Rejected("this contact does not exist"))
    }

    pub fn accept_request(&mut self, id: &str) -> Result<()> {
        self.atomic(|| {
            let mut contact = self.contact(id)?;
            contact.relationship = Relationship::Contact;
            self.db.update_contact(&contact)?;
            self.db.forget_dismissed(id)?;
            self.open_session(id)
        })?;
        self.flush()
    }

    pub fn decline_request(&mut self, id: &str) -> Result<()> {
        if self.contact(id)?.relationship != Relationship::Request {
            return Err(CoreError::Rejected("this person is not a request"));
        }
        self.delete_contact(id)
    }

    /// Gives a contact your own name for them. An empty name removes it.
    pub fn rename_contact(&mut self, id: &str, alias: &str) -> Result<()> {
        let mut contact = self.contact(id)?;
        contact.alias = Some(clean_name(alias)).filter(|name| !name.is_empty());
        self.db.update_contact(&contact)
    }

    pub fn set_verified(&mut self, id: &str, verified: bool) -> Result<()> {
        let mut contact = self.contact(id)?;
        contact.verified = verified;
        self.db.update_contact(&contact)
    }

    /// Both people see the same number. If it differs, somebody is in between.
    pub fn safety_number(&self, id: &str) -> Result<String> {
        let theirs = parse_key(&self.contact(id)?.identity_key)?;
        safety_number(self.me.identity_key(), &theirs)
    }

    /// Deletes the person, the conversation and all keys. What this person sent
    /// before now does not bring them back.
    pub fn delete_contact(&mut self, id: &str) -> Result<()> {
        self.atomic(|| {
            let contact = self.contact(id)?;
            self.db.dismiss(id, self.now(), contact.last_hello_at)?;
            self.remove_contact(contact)
        })?;
        self.flush()
    }

    /// A person from one of your groups is not deleted: the group still needs
    /// their keys. They only leave your contacts and requests.
    fn remove_contact(&self, mut contact: Contact) -> Result<()> {
        if !self.db.shares_group(&contact.id)? {
            self.retire(self.db.delete_contact(&contact.id)?);
            self.keys_changed.set(true);
            return Ok(());
        }
        contact.relationship = Relationship::GroupPeer;
        contact.alias = None;
        contact.verified = false;
        contact.invite_token = None;
        contact.waiting_hello = None;
        self.db.update_contact(&contact)?;
        self.retire(self.db.delete_conversation(&contact.id)?);
        Ok(())
    }

    // ── Sessions ────────────────────────────────────────────────────

    /// Makes sure that a session exists or is on its way.
    pub(super) fn open_session(&self, id: &str) -> Result<()> {
        let contact = self.contact(id)?;
        let is_open = contact.has_session && contact.waiting_hello.is_none();
        if is_open || self.db.has_outbox(id, OutboxKind::Hello)? {
            return Ok(());
        }
        self.say_hello(contact)
    }

    /// The session cannot be used any more. Starts a new one, and encrypts for
    /// it what has not arrived.
    pub(super) fn restart_session(&self, id: &str) -> Result<()> {
        self.db.delete_session(id)?;
        self.retire(self.db.encrypt_again(id)?);
        self.open_session(id)
    }

    /// The other phone deletes the keys of its hello after two message
    /// lifetimes. If it did not answer by then, it never got the session.
    pub(super) fn restart_unanswered_sessions(&self, now: u64) -> Result<()> {
        let keys_live = 2 * self.config.message_lifetime_secs - self.config.packet_ttl_secs;
        for contact in self.db.contacts()? {
            let is_answered = contact.last_message_at >= contact.last_hello_at;
            let keys_end = contact
                .last_hello_at
                .saturating_add(keys_live * MILLIS_PER_SECOND);
            if contact.has_session && !is_answered && keys_end < now {
                self.restart_session(&contact.id)?;
            }
        }
        Ok(())
    }

    /// Answers a hello that waits, or sends a new one.
    fn say_hello(&self, mut contact: Contact) -> Result<()> {
        if let Some(bytes) = contact.waiting_hello.take() {
            let (hello, key) = Hello::verify(&bytes, self.me.identity_key())?;
            return self.answer_hello(contact, &hello, key);
        }
        self.retire(self.db.clear_outbox(&contact.id, OutboxKind::Hello)?);
        contact.first_key = random();
        self.db.update_contact(&contact)?;
        self.keys_changed.set(true);
        self.queue_hello(&contact)
    }

    fn queue_hello(&self, contact: &Contact) -> Result<()> {
        let now = self.now();
        let keys = OneTimeKeys::generate(&self.me)?;
        let key_id = u32::from_be_bytes(random());
        let made = Timestamp::from_epoch_millis(now);
        let signed =
            SignedPreKeyRecord::new(key_id.into(), made, &keys.signed, &keys.signed_signature);
        let kyber = KyberPreKeyRecord::new(key_id.into(), made, &keys.kyber, &keys.kyber_signature);
        self.db.save_one_time_keys(
            key_id,
            &contact.id,
            &signed.serialize()?,
            &kyber.serialize()?,
            now,
        )?;
        let hello = Hello {
            identity_key: self.me.identity_key().serialize().to_vec(),
            name: self.name()?,
            registration_id: self.registration_id,
            pre_key_id: key_id,
            signed_pre_key: keys.signed.public_key.serialize().to_vec(),
            signed_pre_key_signature: keys.signed_signature,
            kyber_pre_key: keys.kyber.public_key.serialize().to_vec(),
            kyber_pre_key_signature: keys.kyber_signature,
            seal_key: contact.first_key,
            token: contact.invite_token,
            created_at_ms: now,
        };
        let to = parse_key(&contact.identity_key)?;
        self.db.add_outbox(&NewOutboxRow {
            contact_id: Some(&contact.id),
            message_id: &new_id(),
            kind: OutboxKind::Hello,
            payload: &hello.sign(&self.me, &to)?,
            about: None,
            repeat: true,
            created_at: now,
            expires_at: now + self.config.message_lifetime_secs * MILLIS_PER_SECOND,
        })
    }

    pub(super) fn on_hello(&self, bytes: &[u8]) -> Result<()> {
        let (hello, key) = Hello::verify(bytes, self.me.identity_key())?;
        let id = device_id(&key);
        let now = self.now();
        let skew = self.config.clock_skew_secs * MILLIS_PER_SECOND;
        let lifetime = self.config.message_lifetime_secs * MILLIS_PER_SECOND;
        // The time comes from another phone and can be any number.
        let too_old = hello.created_at_ms.saturating_add(lifetime + skew) < now;
        if id == self.my_id || too_old || hello.created_at_ms > now + skew {
            return Err(CoreError::InvalidData("a hello is not current"));
        }

        let known = self.db.contact(&id)?;
        if let Some(contact) = &known {
            // An old hello must not reset a working session.
            if hello.created_at_ms <= contact.last_hello_at.max(contact.last_message_at) {
                return Ok(());
            }
        }
        let accepted = match &known {
            Some(contact) => contact.relationship == Relationship::Contact,
            None => false,
        };
        let from_group = self.db.shares_group(&id)?;
        // You deleted or declined this person. What they sent before does not
        // bring them back, but a code that you showed them after it does.
        let dismissal = self.db.dismissal(&id)?;
        let invited = match hello.token {
            Some(token) => self.is_valid_token(&token, now, dismissal)?,
            None => false,
        };
        let is_dismissed = dismissal.is_some_and(|d| d.is_after(hello.created_at_ms));
        if is_dismissed && !invited && !from_group {
            return Ok(());
        }
        let searched = hello
            .token
            .filter(|_| !is_dismissed)
            .and_then(|token| self.search_with_token(&token));

        let mut contact = match known {
            Some(contact) => contact,
            None => self.new_contact(&key, &hello.name, Relationship::Request)?,
        };
        if accepted || invited || searched.is_some() {
            contact.relationship = Relationship::Contact;
        } else if from_group {
            contact.relationship = Relationship::GroupPeer;
        } else {
            contact.relationship = Relationship::Request;
            contact.waiting_hello = Some(bytes.to_vec());
            contact.last_hello_at = hello.created_at_ms;
            self.db.update_contact(&contact)?;
            self.drop_oldest_requests()?;
            self.event(Event::ContactRequest { contact_id: id });
            return Ok(());
        }
        self.answer_hello(contact, &hello, key)?;
        if let Some(search) = searched {
            self.finish_search(&search, Some(&id))?;
        }
        Ok(())
    }

    fn is_valid_token(
        &self,
        token: &Token,
        now: u64,
        dismissal: Option<Dismissal>,
    ) -> Result<bool> {
        let oldest = dismissal.map_or(0, |d| d.at);
        Ok(self
            .invite_tokens(now)?
            .iter()
            .any(|(valid, end)| valid == token && self.token_made_at(*end) >= oldest))
    }

    fn drop_oldest_requests(&self) -> Result<()> {
        let requests = self.contacts_with(Relationship::Request)?;
        let too_many = requests
            .len()
            .saturating_sub(self.config.max_contact_requests);
        for request in requests.into_iter().take(too_many) {
            self.remove_contact(request)?;
        }
        Ok(())
    }

    /// Starts a session with the keys from a hello and sends the first message.
    pub(super) fn answer_hello(
        &self,
        mut contact: Contact,
        hello: &Hello,
        key: IdentityKey,
    ) -> Result<()> {
        let id = contact.id.clone();
        // A new hello means that the other phone has no session any more. What
        // we encrypted for the old session must be encrypted again.
        self.retire(self.db.encrypt_again(&id)?);
        // Our own hello is not needed: the first message does its work.
        self.retire(self.db.clear_outbox(&id, OutboxKind::Hello)?);

        contact.waiting_hello = None;
        contact.last_hello_at = hello.created_at_ms;
        contact.outbound_key = Some(hello.seal_key);
        contact.profile_name = clean_name(&hello.name);
        self.db.update_contact(&contact)?;

        self.sessions().start(&id, hello, key, self.now())?;
        let welcome = Body::Welcome { name: self.name()? };
        self.queue(&id, new_id(), &welcome, Send::UntilConfirmed, None)?;
        self.session_ready(&id)
    }

    /// The messages that waited for this session go out with the next `flush`.
    pub(super) fn session_ready(&self, id: &str) -> Result<()> {
        self.send_my_groups_to(id)?;
        self.event(Event::ContactReady {
            contact_id: id.to_string(),
        });
        Ok(())
    }
}
