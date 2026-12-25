//! Every tunable number of the core, in one place.

/// Seconds in one hour. Packet expiry times are rounded up to whole hours.
pub const SECONDS_PER_HOUR: u64 = 3600;
/// Milliseconds in one second.
pub const MILLIS_PER_SECOND: u64 = 1000;

/// Longest name of a person or a group, in characters.
pub const MAX_NAME_CHARS: usize = 64;

/// Smaller messages are not compressed: the result would not be smaller.
pub const MIN_COMPRESS_BYTES: usize = 64;
/// Largest message after decompression. Stops a small packet that would fill
/// the memory. Far larger than any real message.
pub const MAX_DECOMPRESSED_BYTES: usize = 1024 * 1024;
/// 1 is the fastest, 9 gives the smallest result.
pub const COMPRESSION_LEVEL: u32 = 6;

/// Limits and timings of a node. `Default` holds the values both apps use.
#[derive(Debug, Clone)]
pub struct Config {
    /// How long other phones carry a packet before they drop it.
    pub packet_ttl_secs: u64,
    /// How long the sender keeps trying before a message is marked as failed.
    pub message_lifetime_secs: u64,
    /// How wrong another phone's clock may be before its packets are refused.
    pub clock_skew_secs: u64,
    /// How long an invite (QR code or link) lets somebody add you without a request.
    pub invite_lifetime_secs: u64,
    /// Time between two "what do you have?" exchanges on an open link.
    pub resync_interval_secs: u64,
    /// How often the random link token changes, so it cannot be used to follow a phone.
    pub link_token_lifetime_secs: u64,
    /// How long two contacts use the same key for the outside of their packets.
    /// Must be longer than a packet lives, so that late packets still open.
    pub seal_key_lifetime_secs: u64,
    /// A message is encrypted again after this many later messages arrived
    /// before it. Signal keeps the keys of 5 earlier turns of a conversation,
    /// so the number must be smaller than 5.
    pub overtaken_limit: u32,

    /// Memory for packets carried for other people.
    pub relay_budget_bytes: usize,
    /// Number of packets carried for other people.
    pub relay_max_packets: usize,
    /// Number of packet IDs remembered, so the same packet is not taken twice.
    pub seen_max_ids: usize,
    /// Most packet IDs in one "have" or "want" list.
    pub sync_max_ids: usize,
    /// Packets up to this size are sent at once; larger ones are offered first.
    pub push_max_bytes: usize,
    /// Bytes accepted from one Bluetooth link per minute.
    pub bluetooth_bytes_per_minute: usize,
    /// Bytes accepted from one Wi-Fi link per minute.
    pub wifi_bytes_per_minute: usize,
    /// Bytes accepted from all Bluetooth links together per minute. After that,
    /// each link may only use an equal share.
    pub all_bluetooth_bytes_per_minute: usize,
    /// The same for all Wi-Fi links together.
    pub all_wifi_bytes_per_minute: usize,
    /// This many packets in a row with an impossible time mean that the clock
    /// of this phone may be wrong.
    pub clock_warning_packets: u32,
    /// Most links held open at the same time.
    pub max_links: usize,

    /// Longest text message, in bytes.
    pub max_text_bytes: usize,
    /// Largest photo or voice message, in bytes.
    pub max_media_bytes: usize,
    /// Most people in one group. A group message is encrypted once per person.
    pub max_group_members: usize,
    /// Most waiting contact requests. The oldest is dropped first.
    pub max_contact_requests: usize,
    /// Most group messages held while the group's member list is still on its way.
    pub max_held_messages: usize,
    /// Most public broadcast messages kept.
    pub max_broadcast_messages: usize,
    /// Most message IDs in one receipt.
    pub max_receipt_ids: usize,

    /// Shortest search phrase, in characters.
    pub min_phrase_chars: usize,
    /// Last digits of a phone number that are compared. People write the same
    /// number with and without the country code, and some countries have
    /// numbers with only seven digits.
    pub phone_digits: usize,
    /// How many times a search may be answered or tested. Each one is a single
    /// guess for an attacker, so this is the attacker's guess limit.
    pub max_search_attempts: u32,
    /// Most searches running at the same time.
    pub max_active_searches: usize,
}

impl Default for Config {
    fn default() -> Self {
        const DAY: u64 = 24 * SECONDS_PER_HOUR;
        Config {
            packet_ttl_secs: DAY,
            message_lifetime_secs: 7 * DAY,
            clock_skew_secs: 6 * SECONDS_PER_HOUR,
            invite_lifetime_secs: 7 * DAY,
            resync_interval_secs: 60,
            link_token_lifetime_secs: 15 * 60,
            seal_key_lifetime_secs: 2 * DAY,
            overtaken_limit: 3,
            relay_budget_bytes: 16 * 1024 * 1024,
            relay_max_packets: 4096,
            seen_max_ids: 50_000,
            sync_max_ids: 2048,
            push_max_bytes: 4096,
            bluetooth_bytes_per_minute: 2 * 1024 * 1024,
            wifi_bytes_per_minute: 20 * 1024 * 1024,
            all_bluetooth_bytes_per_minute: 8 * 1024 * 1024,
            all_wifi_bytes_per_minute: 60 * 1024 * 1024,
            clock_warning_packets: 3,
            max_links: 32,
            max_text_bytes: 12_000,
            max_media_bytes: 60_000,
            max_group_members: 32,
            max_contact_requests: 50,
            max_held_messages: 200,
            max_broadcast_messages: 500,
            max_receipt_ids: 256,
            min_phrase_chars: 8,
            phone_digits: 7,
            max_search_attempts: 32,
            max_active_searches: 5,
        }
    }
}
