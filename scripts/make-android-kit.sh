#!/usr/bin/env bash
#
# Make the Android install kit: one ZIP for a USB stick, with the signed app and
# a guide with pictures.
#
#   scripts/build-android.sh       (first: the Rust core)
#   scripts/make-android-kit.sh    asks for the password of the signing key
#
# Needs: Java 17, the Android SDK (scripts/setup-android.sh) and the signing key
# (scripts/create-signing-key.sh).

set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
gradle_value() { sed -nE "s/^ *$1 = \"?([0-9.]+)\"?.*/\1/p" "${ROOT}/android/app/build.gradle.kts"; }
VERSION="$(gradle_value versionName)"
SDK="${ANDROID_HOME:-${ROOT}/.toolchain/android-sdk}"
NAME="Flare-${VERSION}-Android"

[ -f "${ROOT}/android/signing/signing.properties" ] || {
    echo "No signing key. Run scripts/create-signing-key.sh first." >&2
    exit 1
}
for abi in arm64-v8a armeabi-v7a x86_64; do
    [ -f "${ROOT}/android/app/src/main/jniLibs/${abi}/libflare_core.so" ] || {
        echo "No Rust core for ${abi}. Run scripts/build-android.sh first." >&2
        exit 1
    }
done
if [ -z "${FLARE_SIGNING_PASSWORD:-}" ]; then
    read -rsp "Password of the signing key: " FLARE_SIGNING_PASSWORD
    echo
fi
export FLARE_SIGNING_PASSWORD

# No daemon: it would keep the password in memory after the build.
(cd "${ROOT}/android" && ./gradlew --no-daemon --quiet lintRelease assembleRelease)
APK="${ROOT}/android/app/build/outputs/apk/release/app-release.apk"
SIGNER="$("${SDK}/build-tools/$(gradle_value buildToolsVersion)/apksigner" verify --print-certs "${APK}" |
    sed -n 's/^Signer #1 certificate SHA-256 digest: //p')"
[ -n "${SIGNER}" ] || { echo "The app is not signed." >&2; exit 1; }

rm -rf "${ROOT}/dist/${NAME}" "${ROOT}/dist/${NAME}.zip"
mkdir -p "${ROOT}/dist/${NAME}"
cd "${ROOT}/dist/${NAME}"
cp "${APK}" "Flare-${VERSION}.apk"
cp "${ROOT}/LICENSE" LICENSE.txt
HASH="$(shasum -a 256 "Flare-${VERSION}.apk" | cut -d ' ' -f 1)"
sed -e "s/@VERSION@/${VERSION}/g" -e "s/@SHA256@/${HASH}/g" -e "s/@SIGNER@/${SIGNER}/g" \
    "${ROOT}/kit/android.html" > START-HERE.html
cd ..
zip -qrX "${NAME}.zip" "${NAME}"
echo "Ready: ${ROOT}/dist/${NAME}.zip"
echo "SHA-256 of the app: ${HASH}"
