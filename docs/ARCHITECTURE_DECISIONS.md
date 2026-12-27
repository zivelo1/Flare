# Flare — Architecture Decision Log

## ADR-001: Shared Core in Rust
**Date:** 2026-03-09
**Decision:** Business logic (crypto, routing, storage, protocol) written in Rust.
**Rationale:** Memory-safe, cross-platform (Android NDK + iOS C ABI), libsignal is Rust-native, single implementation prevents divergence bugs.
**Bindings:** Mozilla UniFFI generates Kotlin and Swift bindings automatically.

## ADR-002: BLE GATT as Universal Transport
**Date:** 2026-03-09
**Decision:** BLE GATT is the primary cross-platform transport.
**Rationale:** Only wireless protocol available on both Android and iOS for third-party app data exchange. Wi-Fi Direct (Android-only) and Multipeer Connectivity (iOS-only) used as same-platform bandwidth upgrades.

## ADR-003: Native UI Per Platform
**Date:** 2026-03-09
**Decision:** Jetpack Compose (Android) + SwiftUI (iOS), not Flutter/React Native.
**Rationale:** BLE and background services require deep platform integration. CoreBluetooth state restoration (iOS) not available in cross-platform frameworks. Native UI provides best UX.

## ADR-004: Signal Protocol for E2E Encryption
**Date:** 2026-03-09
**Status (2026-12-25):** Still valid. Version 0.x never did this: it had its own encryption, with serious defects. Version 2 does it (ADR-026).
**Decision:** Use libsignal-protocol-rust for end-to-end encryption.
**Rationale:** Battle-tested, peer-reviewed, provides forward secrecy and post-compromise security. Adapted for DTN via mesh-specific key exchange (QR code + mesh-relayed prekey bundles).

## ADR-005: Hybrid Routing (Spray-and-Wait for MVP)
**Date:** 2026-03-09
**Status (2026-12-25):** Replaced by ADR-029.
**Decision:** MVP uses Spray-and-Wait. AODV added in Phase 2.
**Rationale:** Spray-and-Wait is simpler, works well in fragmented mesh (the common case), bounded overhead. AODV added later for connected mesh optimization.

## ADR-006: SQLCipher for Local Storage
**Date:** 2026-03-09
**Status (2026-12-25):** Valid, with a change: the database key is random and is kept by the phone (ADR-030).
**Decision:** All local data stored in SQLCipher (encrypted SQLite).
**Rationale:** Protects data at rest against device seizure. Key derived from user passphrase via Argon2id.

## ADR-007: Adaptive TTL with Neighborhood Bloom Filter
**Date:** 2026-03-09
**Status (2026-12-25):** Replaced by ADR-029. Packets have one lifetime for all.
**Decision:** Messages use adaptive TTL tiers based on network topology detection via Neighborhood Bloom Filters. No GPS, no individual tracking.
**Rationale:** Long-distance delivery (e.g., 100km across a country) requires messages to survive days in the mesh. Static TTL is either too short (messages die before reaching far destinations) or too long (wastes storage on local messages). Adaptive TTL solves this by detecting "bridge encounters" — when a relay node from a different mesh cluster connects, the message's TTL is extended.

**Mechanism:**
- Each device maintains a Bloom filter of recently-seen peer short IDs (rolling 6-hour window)
- On peer connection, compare Bloom filters via Jaccard similarity estimate
- High overlap (>50%) = same neighborhood = LOCAL encounter
- Low overlap (<20%) = different area = BRIDGE encounter
- Messages start with 48h TTL; extended to 72h on first bridge, 7 days on second bridge
- Hard maximum: 7 days from creation timestamp, never extended beyond

**Privacy properties:**
- No GPS or location data used
- Bloom filters are probabilistic — individual device IDs cannot be extracted
- Filters roll over every 6 hours — no long-term tracking possible
- Only answers: "Do these two nodes share a similar neighborhood?"

