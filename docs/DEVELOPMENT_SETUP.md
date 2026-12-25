# Build Flare

## What you need

| For | Tools |
|---|---|
| Core | [rustup](https://rustup.rs) (it gets Rust 1.94.0 by itself) and `protoc` (macOS: `brew install protobuf`, Ubuntu: `apt install protobuf-compiler`) |
| Android app | also Java 17. `scripts/setup-android.sh` gets the Android SDK and NDK. |
| iPhone app | also a Mac with Xcode 16 or newer |

## Core

```bash
cd flare-core
cargo test
```

The tests include crowds of simulated phones: people walk, links break, phones restart and clocks are wrong. The long crowds take about 10 minutes. Run them after each change in `src/mesh` or `src/node`:

```bash
CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_OPT_LEVEL=3 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
  cargo test --release --test simulation -- --include-ignored --nocapture
```

After each change in `src/ffi.rs`, write the Swift and Kotlin code again:

```bash
scripts/generate-bindings.sh
```

## Android

```bash
scripts/setup-android.sh
```

This puts the Android SDK (about 3 GB) into `.toolchain/android-sdk`, and nothing anywhere else. Google shows its licence. Read it before you type "y". To remove everything, delete the folder. If you already have an SDK, set `ANDROID_HOME`.

```bash
scripts/build-android.sh
```

```bash
cd android && ./gradlew assembleDebug
```

The app is in `android/app/build/outputs/apk/debug/`. To install it with a cable: `adb install <file>`. The debug app can be on a phone together with the normal one.

## iPhone

```bash
scripts/build-ios.sh
```

Then open `ios/Flare.xcodeproj` in Xcode. For a real iPhone:

1. Make the file `ios/Local.xcconfig` with your team, for example `DEVELOPMENT_TEAM = ABCDE12345`. Git ignores it. Xcode shows the team under Settings, Accounts.
2. If Xcode says that the name `com.flare.mesh` is taken, add a line `PRODUCT_BUNDLE_IDENTIFIER = ` with a name of your own.
3. Connect the iPhone, choose it in Xcode, and press Run.

With a free Apple account the app stops after 7 days. The simulator has no Bluetooth.

"Give Flare to a friend" sends a copy of the app without the owner's signature. After a change in `AppCopy.swift` or `ProgramFile.swift`, test it with a Release build for iPhones:

```bash
ios/tests/app-copy.sh path/to/Release-iphoneos/Flare.app
```

## Logo and graphics

One script draws the logo, the app icons and the pictures of the README from one definition. Do not edit those files by hand.

```bash
python3 scripts/make-graphics.py
```

It needs `rsvg-convert` and `magick` (macOS: `brew install librsvg imagemagick`). GitHub shows `docs/images/social-preview.png` in links only after the owner uploads it: repository Settings, General, "Social preview".

## Release

Only the maintainer can do this. The key never goes to GitHub.

1. Once: `scripts/create-signing-key.sh`. Keep two copies of the key, and keep the password apart. **Without the key, nobody can ever update the app.** On a Mac, iCloud may copy the "Documents" folder to Apple. The script excludes the folder of the key. Check it: the folder `android/signing` must not show a cloud symbol in the Finder.
2. Raise `versionCode` and `versionName` in `android/app/build.gradle.kts`, and both versions in `ios/Flare.xcconfig`.
3. Run the checks in [CONTRIBUTING.md](../CONTRIBUTING.md).
4. `scripts/build-android.sh`, then `scripts/make-android-kit.sh`. It asks for the password.
5. `scripts/build-ios.sh`, then `scripts/make-iphone-kit.sh`.
6. Install both kits on real phones and send a message.
7. Publish the ZIP files from `dist/`, and write the SHA-256 numbers into the text of the release.

## Folders

```
flare-core/   Rust: encryption, contacts, messages, mesh, database
  src/        crypto, protocol, node, mesh, storage, power, ffi.rs
  tests/      all tests
android/      Android app
ios/          iPhone app
kit/          guides with pictures for the install kits
scripts/      build, setup, signing key, install kits
docs/         these documents
```

`requirements.txt` lists Python tools of the maintainer. A build does not need them.
