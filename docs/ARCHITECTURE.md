<img src="images/logo.svg" width="72" align="right" alt="">

# How Flare works

Decisions and reasons are in [ARCHITECTURE_DECISIONS.md](ARCHITECTURE_DECISIONS.md). Limits are in [SECURITY.md](../SECURITY.md).

## The parts

```mermaid
graph TB
    subgraph app["Android app (Kotlin) or iPhone app (Swift)"]
        UI["Screens"] --> STORE["FlareStore: one connection to the core"]
        RADIO["Bluetooth, and Wi-Fi between iPhones"] --> MESH["Mesh: moves bytes, never reads them"]
    end
    subgraph core["flare-core (Rust, the same on both)"]
        NODE["node: contacts, messages, groups, searches"]
        CRYPTO["crypto: libsignal, outer layer, codes"]
        PROTOCOL["protocol: invites and content"]
        LINKS["mesh: links, pieces, packets we carry"]
        DB[("storage: encrypted database")]
        POWER["power: how often to search"]
    end
    STORE --> NODE
    MESH --> NODE
    NODE --> CRYPTO & PROTOCOL & LINKS & DB & POWER
```

The apps have no encryption and no rules of their own. They ask the core `nextPiece` until it returns nothing, send each piece, and give everything they receive to `receive`.

## A message, from your thumb to your friend

```mermaid
sequenceDiagram
    participant You as Your phone
    participant C as A carrier
    participant F as Your friend's phone
    You->>You: Compress, then encrypt with libsignal
    You->>You: Seal: hide sender, receiver and type, fill up to a fixed size
    You->>C: "I have packet 7f3a…"
    C->>You: "I want it"
    You->>C: The packet, in pieces
    Note over C: Tries its own keys. None fits. Carries the packet for up to 24 hours.
    C->>F: The packet
    F->>F: One key fits. Open, decrypt, save, show.
    F-->>C: Receipt (looks like every other packet)
    C-->>You: Receipt. The message is marked "arrived".
```

If no receipt comes, the sender encrypts the message again and makes a new packet after the old one expires. After 7 days the message is marked as failed.

- **"On its way"** means: a whole packet has left this phone. It is not a promise that somebody carries it.
- **"Arrived"** means: the other phone could open it, and shows it.
- After the receipt, the sender's phone carries its own packet like every other one. If it dropped the packet, a neighbour could see whose it was.
- If two phones lose their common session, for example after one of them erased its data, a new scan of the code starts a new one. A session without any answer for 13 days starts again by itself.

Packets of up to 4 KB are sent at once. Only larger ones are offered first.

## What a carrier sees

```
version (1) | expiry hour (4) | one-time key (32) | check (16) | random-looking bytes
```

A packet is always 1,024, 4,096, 16,384 or 65,536 bytes. There are three ways to seal it:

| Seal | Used for | Who can open it |
|---|---|---|
| Pair | All messages between contacts | The contact. The key was exchanged inside the encrypted session. |
| Hello | The first packet to a person | The owner of the identity key |
| Public | "Everybody nearby" and searches | Everybody. Broadcasts are signed, with the name and the ID of the writer. Searches show nothing about the phrase. |

A carrier can see whether a packet is public. It cannot tell "pair" from "hello".

## Two layers of encryption

```mermaid
graph LR
    T["Text"] --> Z["Compress"] --> S["libsignal<br/>PQXDH, then Triple Ratchet<br/>X25519 + Kyber"] --> O["Outer layer<br/>AES-256-GCM, key from HKDF"] --> P["Packet of a fixed size"]
```

- **Inner layer:** protects the content. A new key for each message, deleted after use.
- **Outer layer:** protects who, for whom, and what kind. Its keys change every 2 days, and travel inside the inner layer.

## Add a person

```mermaid
flowchart TD
    A{"How?"} -->|"Scan the code"| T["Invite with a valid token"]
    A -->|"Invite by another app"| T
    A -->|"Phrase or phone numbers"| S["SPAKE2 search, 24 hours"] --> M{"Same phrase?"}
    M -->|no| N["Nothing happens. One of 32 attempts is used."]
    M -->|yes| T
    T --> H["Signed hello with the keys"] --> V{"Token valid?"}
    V -->|yes| C["Contact on both phones"]
    V -->|no| R["Request: the user accepts or declines"]
    C --> Q{"Scanned in person?"}
    Q -->|yes| OK["Verified"]
    Q -->|no| CMP["Compare the safety number"]
```

## Groups

The creator owns the list of members and sends it to each of them. Each message is encrypted once for each member. A member who gets a message before the list keeps it until the list arrives. Somebody who left the group, or was removed, gets an empty list as the answer.

## Links between phones

- Bluetooth Low Energy. Each phone offers a service and also searches for others. Up to 32 links in the core; phones often allow fewer.
- A link starts with a random token. It is renewed every 15 minutes, together with the Bluetooth address. It cannot be used to follow a phone.
- A phone that does not answer for 10 seconds loses its link. The systems themselves wait 30 seconds, and Android lets new links wait too. Android then calls again after 3 seconds, not sooner, because the old radio link must close first.
- Android calls one phone at a time, and gives each call 5 seconds. In our tests with virtual phones, Android often lost one of the answers when the app made two calls together.
- The same token on two links means the same phone. The app that opened the second link closes it.
- Between iPhones there is also Wi-Fi (Apple's Multipeer Connectivity). Each pair of phones has a session of its own, and only one of the two calls. If one session breaks, the others stay.
- Limits in a minute: 2 MB from each Bluetooth link and 8 MB from all of them, 20 MB from each Wi-Fi link and 60 MB from all of them. When the total is used up, each link may still use an equal share, so one loud neighbour cannot silence the others.
- Memory: 4,096 carried packets, and at most 16 MB.
- Packets with an impossible time are refused. After three in a row, Flare tells the user to check the clock.

## Save battery

| Level | When | Search |
|---|---|---|
| High | Data is moving, battery above 30 % | All the time, at most 30 seconds, then 30 seconds of Balanced |
| Balanced | Normal | A quarter of the time |
| Low power | No phone seen for 60 seconds | 5 seconds, then 25 seconds pause |
| Ultra low | Battery under 15 %, or "Save battery" is on | 3 seconds, then 57 seconds pause |

Two differences in the apps:

- **Android, Low power:** no pauses. Android's own low-power search rests by itself.
- **iPhone, in the background:** no pauses. iOS itself decides how often it searches.

## On the phone

- **Database:** SQLCipher. The key is random, and the Android Keystore or the iOS Keychain protects it. It is not in backups.
- **Carried packets:** only in memory. A phone that is switched off holds nothing of other people.
- **App lock:** Argon2id, waiting times after wrong codes. The wait uses the time since the phone started, so a changed date does not end it. The erase code is a choice of the user. It deletes the database and its key, and works during the wait too.
- **Received photos:** only JPEG, opened at a limited size. The app opens a sound file only when the user taps it.