## ADR-008: Priority Message Store with Size Budget
**Date:** 2026-03-09
**Status (2026-12-25):** Replaced by ADR-029.
**Decision:** Relay message storage uses a priority queue with configurable size budget (default 50MB) and three priority tiers.
**Rationale:** Phone storage is finite. Without prioritization, relay nodes fill up with old messages and can't accept new ones. Priority eviction ensures the most deliverable messages are retained.

**Priority tiers:**
1. Own messages (sent/received) — never auto-evicted
2. Active relay messages — sorted by TTL remaining and cluster-crossing count
3. Older relay messages — evicted first when budget is reached

## ADR-009: Delivery ACK and Relay Cleanup
**Date:** 2026-03-09
**Status (2026-12-25):** Replaced by ADR-027. A readable receipt told every phone what was delivered, and anybody could forge it.
**Decision:** Recipients generate lightweight signed ACK messages that propagate back through the mesh to trigger relay cleanup.
**Rationale:** Without ACKs, relay nodes store messages until TTL expiry even after successful delivery. ACK-triggered cleanup frees storage and provides delivery confirmation to senders.

**Properties:**
- ACK is a small MeshMessage (ContentType::Acknowledgment, ~100 bytes)
- ACK references the original message_id
- ACK has its own TTL (48h) and spray copies (4)
- Relay nodes that hold the original message delete it upon receiving the ACK
- Sender's UI shows delivered status (✓✓) upon receiving the ACK

## ADR-010: No Social-Aware Routing
**Date:** 2026-03-09
**Decision:** Routing decisions must NEVER track individual movement patterns, travel habits, or social connections between users.
**Rationale:** In authoritarian contexts, tracking which users travel between cities or frequently encounter each other creates a surveillance tool. Even anonymized movement data can be deanonymized with auxiliary information. The Neighborhood Bloom Filter approach detects network topology diversity without identifying individuals.

## ADR-011: Multi-Hop Signature Exclusion
**Date:** 2026-03-09
**Status (2026-12-25):** Replaced by ADR-028. A packet has no field that a carrier may change.
**Decision:** `hop_count` and `ttl_seconds` are excluded from the Ed25519 `signable_bytes()`.
**Rationale:** Relay nodes must increment `hop_count` during forwarding and the adaptive TTL system may extend `ttl_seconds` on bridge encounters. Including these mutable fields in the signature would cause signature verification to fail after the first relay hop, breaking multi-hop delivery entirely.

## ADR-012: Duress PIN with Dual Database
**Date:** 2026-03-09
**Status (2026-12-25):** Removed. It never worked, and a promise like this can cost a life. The erase code stays (ADR-030).
**Decision:** Users can configure a duress passphrase. Entering it at login opens a separate decoy database with innocent data while the real database stays hidden and encrypted.
**Rationale:** In authoritarian contexts, users may be forced to unlock their phone and show their messaging app. The duress PIN provides plausible deniability — the decoy database shows a convincing but harmless message history. The duress passphrase hash is stored via Argon2id in the main database; the mobile app checks it before constructing the FlareNode to decide which database file to open.

## ADR-013: APK Sharing Protocol
**Date:** 2026-03-09
**Status (2026-12-25):** Replaced by ADR-032. The app file goes to the next phone with Quick Share, Bluetooth or AirDrop, not over the mesh.
**Decision:** Flare can share its own APK file phone-to-phone using `ApkOffer`/`ApkRequest` mesh messages and chunked transfer with SHA-256 verification.
**Rationale:** During internet shutdowns, app stores are inaccessible. Users need to install Flare from nearby phones. The protocol advertises APK metadata (version, size, hash), allows peers to request it, and transfers in 16KB chunks verified by SHA-256 hash. This enables viral distribution without any internet connectivity.

## ADR-014: Group Messaging via Sender Keys (supersedes individual encryption)
**Date:** 2026-03-10
**Status (2026-12-25):** Replaced by ADR-031.
**Decision:** Group messages use Sender Keys protocol (Signal Groups v2 approach) for O(1) encryption per send, replacing O(n) per-member encryption.
**Rationale:** Per-member encryption scales linearly — a 50-member group requires 50 separate encryptions per message, each consuming BLE bandwidth. Sender Keys uses a chain ratchet: each sender distributes a seed key once via existing DH channels, then derives per-message AES-256-GCM keys using HKDF. The group receives one ciphertext regardless of size.

