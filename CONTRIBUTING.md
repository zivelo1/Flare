# Contribute to Flare

Thank you. Flare helps people to talk when the network is down.

## Report a problem

- **Security problem:** do not open a public issue. See [SECURITY.md](SECURITY.md).
- **Other problem:** open an [issue](https://github.com/zivelo1/Flare/issues). Do not include names, messages, codes or safety numbers in pictures.

## Change the code

1. Make a branch from `main`.
2. Build it: [docs/DEVELOPMENT_SETUP.md](docs/DEVELOPMENT_SETUP.md).
3. Add a test in `flare-core/tests/` for each change of behaviour. Test the failure too. After a change in the mesh, also run the [long crowds](docs/DEVELOPMENT_SETUP.md#core).
4. Run the checks:

   ```bash
   cd flare-core && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
   cd ../android && ./gradlew lintRelease assembleDebug
   ```

5. Open a pull request.

## Rules

- **Do not invent encryption.** Use libsignal and the other libraries we have. Explain each change in `flare-core/src/crypto/` and `flare-core/src/protocol/` in the pull request.
- **The core decides, the apps show.** Encryption, contacts, groups and delivery are in Rust. The apps move bytes and draw screens.
- **No fixed values in the code.** They go into `config.rs` (core), `Constants.kt` (Android) or `Constants.swift` (iPhone).
- **No warnings.** All three builds stop on a warning.
- **No secrets in logs:** no text, name, key, ID or phone number.
- **No new library without a reason.** Each one is a new risk. Libraries that send data to a company are not accepted.
- **Comments say why**, not what.

## Translate

Both apps have 7 languages. The texts of the Android app are in `android/app/src/main/res/values*/strings.xml`. The texts of the iPhone app are in `ios/Flare/Resources/*.xcstrings`; Xcode shows them as a table. Hebrew, Arabic, Farsi, Spanish, Russian, Chinese and Korean **are not yet checked by native speakers**. Corrections are very welcome.

For a new language:

1. Android: add a `values-<code>/strings.xml`, a line in `res/xml/languages.xml`, a line in `Constants.LANGUAGES`, and the code in `resourceConfigurations` in `app/build.gradle.kts`.
2. iPhone: add the language in Xcode (project, "Localizations"), and fill both `.xcstrings` files.
3. Install kits: add a section in `kit/android.html` and `kit/iphone.html`.

The people who use Flare are not technical, and may be afraid. Use short sentences and common words. Say what to do, not only what went wrong.

## Be kind

Respect other people. We do not accept harassment or discrimination.

## Licence

Your contribution is under the [GNU General Public License, version 3](LICENSE).
