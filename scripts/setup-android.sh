#!/usr/bin/env bash
#
# Get the Android SDK and NDK. Everything goes into one folder, .toolchain/android-sdk
# (or ANDROID_HOME, if it is set). To remove it, delete that folder.
#
#   scripts/setup-android.sh              what a build needs
#   scripts/setup-android.sh --emulator   also a virtual phone
#
# Google shows its licence. Read it, and type "y" only if you agree.
# Needs: Java 17.

set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SDK="${ANDROID_HOME:-${ROOT}/.toolchain/android-sdk}"
MANAGER="${SDK}/cmdline-tools/latest/bin/sdkmanager"
gradle_value() { sed -nE "s/^ *$1 = \"?([0-9.]+)\"?.*/\1/p" "${ROOT}/android/app/build.gradle.kts"; }

# Version 19.0. The checksums come from Google's own list,
# https://dl.google.com/android/repository/repository2-3.xml (it has only SHA-1).
case "$(uname -s)" in
    Darwin) FILE=commandlinetools-mac-13114758_latest.zip SHA1=c3e06a1959762e89167d1cbaa988605f6f7c1d24 ;;
    Linux)  FILE=commandlinetools-linux-13114758_latest.zip SHA1=5fdcc763663eefb86a5b8879697aa6088b041e70 ;;
    *) echo "This script works on macOS and Linux." >&2; exit 1 ;;
esac

if [ ! -x "${MANAGER}" ]; then
    WORK="$(mktemp -d)"
    trap 'rm -r "${WORK}"' EXIT
    curl -fL --proto '=https' -o "${WORK}/${FILE}" "https://dl.google.com/android/repository/${FILE}"
    echo "${SHA1}  ${WORK}/${FILE}" | shasum -a 1 -c -
    unzip -q "${WORK}/${FILE}" -d "${WORK}"
    mkdir -p "${SDK}/cmdline-tools"
    mv "${WORK}/cmdline-tools" "${SDK}/cmdline-tools/latest"
fi

PACKAGES=(platform-tools "platforms;android-$(gradle_value compileSdk)" "build-tools;$(gradle_value buildToolsVersion)"
    "ndk;$(gradle_value ndkVersion)")
if [ "${1:-}" = --emulator ]; then
    case "$(uname -m)" in arm64 | aarch64) abi=arm64-v8a ;; *) abi=x86_64 ;; esac
    PACKAGES+=(emulator "system-images;android-$(gradle_value compileSdk);google_apis;${abi}")
fi
"${MANAGER}" --sdk_root="${SDK}" "${PACKAGES[@]}"

echo "sdk.dir=${SDK}" > "${ROOT}/android/local.properties"
echo "Ready. The Android SDK is in ${SDK}."