**Mechanism:**
- `SenderKeyChain` with HKDF chain ratchet: `message_key = HKDF(chain_key, "msg"||index)`, `next_chain_key = SHA-256(chain_key)`
- `SenderKeyDistribution` messages sent via existing pairwise DH channels on join
- `SenderKeyStore` manages own and remote keys per group
- MAX_SKIP_KEYS=256 for out-of-order message handling
- Forward secrecy within chain (ratchet is one-way; old keys are deleted)

## ADR-015: Blind Rendezvous Protocol for Peer Discovery
**Date:** 2026-03-09
**Status (2026-12-25):** Replaced by ADR-027. A recorded token could be tested against a list of phrases without a limit.
**Decision:** Decentralized peer discovery using three-tier Blind Rendezvous: Shared Phrase (recommended), Phone Number (convenience), and Contact Import.
**Rationale:** Without servers, users need a way to find each other on the mesh. Traditional approaches (usernames, phone numbers as identifiers) require a directory service. Blind Rendezvous lets two parties who share a secret (a phrase, phone numbers) independently derive the same token and find each other through the mesh without revealing their identities to anyone else.

**Mechanism:**
- **Shared Phrase** (recommended): Both parties enter the same passphrase (a shared memory, inside joke, etc.). Token = Argon2id(normalized_phrase, salt=epoch_week). High entropy (~50+ bits), resistant to brute-force even by nation-state adversaries.
- **Phone Number** (convenience): Both parties enter each other's phone numbers. Token = Argon2id(sort(phone_A, phone_B), salt=epoch_week). Bilateral — both must participate. Vulnerable to targeted brute-force by adversary who knows one number (~10^8 possibilities). Explicit security warning shown in UI.
- **Contact Import**: Pre-compute bilateral tokens for all phone contacts, matching against tokens broadcast on the mesh.

**Anti-spam:** Proof-of-work (16 leading zero bits in SHA256(token || nonce), ~65K iterations, ~50ms) prevents token flooding.

**Forward secrecy:** Each search generates an ephemeral X25519 keypair. The reply encrypts the responder's identity using HKDF(ephemeral_public_key, salt=token) → AES-256-GCM.

**Token rotation:** Tokens rotate weekly via epoch_week = unix_timestamp / (7 * 86400). Old tokens cannot be used to correlate searches across weeks.

**Privacy properties:**
- Passphrases and phone numbers never leave the device — only Argon2id-derived tokens are broadcast
- Tokens are 8-byte truncated hashes — cannot be reversed to the input
- Ephemeral keys provide forward secrecy for the discovery handshake
- Bilateral phone hashing means both parties must actively participate

## ADR-016: Adaptive Power Management with 4-Tier Duty Cycling
**Date:** 2026-03-10
**Status (2026-12-25):** Valid, with changes. The logic is only in the Rust core, not a second time in the apps. High ends after 30 seconds and rests for 30 seconds. Advertising is always on, because a phone that nobody finds carries nothing. Android's own low-power search replaces the pauses of the Low power level. The mA numbers below were never measured with Flare.
**Decision:** BLE scanning and advertising use a 4-tier adaptive power management system (High/Balanced/LowPower/UltraLow) that transitions automatically based on network activity, peer presence, and battery level.
**Rationale:** Continuous BLE scanning at LOW_LATENCY mode draws ~75mA — a 4000mAh battery would last ~53 hours. In practice, full-speed scanning is only needed during active data exchange. The adaptive strategy reduces average draw to ~10-15mA by spending most time in LOW_POWER mode and bursting to BALANCED/LOW_LATENCY only when needed.

