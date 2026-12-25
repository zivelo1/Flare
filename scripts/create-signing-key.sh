#!/usr/bin/env bash
#
# Make the key that signs the Android releases. Do this once, on your own computer.
#
# The key proves that an update comes from you. If you lose it, nobody who has
# Flare can get an update. If somebody steals it, they can make a false update.
# Keep two copies (for example on two USB sticks), and keep the password apart.
#
# Needs: Java 17.

set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
FOLDER="${ROOT}/android/signing"
KEY=flare-release.p12
KEYTOOL="${JAVA_HOME:+${JAVA_HOME}/bin/}keytool"

[ ! -e "${FOLDER}/${KEY}" ] || { echo "There is a key already: ${FOLDER}/${KEY}" >&2; exit 1; }
umask 077
mkdir -p "${FOLDER}"
# iCloud must not copy the key to Apple, if this project is in a synced folder.
[ "$(uname -s)" != Darwin ] || xattr -w 'com.apple.fileprovider.ignore#P' 1 "${FOLDER}"
echo "Choose a long password. This window does not show it."
# No personal data: the name in the key is public in every copy of the app.
"${KEYTOOL}" -genkeypair -keystore "${FOLDER}/${KEY}" -storetype PKCS12 -alias flare \
    -keyalg RSA -keysize 4096 -sigalg SHA256withRSA -validity 10000 -dname "CN=Flare"
printf 'storeFile=%s\nkeyAlias=flare\n' "${KEY}" > "${FOLDER}/signing.properties"
echo "Done: ${FOLDER}/${KEY}. Git ignores this folder. Copy the key to two safe places now."
