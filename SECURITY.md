# Security

## Report a problem

Flare is made for people in danger. **Do not open a public issue for a security problem.** Use GitHub's private form: [Security tab](https://github.com/zivelo1/Flare/security) → "Report a vulnerability".

Please write what an attacker can do, and the steps to repeat it. We try to answer in two days and to give a first judgement in one week.

## Versions

| Version | Use it? |
|---|---|
| 2.x | Yes, with the limits below. No independent audit yet. |
| 0.x | **No. Delete it.** |

What was wrong in 0.x. We confirmed the first four points by attacking the real code:

- Every message to the same person used the same key and number. This let an attacker recover messages without the key.
- The ID of a person was not tied to their keys, so an attacker could write in their name.
- Anybody could forge a "delivered" mark. Carriers then deleted the real message.
- An attacker could take over a search with a shared phrase, without the phrase.

We found the other points by reading the code:

- Every phone in range could read the permanent IDs of sender and receiver.
- Android kept the password of the database in a plain settings file, and the erase code did not delete it.
- The "duress passphrase" never worked. It was removed. The erase code stays and now deletes everything.
- The public install file was a debug version, signed with a key that is not secret.
- Messages did not travel over other phones, and messages to a person out of range were never sent. The app still showed "Sent".

## What version 2 protects

| Attack | Protection |
|---|---|
| Somebody records all radio traffic | Text, sender, receiver and type of message are encrypted. Packets have one of four fixed sizes. |
| Somebody records today and has a quantum computer later | Message content stays secret: ML-KEM is mixed into the first message and into later keys. See limit 1. |
| Somebody steals a phone's keys | Older messages stay secret (keys are deleted after use). Later messages become secret again after both people write. |
| Somebody changes, repeats or invents packets | Refused. Each message is tied to the sender's identity key. |
| Somebody pretends to be your contact | A contact's key can never change. A new key is a new person, with no "verified" mark. |
| Somebody guesses a search phrase | Each guess needs a live exchange with your phone, and one search allows 32 in total. |
| Somebody floods the mesh | Limits for each link, for all links together, for memory and for the number of links. Second links to the same phone are closed. |
| Somebody takes a phone that is off | The database is encrypted. Its key is in the Android Keystore or the iOS Keychain and cannot leave the phone. See limit 8 for a phone that is on. |

## What it does not protect (known limits)

1. The **first packet** to a new person hides *who* the sender is only with classical encryption (X25519). A quantum computer could later show who added whom. The content stays secret.
2. **Timing and size.** Somebody who watches the radio around you can see that your phone was the first to send a packet. After a start, Flare first offers its own packets, because carried packets are only in memory. The size shows if a packet can be a photo or a voice message.
3. **Presence.** Somebody near you can see that a phone runs Flare.
4. **Searches.** An attacker in range can use up the 32 attempts of a search. Then the search ends without a match. The same happens in a crowd where more than about 32 people search at the same time.
5. **Phone numbers.** Anybody who knows both numbers can answer the search. Flare never marks such a match as verified.
6. **Carriers** keep a packet until it expires (24 hours), also after it was delivered.
7. **"Everybody nearby"** is public and not encrypted. Phones carry these messages for 24 hours, so people far away can read them too. Each one shows your name and your permanent Flare ID, so all your public messages can be connected with each other.
8. **A phone that is on**, also with a locked screen. Flare must receive messages while the phone is locked, so the database key is in use. The app lock protects the screen. It is not part of the database key. Somebody who controls the phone itself can read what is on it. A phone that is switched off protects more.
9. **The install file.** Compare its SHA-256 with a second source before you trust it.
10. **Attackers in range can disturb.** They can block the radio, pretend to be many phones and take the places for links, or copy the random name of a link, so that a phone closes the wrong one. They cannot read or change messages in this way. Messages wait, and go out when the attacker is gone. Rubbish packets look like real ones, so attackers can also slow the mesh down. In a simulated park with 24 people, 4 attackers sent as much rubbish as they could: 72 of 82 messages arrived in 6 hours, half of them after 45 minutes. Without attackers all arrive, half of them after 3 minutes.
11. **The clock.** Phones refuse packets with an impossible time. A phone whose clock is wrong by more than 6 hours cannot exchange messages. Flare shows a warning.

## In scope for reports

Everything in this repository: encryption, identity, privacy of who talks to whom, Bluetooth and Wi-Fi links, storage, app lock, erase code, install kits and the build process.