**Tier transitions:**
- **High → Balanced:** 10 seconds of inactivity or 30 seconds continuous in High
- **Balanced → LowPower:** 60 seconds without any peer discovery
- **Any → UltraLow:** Battery below 15% or user battery saver enabled
- **Any → High:** Data sent/received or pending outbound with connected peers
- **Any → Balanced:** Pending outbound messages (even without connected peers) — ensures the device remains discoverable while it has messages to deliver
- **Cold start:** `lastPeerSeenMs` initialized to current time at mesh start, keeping scanner at Balanced for the first 60 seconds to allow initial peer discovery
- **Battery cap:** High tier disabled below 30% battery (capped at Balanced)

**Burst mode:** LowPower scans 5s/30s (~17% active), UltraLow scans 3s/60s (~5% active).

**Implementation:** Canonical logic in `flare-core/src/power/mod.rs` (Rust), mirrored in Android `MeshService.kt` for direct BLE API access. Constants centralized in `Constants.kt`/`Constants.swift`.

## ADR-017: DEFLATE Compression Before Encryption
**Date:** 2026-03-10
**Decision:** Message payloads are compressed with DEFLATE before encryption. A 1-byte header indicates compression method (0x00=none, 0x01=DEFLATE).
**Rationale:** Encrypted data has maximum entropy and cannot be compressed. Compressing plaintext before AES-256-GCM encryption reduces BLE transmission size by 50-70% for text messages (including multi-byte UTF-8 like Arabic). This directly reduces BLE transmission time and power consumption.

**Properties:**
- Pure Rust implementation (flate2/miniz_oxide) — no C dependencies, critical for mobile cross-compilation
- Payloads < 64 bytes skipped (DEFLATE framing overhead exceeds savings)
- Decompression bomb protection: 1MB maximum decompressed size
- Pipeline: `compress → encrypt → chunk → transmit → reassemble → decrypt → decompress`

## ADR-018: Ed25519 Developer Signing for APK Distribution
**Date:** 2026-03-10
**Status (2026-12-25):** Removed. Android checks the signature of the app itself (ADR-032).
**Decision:** APK files distributed phone-to-phone are signed with Ed25519 developer keys, verified against a trusted developer key store on the receiving device.
**Rationale:** SHA-256 hash verification (ADR-013) only ensures integrity — it cannot verify the APK came from a legitimate developer. An attacker could modify the APK, recompute the hash, and distribute a trojaned version. Ed25519 signing provides authenticity: only the holder of the private key can produce a valid signature.

**Mechanism:**
- `DeveloperSigningKey` signs APK bytes at build time
- `TrustedDeveloperKeys` store maintains trusted public keys per device (TOFU on first install)
- `KeyRotation` protocol: old key signs endorsement of new key for graceful key succession
- `ApkVerifyResult`: Valid / InvalidSignature / UntrustedDeveloper

## ADR-019: Route Guard for Mutable Field Protection
**Date:** 2026-03-10
**Status (2026-12-25):** Replaced by ADR-028 and ADR-029.
**Decision:** A `RouteGuard` validates incoming messages before routing, protecting against manipulation of the mutable routing fields (`hop_count`, `ttl_seconds`) that are excluded from signatures (ADR-011).
**Rationale:** Excluding mutable fields from signatures is necessary for multi-hop relay but creates attack surface: a malicious relay could inflate TTL to keep messages alive forever, decrease hop count to bypass limits, or flood the network. The route guard enforces invariants that don't require signatures.

**Protections:**
- **TTL inflation cap:** New TTL cannot exceed `original_ttl * 3.5`, hard max 7 days (604800s)
- **Hop count monotonicity:** Per-message hop tracking via `HopTracker` LRU cache; hop count must never decrease
- **Signature verification:** Ed25519 signature checked on `signable_bytes()` (immutable fields)
- **Sender rate limiting:** Max 100 active messages per sender to prevent flooding

