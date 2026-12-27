# Project status

Last update: 27 December 2026. Version 2.0.0 is published as a **test version**. It is not tested on real phones yet.

## In short

Version 2 is a new start. The core, the encryption, both apps and the format on the air were written again, because version 0.x had serious security defects ([SECURITY.md](../SECURITY.md)).

| Part | State |
|---|---|
| Rust core | Complete. 128 tests pass, and 4 long simulations of crowds. |
| iPhone app | Complete. Tried on two virtual iPhones that talk by Wi-Fi. The simulator has no Bluetooth. |
| Android app | Complete. Tried on three virtual phones with virtual Bluetooth. |
| Android install kit | Complete, with the real signature. The signed app was installed on two virtual phones: they found each other, added a person, and messages arrived in both directions. |
| iPhone install kit | Script and guide ready. An installation with a signing program was not tried. |
| Live calls | Not possible: a call cannot wait for the next phone. Voice messages work. |
| Languages | 7 in both apps and both kits. Not checked by native speakers. |
| Outside security audit | **Not done. Strongly recommended before people depend on Flare.** |

## What the tests prove

All tests use the real core with its real settings. Phones are simulated in memory, without radio.

- Messages, photos, voice messages, receipts and group messages arrive, also over carriers, after a restart, and over links that lose pieces.
- 12 phones in a ring, each linked only to its neighbours, deliver everything.
- The first message uses Kyber-1024, and every message uses the post-quantum ratchet.
- Forged, changed and repeated packets are refused. Carriers see no names, IDs or text.
- About 50,000 damaged inputs (packets, pieces, invites) cause no crash.
- A wrong database key is an error, and the file stays. Nothing readable is on the disk.

## Crowds

[simulation.rs](../flare-core/tests/simulation.rs) runs crowds of simulated people. They walk at 1 metre per second, one phone reaches 25 metres, links break in the middle, phones restart, and clocks are wrong by up to 10 minutes. Every message must arrive exactly once.

| Crowd | Arrived | Half after | 95 % after | Last after |
|---|---|---|---|---|
| Park, 24 people, 6 hours | 99 of 99 | 3 min | 11 min | |
| 20 different parks | 1,798 of 1,798 | | | |
| Festival, 150 people, 10 hours, 71 restarts | 968 of 968 | under 1 min | 4 min | 11 min |
| Small town, 30 people, 3 days, 513 restarts | 287 of 287 | 33 min | 70 min | 119 min |
| Park with 4 attackers who flood it, 6 hours | **72 of 82** | 45 min | | |

The last line shows a limit: attackers can slow the mesh down. In the festival a phone carried at most 4.6 MB for others.

## Review of our own code

In December 2026 the new code had a review whose only task was to find defects. All findings were fixed in the core and in both apps. 33 tests in [regressions.rs](../flare-core/tests/regressions.rs) keep the defects of the core away. This review does not replace an outside audit.

## What was tried on virtual phones

**Three Android phones** (Android 15, virtual Bluetooth), December 2026:

- Add a person with the code on the screen. Text, photo, voice message, group of three, public message. All arrived, with receipts.
- A message to a friend out of range waits, and arrives later. This also works after both apps were stopped.
- A stranger's phone carries a message and its receipt between two friends who are never in range of each other.
- Search with a shared phrase, safety numbers, Bluetooth off, permissions refused.
- App lock: wrong codes, the waiting time (also after a restart of the app), and the erase code, also during the wait.
- 20,000 random taps on two phones: no crash, no hang, no lost data.
- All pages on a small phone (360 × 640) with large text.
- Hebrew, Russian and Chinese on the screen, light and dark colours.
- Two phones connected in 3 to 4 seconds in 9 of 10 starts. One start took 33 seconds. This test is older than the correction below.
- Three phones that start in the same moment. This test found a defect: Flare called two phones together, and Android lost one of the answers. Now Flare calls one phone at a time.

  | Each phone saw both others | Before | After |
  |---|---|---|
  | within 4 seconds | 4 of 18 starts | 10 of 22 starts |
  | within 18 seconds | 11 of 18 | 18 of 22 |
  | not within 60 seconds | 2 of 18 | 4 of 22 |

- **Open point:** in the 4 bad starts, one or two phones counted one phone too few for more than a minute. In the records that we read, two phones called the third one in the same moment. Both got a link, but the radio of the third phone reported only one. In one such case we sent a message in each direction, and both arrived. We do not know if real phones do this. Test it on three real phones.

**Two iPhones** (iOS 18.6 and iOS 27, by Wi-Fi):

- Add a person, messages in both directions, a group, leave and delete the group, delete a person.
- The link came back after each of 6 stops of an app.
- App lock, erase code, "Erase all data". Hebrew and Arabic on the screen.

## What is not tested

- **Real phones.** Version 2 has not run on two real phones with Bluetooth yet. This is the next step.
- Messages while the phone sleeps for hours, and the search in the background on Android 10 and 11.
- Voice recording and the camera on an iPhone.
- Spanish and Korean on the screen.
- Range, speed and battery use. The numbers in the documents (10 to 50 metres) are typical for Bluetooth and were not measured with version 2.
- Real crowds. The crowds above are simulated.
- Android phone to iPhone, and iPhone to iPhone by Bluetooth.
- An update from one signed version to the next.

## Next steps

1. Test on real phones: two Android phones, two iPhones, one of each.
2. Install the signed kit from a USB stick.
3. Outside security audit.
4. First release without the words "test version". The old 0.x files are withdrawn.
5. Native speakers check the translations.

Ideas for later: a small calculation for each new packet, so that flooding becomes expensive for attackers; a "hold and speak" button for people in range.

## Removed since 0.9.8

| Removed | Why |
|---|---|
| "Duress passphrase" | It never worked |
| Import of the whole contact list | It exposed all numbers. The user now picks one number. |
| ML Kit (Google) for QR codes | Closed, and sends data about its use. ZXing does the same work. |
| Wi-Fi Direct on Android | Not finished, and it needed a confirmation for each connection |
| App file over the mesh | Not connected to the app. Sharing uses Quick Share, Bluetooth or AirDrop. |
| Neighbourhood filter, spray routing, sender keys | Replaced ([decisions 26 to 33](ARCHITECTURE_DECISIONS.md)) |

The history of version 0.x is in Git.
