<h1 align="center"><img src="docs/images/banner.svg" width="100%" alt="Flare"></h1>

<p align="center">
  <b>Encrypted messages without internet. From phone to phone, with Bluetooth.</b><br>
  No mobile network. No Wi-Fi. No server. No account. No phone number.
</p>

<p align="center">
  Android 8 or newer &nbsp;·&nbsp; iPhone with iOS 16 or newer &nbsp;·&nbsp; 7 languages &nbsp;·&nbsp; free and open source
</p>

<p align="center">
  <a href="#screenshots">Screenshots</a> &nbsp;·&nbsp;
  <a href="#how-a-message-travels">How it works</a> &nbsp;·&nbsp;
  <a href="#know-the-limits">Limits</a> &nbsp;·&nbsp;
  <a href="#install">Install</a> &nbsp;·&nbsp;
  <a href="SECURITY.md">Security</a> &nbsp;·&nbsp;
  <a href="docs/DEVELOPMENT_SETUP.md">Build</a>
</p>

Flare is for the moments when the network is gone: a storm, a power cut, a crowd, a shutdown, a mountain. It passes your message from phone to phone until it finds the right one.

> [!WARNING]
> **Do not use any version before 2.0.** Versions 0.x have serious security defects. An attacker can read messages without a key, write in the name of another person, and forge "delivered" marks. Delete the old app. Version 2 cannot read the old data and cannot talk to old versions. Details: [SECURITY.md](SECURITY.md).

> [!IMPORTANT]
> **Version 2.0.0 is a test version. It is not tested on real phones yet**, only on virtual ones. No independent expert has checked it. The design uses proven parts and has many tests, but only an outside audit can confirm it. Do not trust Flare with your life.

## What it does

- **Text, voice messages and photos**, with marks that show how far each message got: waiting, on its way, arrived, read.
- **Groups** of up to 32 people.
- **"Everybody nearby"**: a public channel. It is *not* encrypted, it shows your name, and phones carry it for a day, so people far away can read it too.
- **App lock** with a code, fingerprint or face. If you want, add an **erase code** that deletes everything at once.
- **Post-quantum encryption**: a recording made today stays secret, also if quantum computers come.
- **Give Flare to a friend**: the app sends its own install file to the next phone, by Wi-Fi, Bluetooth or AirDrop.
- **7 languages** on Android and iPhone: English, Hebrew, Arabic, Spanish, Russian, Chinese and Korean.

## Screenshots

The people and the messages are invented.

**Android**

| Chats | A chat | Phones in range | Give Flare to a friend |
|:---:|:---:|:---:|:---:|
| <img src="docs/images/android-chats.png" width="200" alt="Android: list of chats, with the number of phones in range"> | <img src="docs/images/android-chat.png" width="200" alt="Android: a chat with text and a voice message, in dark colours"> | <img src="docs/images/android-nearby.png" width="200" alt="Android: the page Nearby, with the phones in range and the carried messages"> | <img src="docs/images/android-share.png" width="200" alt="Android: page to send Flare by Wi-Fi or Bluetooth"> |

**iPhone**

| First page | A chat | App lock | Give Flare to a friend |
|:---:|:---:|:---:|:---:|
| <img src="docs/images/iphone-welcome.png" width="200" alt="iPhone: first page"> | <img src="docs/images/iphone-chat.png" width="200" alt="iPhone: a chat with a verified person, in dark colours"> | <img src="docs/images/iphone-lock.png" width="200" alt="iPhone: app lock"> | <img src="docs/images/iphone-share.png" width="200" alt="iPhone: page to send Flare by AirDrop"> |

## How a message travels

<img src="docs/images/journey.svg" width="100%" alt="You write a message. A stranger's phone gets it by Bluetooth and carries it, but cannot open it. Your friend's phone gets it by Bluetooth and opens it.">

1. Your phone encrypts the message. Only your friend's phone can open it.
2. Each phone in range takes a copy and carries it.
3. When a carrier comes near your friend, the message arrives. A receipt comes back the same way.

The phones in between cannot see the text, the sender or the receiver. All packets have one of four fixed sizes: a short text and a receipt look the same. A large packet is probably a photo or a voice message.

**Example:** you are at one end of a camp and your friend is at the other end, 300 metres away. One phone reaches about 10 to 50 metres. Ten people with Flare between you are enough, or one person who walks across.

**How long does it take?** We measured it with simulated crowds and the real core of Flare. The people walk around slowly, and one phone reaches 25 metres:

| Crowd | Half of the messages | 95 of 100 messages | Arrived |
|---|---|---|---|
| Festival: 150 people, 250 × 250 metres | under 1 minute | 4 minutes | 968 of 968 |
| Park: 24 people, 150 × 150 metres | 3 minutes | 11 minutes | 99 of 99 |
| Small town: 30 people, 700 × 700 metres | 33 minutes | 70 minutes | 287 of 287 |

This is a simulation, not the real world. Walls, pockets and sleeping phones make it slower.

## Know the limits

- **No live calls.** A message can wait for the next phone. A call cannot. You can send voice messages of up to 25 seconds.
- A message arrives **only if phones come near each other**. No people with Flare between you: no message.
- If a message does not arrive in 7 days, Flare stops and tells you.
- Somebody close to you with the right tools **can see that your phone uses Flare**. In some places that alone is a risk.
- Somebody who watches the radio around you all the time can see *when* your phone sends something new.
- An iPhone in your pocket, with Flare in the background, is hard to find for Android phones. This is a limit of Apple's Bluetooth. Android phones make the best carriers.
- The app lock protects against people who hold your phone. It does not protect against experts with a phone that is on. Switch the phone off when there is danger.
- The date and the time of your phone must be right. If they are wrong by more than 6 hours, messages do not arrive. Flare warns you.

The full list is in [SECURITY.md](SECURITY.md).

## Install

### Android 8 or newer

Get `Flare-2.0.0-Android.zip` from the [releases page](https://github.com/zivelo1/Flare/releases). It is the **install kit** of the test version. Unpack it on a USB stick and open `START-HERE.html`. The guide has pictures and works without internet, in all 7 languages.

You do not need Google Play or internet to install Flare.

*Watch:* Google plans to ask every maker of Android apps for their identity [from 2027](https://developer.android.com/developer-verification). Apps without that will need a waiting time of one day, or a computer.

### iPhone, iOS 16 or newer

Get `Flare-2.0.0-iPhone.zip` from the [releases page](https://github.com/zivelo1/Flare/releases). Apple does not let an iPhone install an app from a USB stick. The iPhone kit needs a computer, an Apple account and internet. With a free Apple account the app stops after 7 days. To start it again, you need the computer and internet again. So a free account is not enough for a long time without internet.

If you can choose, use an Android phone.

### From phone to phone

In Flare, open "Settings", then "Give Flare to a friend". No internet is necessary.

| From | How | What your friend does |
|---|---|---|
| Android to Android, **Wi-Fi** | Quick Share sends the app file | Opens the file and allows the installation |
| Android to Android, **Bluetooth** | Bluetooth sends a ZIP file, because Android refuses app files over Bluetooth | Opens the ZIP file, extracts the app, opens it |
| iPhone to iPhone or Mac, **AirDrop** | AirDrop sends the app file, without your name or signature | Needs a computer to install it, as in "iPhone" above |

An Android phone can give only the Android app, and an iPhone only the iPhone app.

## Add a person

| Way | Good for | How safe |
|---|---|---|
| **Scan the code** on their screen | You meet | Best. Flare marks the person as verified. |
| **Send an invite** with another app. It works for 7 days. | Friends far away | Compare the safety number, because the other app could change the invite. |
| **Secret phrase** that both of you type | Somebody in range, when you cannot scan | Good, if nobody can guess the phrase. Compare the safety number. |
| **Phone numbers**, both typed by both of you | You know each other's number | Weak: anybody who knows both numbers can answer. Compare the safety number. |

The phrase and the phone numbers never leave your phone, not even in a scrambled form.

## How the encryption works

Flare does not invent encryption. It uses [libsignal](https://github.com/signalapp/libsignal), the library of the Signal app: PQXDH for the first message and the Triple Ratchet after that. Both mix classical encryption (X25519) with post-quantum encryption (Kyber, now called ML-KEM). An attacker must break both. Around this, a second layer hides who writes to whom.

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the parts work together
- [docs/ARCHITECTURE_DECISIONS.md](docs/ARCHITECTURE_DECISIONS.md): why we chose them
- [docs/PROJECT_STATUS.md](docs/PROJECT_STATUS.md): what is tested, and what is not

## Build it yourself

[docs/DEVELOPMENT_SETUP.md](docs/DEVELOPMENT_SETUP.md) has all steps. The short form:

```bash
cd flare-core && cargo test
```

## Licence

Flare is free software under the [GNU General Public License, version 3](LICENSE). It contains libsignal, which is under the GNU **Affero** General Public License, version 3. If you run a changed Flare as a service for other people, the Affero licence asks you to give them your source code. Flare is not connected with Signal, and Signal has not approved it.