## ADR-020: Adaptive Spray Count
**Date:** 2026-03-10
**Status (2026-12-25):** Replaced by ADR-029.
**Decision:** Spray copy count adapts dynamically to observed network density instead of using a fixed value.
**Formula:** `L = ceil(sqrt(N) × density_factor)`, clamped to [min_spray_copies, max_spray_copies].
**Rationale:** Based on Spyropoulos, Psounis & Raghavendra (2005) "Spray and Wait" paper, which proves optimal L scales as O(sqrt(N)). Fixed L=8 wastes bandwidth in dense networks (100+ peers) and may be insufficient in very sparse ones. The density_factor (default 1.5) allows tuning delivery probability vs. traffic.
**Configuration:** `PriorityStoreConfig` — `adaptive_spray_enabled`, `min_spray_copies=3`, `max_spray_copies=16`, `spray_density_factor=1.5`.
**Fallback:** When disabled or with 0 observed peers, uses `initial_spray_copies` (static value).

## ADR-021: Neighborhood-Aware Routing
**Date:** 2026-03-10
**Status (2026-12-25):** Replaced by ADR-029. The neighbourhood filter also showed which phones had met.
**Decision:** Peers are tagged with their neighborhood encounter type (Bridge/Intermediate/Local) from bloom filter comparison. When selecting spray targets, bridge peers are prioritized over local peers.
**Rationale:** Bridge peers connect different clusters — they are the most valuable relays for cross-cluster message delivery. Spraying to local peers wastes copies since those peers likely see the same neighbors we do. Prioritizing bridge peers ensures messages cross cluster boundaries faster with fewer wasted copies.
**Implementation:** `PeerInfo.encounter_type` tracks each peer's encounter classification. `PeerTable.connected_peers_prioritized()` sorts by: Bridge > Unknown > Intermediate > Local. Router uses `take(spray_copies)` on the prioritized list, naturally selecting the best routing candidates.

## ADR-022: Message Size Tiers and Transfer Strategy
**Date:** 2026-03-10
**Status (2026-12-25):** Replaced: photos and voice messages are at most 60 KB and travel like every other message.
**Decision:** Messages are classified into size tiers (Small/Medium/Large) with recommended transfer strategies (MeshRelay/DirectPreferred/DirectRequired).
**Rationale:** BLE mesh relay is optimal for small payloads (text, ACKs, key exchanges) but unsuitable for large payloads (images, long voice clips) that would consume hundreds of relay chunks and flood the mesh. Wi-Fi Direct provides orders-of-magnitude more bandwidth but consumes more power and requires explicit connection setup.
**Thresholds:** Small ≤ 15KB (BLE mesh), Medium ≤ 64KB (prefer direct), Large > 64KB (require direct). Content-type overrides: voice/images always prefer direct; control messages (ACK, key exchange) always use mesh.
**BLE media constraints:** The BLE chunk protocol supports max 255 chunks × ~509 bytes ≈ 130KB per message. Media is sized to fit: images scaled to 400px max dimension, JPEG quality 35% (~20-60KB encoded); voice recorded at 24kbps AAC/16kHz (~90KB for 30s). A 90KB size guard in FlareRepository prevents oversized payloads from entering the BLE pipeline.

## ADR-023: Dual Transport Architecture (BLE + Wi-Fi Direct)
**Date:** 2026-03-10
**Status (2026-12-25):** Changed. The iPhone uses direct Wi-Fi between iPhones. On Android, Wi-Fi Direct was removed: it asked the user for a confirmation at each connection, and it was not finished.
**Decision:** BLE remains always-on for discovery and signaling. Wi-Fi Direct (Android: Wi-Fi P2P, iOS: MultipeerConnectivity) activates on demand for large payload transfers.
**Rationale:** BLE has universal device support, low power consumption, and sufficient bandwidth for text messaging (~100 KB/s). Wi-Fi Direct provides ~50 Mbps throughput and ~250m range but consumes significantly more power and requires connection negotiation. Using both together provides the best of both worlds.
**Protocol:** Both transports produce the same `TransportEvent` types. The router doesn't care which transport delivered a message — identical message format, same routing logic. The platform layer decides which transport to use based on the `recommendTransferStrategy()` FFI method.
**Connection deduplication:** iOS MultipeerManager uses deterministic tie-breaking (lower displayName accepts invitations, higher invites) to prevent duplicate connections when both peers discover each other simultaneously.

