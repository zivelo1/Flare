//! The encrypted database.
//!
//! The key is 32 random bytes. The apps create it once and keep it in the
//! phone's protected storage (Android Keystore, iOS Keychain).
//!
//! All times are milliseconds since 1970.

use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};

use crate::crypto::identity::to_hex;
use crate::crypto::seal::{PacketId, PairKey};
use crate::error::{CoreError, Result};
use crate::protocol::content::{GroupId, MessageId};

pub const KEY_BYTES: usize = 32;
const SCHEMA_VERSION: i64 = 2;
/// The conversation that shows public messages.
pub const BROADCAST_CONVERSATION: &str = "broadcast";

const SCHEMA: &str = "
CREATE TABLE settings (name TEXT PRIMARY KEY, value BLOB NOT NULL) WITHOUT ROWID;

CREATE TABLE contacts (
    id TEXT PRIMARY KEY,
    identity_key BLOB NOT NULL UNIQUE,
    profile_name TEXT NOT NULL,
    alias TEXT,
    relationship INTEGER NOT NULL,
    verified INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    first_key BLOB NOT NULL,
    inbound_key BLOB NOT NULL,
    old_inbound_key BLOB,
    inbound_used_at INTEGER NOT NULL DEFAULT 0,
    outbound_key BLOB,
    invite_token BLOB,
    waiting_hello BLOB,
    last_hello_at INTEGER NOT NULL DEFAULT 0,
    last_message_at INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE sessions (
    contact_id TEXT PRIMARY KEY REFERENCES contacts(id) ON DELETE CASCADE,
    record BLOB NOT NULL
);
CREATE TABLE one_time_keys (
    id INTEGER PRIMARY KEY,
    contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    signed_record BLOB NOT NULL,
    kyber_record BLOB NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE TABLE dismissed (
    contact_id TEXT PRIMARY KEY,
    at INTEGER NOT NULL,
    last_hello_at INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE messages (
    id TEXT PRIMARY KEY,
    wire_id TEXT NOT NULL,
    conversation_id TEXT NOT NULL,
    sender_id TEXT NOT NULL,
    sender_name TEXT NOT NULL,
    kind INTEGER NOT NULL,
    body BLOB NOT NULL,
    sent_at INTEGER NOT NULL,
    outgoing INTEGER NOT NULL,
    is_read INTEGER NOT NULL,
    status INTEGER
);
CREATE INDEX messages_by_conversation ON messages(conversation_id, sent_at);
CREATE TABLE deliveries (
    message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    contact_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    status INTEGER NOT NULL,
    PRIMARY KEY (message_id, contact_id)
) WITHOUT ROWID;
CREATE INDEX deliveries_by_contact ON deliveries(contact_id, status);
CREATE TABLE seen_messages (
    id TEXT PRIMARY KEY,
    seen_at INTEGER NOT NULL,
    confirm INTEGER NOT NULL
) WITHOUT ROWID;

CREATE TABLE outbox (
    id INTEGER PRIMARY KEY,
    contact_id TEXT REFERENCES contacts(id) ON DELETE CASCADE,
    message_id TEXT NOT NULL,
    kind INTEGER NOT NULL,
    payload BLOB NOT NULL,
    about TEXT,
    repeat INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    packet BLOB,
    packet_id BLOB,
    packet_expires_at INTEGER NOT NULL DEFAULT 0,
    overtaken INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX outbox_by_packet ON outbox(packet_id);
CREATE INDEX outbox_by_contact ON outbox(contact_id, kind);

CREATE TABLE groups (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    admin_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    active INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
CREATE TABLE group_members (
    group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    member_id TEXT NOT NULL,
    name TEXT NOT NULL,
    PRIMARY KEY (group_id, member_id)
) WITHOUT ROWID;
CREATE TABLE held_messages (
    sender_id TEXT NOT NULL REFERENCES contacts(id) ON DELETE CASCADE,
    message_id TEXT NOT NULL,
    group_id TEXT NOT NULL,
    content BLOB NOT NULL,
    held_at INTEGER NOT NULL,
    PRIMARY KEY (sender_id, message_id)
);

CREATE TABLE searches (id BLOB PRIMARY KEY, state BLOB NOT NULL);
";

/// How a person came into the contact list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Relationship {
    /// Wants to talk to you. You have not answered yet.
    Request = 0,
    /// You added or accepted this person.
    Contact = 1,
    /// Known only because you are in the same group.
    GroupPeer = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Status {
    /// Waits for the other phone's keys, or for a phone nearby.
    Waiting = 0,
    /// At least one other phone carries the message.
    Sent = 1,
    Delivered = 2,
    Read = 3,
    /// Not confirmed within the message lifetime.
    Failed = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MessageKind {
    Text = 0,
    Voice = 1,
    Image = 2,
}

/// What an outbox row holds, and so how it is sealed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum OutboxKind {
    Hello = 0,
    Session = 1,
    Public = 2,
}

macro_rules! from_number {
    ($type:ident, $($variant:ident),+) => {
        impl rusqlite::types::FromSql for $type {
            fn column_result(
                value: rusqlite::types::ValueRef<'_>,
            ) -> rusqlite::types::FromSqlResult<Self> {
                let number = value.as_i64()?;
                $(if number == $type::$variant as i64 { return Ok($type::$variant); })+
                Err(rusqlite::types::FromSqlError::OutOfRange(number))
            }
        }
        impl rusqlite::ToSql for $type {
            fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
                Ok((*self as u8).into())
            }
        }
    };
}
from_number!(Relationship, Request, Contact, GroupPeer);
from_number!(Status, Waiting, Sent, Delivered, Read, Failed);
from_number!(MessageKind, Text, Voice, Image);
from_number!(OutboxKind, Hello, Session, Public);

#[derive(Debug, Clone)]
pub struct Contact {
    pub id: String,
    pub identity_key: Vec<u8>,
    /// The name the person chose.
    pub profile_name: String,
    /// The name you gave this person.
    pub alias: Option<String>,
    pub relationship: Relationship,
    pub verified: bool,
    pub created_at: u64,
    /// Key in our hello. Protected by X25519 only, so it is replaced by
    /// `inbound_key` as soon as a session exists.
    pub first_key: PairKey,
    /// Key we give this person inside the session, to seal packets to us.
    pub inbound_key: PairKey,
    /// The key before `inbound_key`. Packets on their way still use it.
    pub old_inbound_key: Option<PairKey>,
    /// When this person first used `inbound_key`, or 0.
    pub inbound_used_at: u64,
    /// Key this person gave us, to seal packets to them.
    pub outbound_key: Option<PairKey>,
    /// Token from this person's invite. We show it in our hello.
    pub invite_token: Option<[u8; 16]>,
    /// A hello we have not answered, because it is a request.
    pub waiting_hello: Option<Vec<u8>>,
    /// Time of the newest hello we used, by the sender's clock.
    pub last_hello_at: u64,
    /// Time of the newest session message, by the sender's clock.
    pub last_message_at: u64,
    pub has_session: bool,
}

impl Contact {
    pub fn name(&self) -> &str {
        self.alias.as_deref().unwrap_or(&self.profile_name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Unique on this phone.
    pub id: String,
    /// The ID the sender chose. Another person could choose the same one, so it
    /// is used only together with the sender.
    pub wire_id: String,
    pub conversation_id: String,
    pub sender_id: String,
    pub sender_name: String,
    pub kind: MessageKind,
    pub body: Vec<u8>,
    pub sent_at: u64,
    pub outgoing: bool,
    pub is_read: bool,
    /// The lowest status of all receivers. `None` for received messages.
    pub status: Option<Status>,
}

#[derive(Debug, Clone)]
pub struct OutboxRow {
    pub id: i64,
    pub contact_id: Option<String>,
    pub message_id: String,
    pub kind: OutboxKind,
    /// For a session message: the content, not encrypted yet.
    pub payload: Vec<u8>,
    /// See [`NewOutboxRow::about`].
    pub about: Option<String>,
    /// Send again in a new packet when the old packet expires.
    pub repeat: bool,
    pub created_at: u64,
    pub expires_at: u64,
    pub packet: Option<Vec<u8>>,
    pub packet_expires_at: u64,
}

#[derive(Debug, Clone)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub admin_id: String,
    pub revision: u32,
    /// False after you leave or are removed.
    pub active: bool,
    pub created_at: u64,
}

/// The user deleted or declined a person.
#[derive(Debug, Clone, Copy)]
pub struct Dismissal {
    pub at: u64,
    pub last_hello_at: u64,
}

impl Dismissal {
    /// True for a time (by the other person's clock) before the decision.
    pub fn is_after(&self, sent_at: u64) -> bool {
        sent_at <= self.at.max(self.last_hello_at)
    }
}

/// Something to send.
pub struct NewOutboxRow<'a> {
    /// Nobody: a public packet.
    pub contact_id: Option<&'a str>,
    pub message_id: &'a MessageId,
    pub kind: OutboxKind,
    pub payload: &'a [u8],
    /// The message that a receipt confirms, or the group of a member list.
    pub about: Option<&'a str>,
    pub repeat: bool,
    pub created_at: u64,
    pub expires_at: u64,
}

pub struct Database {
    connection: Connection,
}

const CONTACT_COLUMNS: &str = "c.id, c.identity_key, c.profile_name, c.alias, c.relationship,
    c.verified, c.created_at, c.first_key, c.inbound_key, c.outbound_key, c.invite_token,
    c.waiting_hello, c.last_hello_at, c.last_message_at, c.old_inbound_key, c.inbound_used_at,
    EXISTS(SELECT 1 FROM sessions s WHERE s.contact_id = c.id)";

fn read_contact(row: &Row) -> rusqlite::Result<Contact> {
    Ok(Contact {
        id: row.get(0)?,
        identity_key: row.get(1)?,
        profile_name: row.get(2)?,
        alias: row.get(3)?,
        relationship: row.get(4)?,
        verified: row.get(5)?,
        created_at: row.get(6)?,
        first_key: row.get(7)?,
        inbound_key: row.get(8)?,
        outbound_key: row.get(9)?,
        invite_token: row.get(10)?,
        waiting_hello: row.get(11)?,
        last_hello_at: row.get(12)?,
        last_message_at: row.get(13)?,
        old_inbound_key: row.get(14)?,
        inbound_used_at: row.get(15)?,
        has_session: row.get(16)?,
    })
}

// The numbers are the ones of `Status` and `MessageKind`. One failed receiver
// makes the whole message "failed", so that the user sees it.
const MESSAGE_COLUMNS: &str =
    "m.id, m.wire_id, m.conversation_id, m.sender_id, m.sender_name, m.kind,
    m.body, m.sent_at, m.outgoing, m.is_read,
    IFNULL((SELECT CASE MAX(d.status = 4) WHEN 1 THEN 4 ELSE MIN(d.status) END
       FROM deliveries d WHERE d.message_id = m.id), m.status)";
/// Lists hold no photos and sounds: those of a long chat need too much memory.
const LISTED_COLUMNS: &str =
    "m.id, m.wire_id, m.conversation_id, m.sender_id, m.sender_name, m.kind,
    CASE m.kind WHEN 0 THEN m.body ELSE x'' END, m.sent_at, m.outgoing, m.is_read,
    IFNULL((SELECT CASE MAX(d.status = 4) WHEN 1 THEN 4 ELSE MIN(d.status) END
       FROM deliveries d WHERE d.message_id = m.id), m.status)";

fn read_message(row: &Row) -> rusqlite::Result<Message> {
    Ok(Message {
        id: row.get(0)?,
        wire_id: row.get(1)?,
        conversation_id: row.get(2)?,
        sender_id: row.get(3)?,
        sender_name: row.get(4)?,
        kind: row.get(5)?,
        body: row.get(6)?,
        sent_at: row.get(7)?,
        outgoing: row.get(8)?,
        is_read: row.get(9)?,
        status: row.get(10)?,
    })
}

const OUTBOX_COLUMNS: &str = "id, contact_id, message_id, kind, payload, repeat, created_at,
    expires_at, packet, packet_expires_at, about";

fn read_outbox(row: &Row) -> rusqlite::Result<OutboxRow> {
    Ok(OutboxRow {
        id: row.get(0)?,
        contact_id: row.get(1)?,
        message_id: row.get(2)?,
        kind: row.get(3)?,
        payload: row.get(4)?,
        repeat: row.get(5)?,
        created_at: row.get(6)?,
        expires_at: row.get(7)?,
        packet: row.get(8)?,
        packet_expires_at: row.get(9)?,
        about: row.get(10)?,
    })
}

fn read_group(row: &Row) -> rusqlite::Result<Group> {
    Ok(Group {
        id: row.get(0)?,
        name: row.get(1)?,
        admin_id: row.get(2)?,
        revision: row.get(3)?,
        active: row.get(4)?,
        created_at: row.get(5)?,
    })
}

impl Database {
    /// Opens the database, or creates it. Never deletes or replaces a file that
    /// cannot be opened: that decision belongs to the user.
    pub fn open(path: &str, key: &[u8]) -> Result<Self> {
        Self::prepare(Connection::open(path)?, key)
    }

    pub fn open_in_memory(key: &[u8]) -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?, key)
    }

    fn prepare(connection: Connection, key: &[u8]) -> Result<Self> {
        if key.len() != KEY_BYTES {
            return Err(CoreError::DatabaseLocked("the key has a bad length".into()));
        }
        connection.pragma_update(None, "key", format!("x'{}'", to_hex(key)))?;
        // The first read shows whether the key is right.
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .and_then(|version| {
                connection
                    .query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))
                    .map(|()| version)
            })
            .map_err(|e| CoreError::DatabaseLocked(e.to_string()))?;

        connection.pragma_update(None, "cipher_memory_security", "ON")?;
        // Overwrites deleted data with zeros.
        connection.pragma_update(None, "secure_delete", "ON")?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;

        match version {
            0 => connection.execute_batch(&format!(
                "BEGIN IMMEDIATE; {SCHEMA} PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;"
            ))?,
            SCHEMA_VERSION => {}
            other => {
                return Err(CoreError::DatabaseLocked(format!(
                    "it has format {other}; this app reads format {SCHEMA_VERSION}"
                )))
            }
        }
        Ok(Database { connection })
    }

    /// Runs `work` so that either all of its changes are stored, or none.
    pub fn atomic<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        let transaction =
            rusqlite::Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)?;
        let value = work()?;
        transaction.commit()?;
        Ok(value)
    }

    fn run(&self, sql: &str, values: impl rusqlite::Params) -> Result<usize> {
        Ok(self.connection.prepare_cached(sql)?.execute(values)?)
    }

    fn one<T>(
        &self,
        sql: &str,
        values: impl rusqlite::Params,
        read: impl FnOnce(&Row) -> rusqlite::Result<T>,
    ) -> Result<Option<T>> {
        Ok(self
            .connection
            .prepare_cached(sql)?
            .query_row(values, read)
            .optional()?)
    }

    fn many<T>(
        &self,
        sql: &str,
        values: impl rusqlite::Params,
        read: impl FnMut(&Row) -> rusqlite::Result<T>,
    ) -> Result<Vec<T>> {
        let mut statement = self.connection.prepare_cached(sql)?;
        let rows = statement.query_map(values, read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // ── Settings ────────────────────────────────────────────────────

    pub fn setting(&self, name: &str) -> Result<Option<Vec<u8>>> {
        self.one(
            "SELECT value FROM settings WHERE name = ?1",
            [name],
            |row| row.get(0),
        )
    }

    pub fn save_setting(&self, name: &str, value: &[u8]) -> Result<()> {
        self.run(
            "INSERT INTO settings (name, value) VALUES (?1, ?2)
             ON CONFLICT(name) DO UPDATE SET value = excluded.value",
            params![name, value],
        )?;
        Ok(())
    }

    // ── Contacts ────────────────────────────────────────────────────

    pub fn add_contact(&self, contact: &Contact) -> Result<()> {
        self.run(
            "INSERT INTO contacts (id, identity_key, profile_name, alias, relationship, verified,
                created_at, first_key, inbound_key, outbound_key, invite_token, waiting_hello)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                contact.id,
                contact.identity_key,
                contact.profile_name,
                contact.alias,
                contact.relationship,
                contact.verified,
                contact.created_at,
                contact.first_key,
                contact.inbound_key,
                contact.outbound_key,
                contact.invite_token,
                contact.waiting_hello,
            ],
        )?;
        Ok(())
    }

    /// Stores the changeable parts of a contact. The ID and the identity key
    /// can never change.
    pub fn update_contact(&self, contact: &Contact) -> Result<()> {
        self.run(
            "UPDATE contacts SET profile_name = ?2, alias = ?3, relationship = ?4, verified = ?5,
                outbound_key = ?6, invite_token = ?7, waiting_hello = ?8, last_hello_at = ?9,
                last_message_at = ?10, inbound_key = ?11, old_inbound_key = ?12,
                inbound_used_at = ?13, first_key = ?14
             WHERE id = ?1",
            params![
                contact.id,
                contact.profile_name,
                contact.alias,
                contact.relationship,
                contact.verified,
                contact.outbound_key,
                contact.invite_token,
                contact.waiting_hello,
                contact.last_hello_at,
                contact.last_message_at,
                contact.inbound_key,
                contact.old_inbound_key,
                contact.inbound_used_at,
                contact.first_key,
            ],
        )?;
        Ok(())
    }

    pub fn contact(&self, id: &str) -> Result<Option<Contact>> {
        self.one(
            &format!("SELECT {CONTACT_COLUMNS} FROM contacts c WHERE c.id = ?1"),
            [id],
            read_contact,
        )
    }

    pub fn contacts(&self) -> Result<Vec<Contact>> {
        self.many(
            &format!("SELECT {CONTACT_COLUMNS} FROM contacts c ORDER BY c.created_at, c.id"),
            [],
            read_contact,
        )
    }

    /// Deletes a contact with the session, the keys, the waiting packets and
    /// the direct conversation. Returns the packets.
    pub fn delete_contact(&self, id: &str) -> Result<Vec<PacketId>> {
        let mut packets = self.delete_conversation(id)?;
        packets.extend(self.take_outbox("contact_id = ?1", [id])?);
        self.run("DELETE FROM contacts WHERE id = ?1", [id])?;
        Ok(packets)
    }

    /// Remembers that the user deleted or declined this person now.
    /// `last_hello_at` is the time of their newest hello, by their clock.
    pub fn dismiss(&self, contact_id: &str, now: u64, last_hello_at: u64) -> Result<()> {
        self.run(
            "INSERT OR REPLACE INTO dismissed (contact_id, at, last_hello_at) VALUES (?1, ?2, ?3)",
            params![contact_id, now, last_hello_at],
        )?;
        Ok(())
    }

    pub fn dismissal(&self, contact_id: &str) -> Result<Option<Dismissal>> {
        self.one(
            "SELECT at, last_hello_at FROM dismissed WHERE contact_id = ?1",
            [contact_id],
            |row| {
                Ok(Dismissal {
                    at: row.get(0)?,
                    last_hello_at: row.get(1)?,
                })
            },
        )
    }

    /// When the user last deleted or declined somebody, or 0.
    pub fn last_dismissed_at(&self) -> Result<u64> {
        Ok(self
            .one("SELECT IFNULL(MAX(at), 0) FROM dismissed", [], |row| {
                row.get(0)
            })?
            .unwrap_or(0))
    }

    pub fn forget_dismissed(&self, contact_id: &str) -> Result<()> {
        self.run("DELETE FROM dismissed WHERE contact_id = ?1", [contact_id])?;
        Ok(())
    }

    // ── Sessions and one-time keys ──────────────────────────────────

    pub fn session(&self, contact_id: &str) -> Result<Option<Vec<u8>>> {
        self.one(
            "SELECT record FROM sessions WHERE contact_id = ?1",
            [contact_id],
            |row| row.get(0),
        )
    }

    pub fn save_session(&self, contact_id: &str, record: &[u8]) -> Result<()> {
        self.run(
            "INSERT INTO sessions (contact_id, record) VALUES (?1, ?2)
             ON CONFLICT(contact_id) DO UPDATE SET record = excluded.record",
            params![contact_id, record],
        )?;
        Ok(())
    }

    pub fn delete_session(&self, contact_id: &str) -> Result<()> {
        self.run("DELETE FROM sessions WHERE contact_id = ?1", [contact_id])?;
        Ok(())
    }

    pub fn save_one_time_keys(
        &self,
        id: u32,
        contact_id: &str,
        signed_record: &[u8],
        kyber_record: &[u8],
        now: u64,
    ) -> Result<()> {
        self.run(
            "INSERT INTO one_time_keys (id, contact_id, signed_record, kyber_record, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, contact_id, signed_record, kyber_record, now],
        )?;
        Ok(())
    }

    /// Returns the signed and the Kyber record.
    pub fn one_time_keys(&self, id: u32) -> Result<Option<(Vec<u8>, Vec<u8>)>> {
        self.one(
            "SELECT signed_record, kyber_record FROM one_time_keys WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    }

    pub fn delete_one_time_keys(&self, id: u32) -> Result<()> {
        self.run("DELETE FROM one_time_keys WHERE id = ?1", [id])?;
        Ok(())
    }

    // ── Messages ────────────────────────────────────────────────────

    /// `message.status` is used while the message has no receivers: for a public
    /// message, or after all receivers left the group.
    pub fn add_message(&self, message: &Message, receivers: &[String]) -> Result<()> {
        self.run(
            "INSERT INTO messages (id, wire_id, conversation_id, sender_id, sender_name, kind,
                body, sent_at, outgoing, is_read, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                message.id,
                message.wire_id,
                message.conversation_id,
                message.sender_id,
                message.sender_name,
                message.kind,
                message.body,
                message.sent_at,
                message.outgoing,
                message.is_read,
                message.status,
            ],
        )?;
        for receiver in receivers {
            self.run(
                "INSERT INTO deliveries (message_id, contact_id, status) VALUES (?1, ?2, ?3)",
                params![message.id, receiver, Status::Waiting],
            )?;
        }
        Ok(())
    }

    pub fn message(&self, id: &str) -> Result<Option<Message>> {
        self.one(
            &format!("SELECT {MESSAGE_COLUMNS} FROM messages m WHERE m.id = ?1"),
            [id],
            read_message,
        )
    }

    /// Without the content of photos and sounds.
    pub fn messages(&self, conversation_id: &str) -> Result<Vec<Message>> {
        self.many(
            &format!(
                "SELECT {LISTED_COLUMNS} FROM messages m WHERE m.conversation_id = ?1
                 ORDER BY m.sent_at, m.rowid"
            ),
            [conversation_id],
            read_message,
        )
    }

    /// Without the content of photos and sounds.
    pub fn last_message(&self, conversation_id: &str) -> Result<Option<Message>> {
        self.one(
            &format!(
                "SELECT {LISTED_COLUMNS} FROM messages m WHERE m.conversation_id = ?1
                 ORDER BY m.sent_at DESC, m.rowid DESC LIMIT 1"
            ),
            [conversation_id],
            read_message,
        )
    }

    pub fn unread_count(&self, conversation_id: &str) -> Result<u32> {
        Ok(self
            .one(
                "SELECT COUNT(*) FROM messages
                 WHERE conversation_id = ?1 AND outgoing = 0 AND is_read = 0",
                [conversation_id],
                |row| row.get(0),
            )?
            .unwrap_or(0))
    }

    /// Marks received messages as read. Returns (wire ID, sender) for each one
    /// that was unread.
    pub fn mark_read(&self, conversation_id: &str) -> Result<Vec<(String, String)>> {
        let unread = self.many(
            "SELECT wire_id, sender_id FROM messages
             WHERE conversation_id = ?1 AND outgoing = 0 AND is_read = 0",
            [conversation_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        self.run(
            "UPDATE messages SET is_read = 1 WHERE conversation_id = ?1 AND outgoing = 0",
            [conversation_id],
        )?;
        Ok(unread)
    }

    /// Returns the packets of messages that were not delivered yet.
    pub fn delete_conversation(&self, conversation_id: &str) -> Result<Vec<PacketId>> {
        let packets = self.take_outbox(
            "message_id IN (SELECT id FROM messages WHERE conversation_id = ?1)",
            [conversation_id],
        )?;
        self.run(
            "DELETE FROM messages WHERE conversation_id = ?1",
            [conversation_id],
        )?;
        Ok(packets)
    }

    pub fn keep_newest(&self, conversation_id: &str, count: usize) -> Result<()> {
        self.run(
            "DELETE FROM messages WHERE conversation_id = ?1 AND id NOT IN
                (SELECT id FROM messages WHERE conversation_id = ?1
                 ORDER BY sent_at DESC, rowid DESC LIMIT ?2)",
            params![conversation_id, count as i64],
        )?;
        Ok(())
    }

    /// Raises the status of one receiver. True if something changed. A late
    /// confirmation also repairs "failed".
    pub fn raise_status(&self, message_id: &str, contact_id: &str, status: Status) -> Result<bool> {
        let changed = self.run(
            "UPDATE deliveries SET status = ?3 WHERE message_id = ?1 AND contact_id = ?2
             AND (status < ?3 OR (status = ?4 AND ?3 >= ?5))",
            params![
                message_id,
                contact_id,
                status,
                Status::Failed,
                Status::Delivered
            ],
        )?;
        Ok(changed > 0)
    }

    /// The status of a public message, which has no receivers.
    pub fn change_status(&self, message_id: &str, from: Status, to: Status) -> Result<bool> {
        let changed = self.run(
            "UPDATE messages SET status = ?3 WHERE id = ?1 AND status = ?2",
            params![message_id, from, to],
        )?;
        Ok(changed > 0)
    }

    /// Fails one receiver if the message is not confirmed.
    pub fn fail_delivery(&self, message_id: &str, contact_id: &str) -> Result<bool> {
        let changed = self.run(
            "UPDATE deliveries SET status = ?3
             WHERE message_id = ?1 AND contact_id = ?2 AND status < ?4",
            params![message_id, contact_id, Status::Failed, Status::Delivered],
        )?;
        Ok(changed > 0)
    }

    /// Remembers a received message. `confirm`: its sender waits for a receipt.
    /// False if it was known already.
    pub fn first_time_seen(&self, id: &str, confirm: bool, now: u64) -> Result<bool> {
        Ok(self.run(
            "INSERT OR IGNORE INTO seen_messages (id, seen_at, confirm) VALUES (?1, ?2, ?3)",
            params![id, now, confirm],
        )? > 0)
    }

    /// For a known message: whether its sender waits for a receipt.
    pub fn seen(&self, id: &str) -> Result<Option<bool>> {
        self.one(
            "SELECT confirm FROM seen_messages WHERE id = ?1",
            [id],
            |row| row.get(0),
        )
    }

    /// Forgets helper data that can no longer be needed.
    pub fn forget_before(&self, time: u64) -> Result<()> {
        self.run("DELETE FROM one_time_keys WHERE created_at < ?1", [time])?;
        self.run("DELETE FROM seen_messages WHERE seen_at < ?1", [time])?;
        self.run("DELETE FROM held_messages WHERE held_at < ?1", [time])?;
        self.run("DELETE FROM dismissed WHERE at < ?1", [time])?;
        Ok(())
    }

    // ── Outbox ──────────────────────────────────────────────────────

    pub fn add_outbox(&self, row: &NewOutboxRow) -> Result<()> {
        self.run(
            "INSERT INTO outbox (contact_id, message_id, kind, payload, about, repeat,
                created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                row.contact_id,
                to_hex(row.message_id),
                row.kind,
                row.payload,
                row.about,
                row.repeat,
                row.created_at,
                row.expires_at
            ],
        )?;
        Ok(())
    }

    /// Rows that need work: new ones, ones whose packet has expired, and ones
    /// that are too old. Session messages wait here until the session exists.
    pub fn outbox_due(&self, now: u64) -> Result<Vec<OutboxRow>> {
        self.many(
            &format!(
                "SELECT {OUTBOX_COLUMNS} FROM outbox o WHERE expires_at <= ?1
                 OR (packet_expires_at <= ?1 AND (kind <> ?2
                    OR EXISTS (SELECT 1 FROM sessions s WHERE s.contact_id = o.contact_id)))
                 ORDER BY id"
            ),
            params![now, OutboxKind::Session],
            read_outbox,
        )
    }

    pub fn outbox_with_live_packet(&self, now: u64) -> Result<Vec<OutboxRow>> {
        self.many(
            &format!(
                "SELECT {OUTBOX_COLUMNS} FROM outbox WHERE packet_expires_at > ?1 ORDER BY id"
            ),
            [now],
            read_outbox,
        )
    }

    pub fn set_outbox_packet(
        &self,
        row: i64,
        packet: &[u8],
        packet_id: &PacketId,
        expires_at: u64,
    ) -> Result<()> {
        self.run(
            "UPDATE outbox SET packet = ?2, packet_id = ?3, packet_expires_at = ?4 WHERE id = ?1",
            params![row, packet, packet_id, expires_at],
        )?;
        Ok(())
    }

    pub fn delete_outbox(&self, row: i64) -> Result<()> {
        self.run("DELETE FROM outbox WHERE id = ?1", [row])?;
        Ok(())
    }

    /// Which message and contact a packet belongs to. No contact: it is public.
    pub fn outbox_owner(&self, packet_id: &PacketId) -> Result<Option<(String, Option<String>)>> {
        self.one(
            "SELECT message_id, contact_id FROM outbox WHERE packet_id = ?1",
            [packet_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    }

    /// Removes the row of a confirmed message. Returns its number and its packet.
    pub fn confirm_outbox(
        &self,
        message_id: &str,
        contact_id: &str,
    ) -> Result<Option<(i64, Option<PacketId>)>> {
        self.one(
            "DELETE FROM outbox WHERE message_id = ?1 AND contact_id = ?2 RETURNING id, packet_id",
            [message_id, contact_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    }

    /// Counts for all rows before `row` that a later message arrived first.
    /// Receipts do not count: a lost one is made again when it is needed.
    /// After `limit` times, the row gets a new packet. Returns the old ones.
    pub fn overtake(&self, contact_id: &str, row: i64, limit: u32) -> Result<Vec<PacketId>> {
        self.run(
            "UPDATE outbox SET overtaken = overtaken + 1
             WHERE contact_id = ?1 AND kind = ?2 AND id < ?3 AND packet IS NOT NULL
                AND repeat = 1",
            params![contact_id, OutboxKind::Session, row],
        )?;
        self.renew_outbox(contact_id, limit)
    }

    /// All session messages for a contact must be encrypted again. Returns the
    /// old packets.
    pub fn encrypt_again(&self, contact_id: &str) -> Result<Vec<PacketId>> {
        self.run(
            "UPDATE deliveries SET status = ?2 WHERE contact_id = ?1 AND status = ?3",
            params![contact_id, Status::Waiting, Status::Sent],
        )?;
        self.renew_outbox(contact_id, 0)
    }

    fn renew_outbox(&self, contact_id: &str, overtaken: u32) -> Result<Vec<PacketId>> {
        const ROWS: &str =
            "contact_id = ?1 AND kind = ?2 AND overtaken >= ?3 AND packet IS NOT NULL";
        let values = params![contact_id, OutboxKind::Session, overtaken];
        let packets = self.many(
            &format!("SELECT packet_id FROM outbox WHERE {ROWS}"),
            values,
            |row| row.get(0),
        )?;
        self.run(
            &format!(
                "UPDATE outbox SET packet = NULL, packet_id = NULL, packet_expires_at = 0,
                    overtaken = 0 WHERE {ROWS}"
            ),
            values,
        )?;
        Ok(packets)
    }

    /// Removes all rows of one kind for a contact. Returns their packets.
    pub fn clear_outbox(&self, contact_id: &str, kind: OutboxKind) -> Result<Vec<PacketId>> {
        self.take_outbox("contact_id = ?1 AND kind = ?2", params![contact_id, kind])
    }

    /// Removes what waits for a contact about one message or one group.
    pub fn clear_outbox_about(&self, contact_id: &str, about: &str) -> Result<Vec<PacketId>> {
        self.take_outbox("contact_id = ?1 AND about = ?2", [contact_id, about])
    }

    fn take_outbox(&self, filter: &str, values: impl rusqlite::Params) -> Result<Vec<PacketId>> {
        let packets: Vec<Option<PacketId>> = self.many(
            &format!("DELETE FROM outbox WHERE {filter} RETURNING packet_id"),
            values,
            |row| row.get(0),
        )?;
        Ok(packets.into_iter().flatten().collect())
    }

    pub fn has_outbox_about(&self, contact_id: &str, about: &str) -> Result<bool> {
        Ok(self
            .one(
                "SELECT 1 FROM outbox WHERE contact_id = ?1 AND about = ?2",
                [contact_id, about],
                |_| Ok(()),
            )?
            .is_some())
    }

    pub fn has_outbox(&self, contact_id: &str, kind: OutboxKind) -> Result<bool> {
        Ok(self
            .one(
                "SELECT 1 FROM outbox WHERE contact_id = ?1 AND kind = ?2",
                params![contact_id, kind],
                |_| Ok(()),
            )?
            .is_some())
    }

    /// Messages that still wait for a confirmation.
    pub fn undelivered_count(&self) -> Result<u32> {
        Ok(self
            .one(
                "SELECT COUNT(*) FROM deliveries WHERE status < ?1",
                [Status::Delivered],
                |row| row.get(0),
            )?
            .unwrap_or(0))
    }

    // ── Groups ──────────────────────────────────────────────────────

    pub fn save_group(&self, group: &Group, members: &[(String, String)]) -> Result<()> {
        self.run(
            "INSERT INTO groups (id, name, admin_id, revision, active, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, revision = excluded.revision,
                active = excluded.active",
            params![
                group.id,
                group.name,
                group.admin_id,
                group.revision,
                group.active,
                group.created_at
            ],
        )?;
        self.run("DELETE FROM group_members WHERE group_id = ?1", [&group.id])?;
        for (member, name) in members {
            self.run(
                "INSERT OR IGNORE INTO group_members (group_id, member_id, name) VALUES (?1, ?2, ?3)",
                params![group.id, member, name],
            )?;
        }
        Ok(())
    }

    pub fn group(&self, id: &str) -> Result<Option<Group>> {
        self.one(
            "SELECT id, name, admin_id, revision, active, created_at
             FROM groups WHERE id = ?1",
            [id],
            read_group,
        )
    }

    pub fn groups(&self) -> Result<Vec<Group>> {
        self.many(
            "SELECT id, name, admin_id, revision, active, created_at
             FROM groups ORDER BY created_at, id",
            [],
            read_group,
        )
    }

    /// (ID, name) of every member.
    pub fn group_members(&self, id: &str) -> Result<Vec<(String, String)>> {
        self.many(
            "SELECT member_id, name FROM group_members WHERE group_id = ?1 ORDER BY member_id",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    }

    pub fn remove_group_member(&self, group_id: &str, member_id: &str) -> Result<()> {
        self.run(
            "DELETE FROM group_members WHERE group_id = ?1 AND member_id = ?2",
            [group_id, member_id],
        )?;
        Ok(())
    }

    /// Messages of a group do not go to people who are not in it any more.
    /// Returns the packets for them.
    pub fn drop_former_receivers(&self, group_id: &str) -> Result<Vec<PacketId>> {
        const ROWS: &str = "message_id IN (SELECT id FROM messages WHERE conversation_id = ?1)
            AND contact_id NOT IN (SELECT member_id FROM group_members WHERE group_id = ?1)";
        let packets = self.take_outbox(ROWS, [group_id])?;
        self.run(
            &format!("DELETE FROM deliveries WHERE {ROWS} AND status NOT IN (?2, ?3)"),
            params![group_id, Status::Delivered, Status::Read],
        )?;
        Ok(packets)
    }

    /// Returns the packets of messages that were not delivered yet.
    pub fn delete_group(&self, id: &str) -> Result<Vec<PacketId>> {
        let packets = self.delete_conversation(id)?;
        self.run("DELETE FROM groups WHERE id = ?1", [id])?;
        Ok(packets)
    }

    /// True if you and this person are in an active group together.
    pub fn shares_group(&self, contact_id: &str) -> Result<bool> {
        Ok(self
            .one(
                "SELECT 1 FROM group_members m JOIN groups g ON g.id = m.group_id
                 WHERE m.member_id = ?1 AND g.active = 1",
                [contact_id],
                |_| Ok(()),
            )?
            .is_some())
    }

    pub fn hold_message(
        &self,
        id: &MessageId,
        group: &GroupId,
        sender_id: &str,
        content: &[u8],
        now: u64,
        limit: usize,
    ) -> Result<()> {
        self.run(
            "INSERT OR REPLACE INTO held_messages (message_id, group_id, sender_id, content, held_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![to_hex(id), to_hex(group), sender_id, content, now],
        )?;
        self.run(
            "DELETE FROM held_messages WHERE rowid NOT IN
                (SELECT rowid FROM held_messages ORDER BY held_at DESC, rowid DESC LIMIT ?1)",
            [limit as i64],
        )?;
        Ok(())
    }

    /// Returns and removes (sender, content) of messages held for a group.
    pub fn take_held(&self, group_id: &str) -> Result<Vec<(String, Vec<u8>)>> {
        let held = self.many(
            "SELECT sender_id, content FROM held_messages WHERE group_id = ?1
             ORDER BY held_at, rowid",
            [group_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        self.run("DELETE FROM held_messages WHERE group_id = ?1", [group_id])?;
        Ok(held)
    }

    // ── Searches ────────────────────────────────────────────────────

    pub fn save_search(&self, id: &[u8; 16], state: &[u8]) -> Result<()> {
        self.run(
            "INSERT INTO searches (id, state) VALUES (?1, ?2)
             ON CONFLICT(id) DO UPDATE SET state = excluded.state",
            params![id, state],
        )?;
        Ok(())
    }

    pub fn searches(&self) -> Result<Vec<Vec<u8>>> {
        self.many("SELECT state FROM searches ORDER BY rowid", [], |row| {
            row.get(0)
        })
    }

    /// Returns the packet that announced the search.
    pub fn delete_search(&self, id: &[u8; 16]) -> Result<Vec<PacketId>> {
        self.run("DELETE FROM searches WHERE id = ?1", [id])?;
        self.take_outbox("message_id = ?1", [to_hex(id)])
    }
}