## ADR-024: Deterministic Identicon Avatars
**Date:** 2026-03-10
**Status (2026-12-25):** Simplified. The colour comes from the ID, and the picture is the first letter of the name. The grid pattern was removed.
**Decision:** Contact avatars are generated deterministically from device IDs using SHA-256 hashing into a curated 12-color palette. No user-uploaded images.
**Rationale:** In an offline mesh network, there is no server to host profile pictures. Users need visual differentiation between contacts at a glance. A deterministic algorithm ensures the same device ID always produces the same avatar colors across all devices, providing consistent recognition without any data exchange.

**Mechanism:**
- SHA-256 hash of device ID string → first byte selects palette index
- 12-color palette: perceptually distinct, accessible on light and dark backgrounds
- 5x5 horizontally-symmetric boolean grid pattern from hash bytes
- 1-2 character initials from display name (or device ID prefix as fallback)
- Implemented identically on Android (`IdenticonGenerator.kt`) and iOS (`IdenticonGenerator.swift`)

## ADR-025: Destruction Code Architecture (Cross-Platform)
**Date:** 2026-03-14
**Status (2026-12-25):** Replaced by ADR-030. A fast SHA-256 of a short code can be guessed in seconds.
**Decision:** Replace the non-functional Rust-side duress PIN with a platform-native destruction code system using SHA-256 hashed codes in platform preferences (SharedPreferences on Android, UserDefaults on iOS).

**Rationale:** The original duress PIN stored an Argon2id hash in the Rust encrypted database, but this created a circular dependency — you need to unlock the database to check the duress code, but the duress code should be checkable before database access. Moving code verification to platform-native storage (pre-database layer) resolves this.

**Mechanism:**
- Two codes: **unlock code** (opens normally) + **destruction code** (triggers full data wipe)
- Codes stored as SHA-256 hashes in platform preferences (never plaintext)
- Biometric authentication (Face ID/Touch ID on iOS, BiometricPrompt on Android) as primary unlock
- Manual code entry as fallback
- **Data wipe sequence:** stop mesh service → clear preferences → delete encrypted database files (including WAL/SHM) → delete keychain/keystore passphrase → reinitialize with fresh identity → restart mesh service
- Lock screen gates app entry at the top level (before onboarding/main UI)

**Security properties:**
- No plaintext codes stored anywhere
- Wipe is irrecoverable — fresh identity generated, all messages and contacts destroyed
- Biometric + code entry provides two authentication paths
- Destruction appears identical to a fresh install (no forensic evidence of prior data)

---

The decisions below are for version 2. It has a new format and cannot talk to version 0.x.

## ADR-026: Encryption by libsignal, with Post-Quantum Protection
**Date:** 2026-12-25
**Decision:** All private messages use libsignal 0.110.0: PQXDH for the first message, the Triple Ratchet after that.
**Why:** The encryption of version 0.x was home-made and used the same key and number more than once. libsignal is checked by many experts. Both parts mix X25519 with Kyber (ML-KEM), so an attacker must break both. This stops "record now, decrypt later".
**Cost:** The first packets are larger (about 1.8 KB of keys), so a QR code holds only the identity key, and the phones exchange the rest over the mesh. libsignal is under the AGPL-3.0, which the GPL-3.0 allows.
**Not chosen:** our own mix of X25519 and Kyber. It would be smaller, but nobody would have checked it.

## ADR-027: Identity, Receipts and Searches that Cannot Be Forged
**Date:** 2026-12-25
**Decision:**
- An ID is the first 16 bytes of SHA-256 over the identity key. A contact's key never changes.
- An invite holds a random token and works for 7 days. Somebody without a valid token becomes a request that the user must accept.
- Receipts are messages inside the encrypted session.
- Searches use SPAKE2. A guess needs a live exchange, and one search allows 32. A match is never "verified".

**Why:** The first and the last two points answer attacks that worked against version 0.x in our tests.

## ADR-028: Packets that Say Nothing
**Date:** 2026-12-25
**Decision:** A packet holds a version, an expiry hour, random-looking bytes, and nothing else. It has one of four sizes (1, 4, 16 or 64 KB). A phone finds its own packets by trying its keys.
**Why:** Who talks to whom can be more dangerous than the text. In version 0.x every phone in range could read both IDs.
**Cost:** Padding. A 20-letter message takes 1 KB or more. Bluetooth sends that in less than a second.

## ADR-029: Every Phone Carries Everything, for One Day
**Date:** 2026-12-25
**Decision:** Neighbours compare lists of packet IDs ("have" and "want") and copy what is missing. A packet lives 24 hours. The sender makes a new one until the message is confirmed, for up to 7 days. Limits for each link and for memory (16 MB) stop floods. Carried packets are only in memory.
**Why:** Smart routing needs readable addresses, and ADR-028 removes them. The old rules also did not work: in a test with the real code, carriers delivered 0 messages. Copying to everybody is simple, hard to disturb, and fast in small crowds.
**Cost:** It does not scale to thousands of phones in one place: each phone carries the traffic of all. A phone carries at most 4,096 packets, and at most 16 MB. After that, the neighbour that sent the most loses its oldest packet first.
**Links:** A phone changes its Bluetooth address about every 15 minutes, so one phone could fill all places. Each link starts with a random token that is renewed every 15 minutes. The same token twice means the same phone, and the apps close the second link.
**Known limit:** A neighbour can copy the token of another phone, or make many links with new tokens. The limits reduce the damage. They do not prevent it.

## ADR-030: Storage and App Lock
**Date:** 2026-12-25
**Decision:** The database key is 32 random bytes, protected by the Android Keystore or the iOS Keychain, never part of a backup. Codes are checked with Argon2id. After 5 wrong codes, each further one costs a waiting time (30 seconds, doubled each time, up to one hour). The user can add an erase code. It works during the wait too: its user is in danger. The lock itself needs only one code, so that it is easy to switch on. Fingerprint and face are off until the user switches them on.
**Why:** Version 0.x kept the password of the database in a plain settings file on Android.
**Known limit:** The code does not protect the database key, because Flare must receive messages while it is locked. For the same reason, a phone that is on protects less than a phone that is off.

## ADR-031: Groups Encrypt for Each Member
**Date:** 2026-12-25
**Decision:** A group message is encrypted once for each member, with the same sessions as direct messages. Up to 32 people. Only the creator changes the list.
**Why:** The old sender keys had no protection against a stolen key and no post-quantum part. With one packet for each member, a group looks like normal traffic.
**Cost:** 31 packets for a message in a full group.

## ADR-032: Releases and Install Kits
**Date:** 2026-12-25
**Decision:** The maintainer signs releases on their own computer. GitHub only tests and builds. A release is a ZIP for a USB stick with the signed app and a guide with pictures. The app can also send its own file to the next phone, with the sharing of the phone itself.
**Android:** Quick Share (Wi-Fi) sends the app file. Bluetooth sends a ZIP file, because the Bluetooth receiver of Android refuses app files. Flare has no Wi-Fi server of its own: that needs the internet permission (ADR-033).
**Why:** Version 0.x published a debug build. The key for that is not secret, so anybody could make a false update. A key on GitHub could be stolen together with the account.
**iPhone:** Apple allows only apps that an Apple account has signed. The iPhone kit holds an app without a signature, and the guide explains the limits. For AirDrop, the app makes such a file from itself. It removes the signature, because that holds the name of the Apple account.

## ADR-033: No Closed Libraries, No Internet Permission
**Date:** 2026-12-25
**Decision:** The Android app does not have the internet permission. ML Kit (Google) was replaced by ZXing for QR codes. The app does not read the contact list: the user picks one number in the contact list of the phone.
**Why:** ML Kit is closed and sends data about its use to Google. An app without the internet permission cannot leak to the internet, also not by mistake.
