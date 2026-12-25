#!/usr/bin/env bash
#
# Make the iPhone install kit: one ZIP with the app and a guide with pictures.
#
# Apple does not let an iPhone install an app from a USB stick. The app in this
# kit has no signature. A program on a computer must sign it with the Apple
# account of the person who installs it. The guide explains how.
#
# Needs: a Mac with Xcode 16 or newer, and scripts/build-ios.sh before this.

set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
VERSION="$(sed -nE 's/^MARKETING_VERSION = (.*)/\1/p' "${ROOT}/ios/Flare.xcconfig")"
NAME="Flare-${VERSION}-iPhone"
WORK="$(mktemp -d)"
trap 'rm -r "${WORK}"' EXIT

# Without debug data, the app holds no folder names of this computer.
xcodebuild build -quiet -project "${ROOT}/ios/Flare.xcodeproj" -scheme Flare -configuration Release \
    -sdk iphoneos -destination 'generic/platform=iOS' -derivedDataPath "${WORK}/build" \
    CODE_SIGNING_ALLOWED=NO GCC_GENERATE_DEBUGGING_SYMBOLS=NO \
    STRIP_INSTALLED_PRODUCT=YES DEPLOYMENT_POSTPROCESSING=YES

rm -rf "${ROOT}/dist/${NAME}" "${ROOT}/dist/${NAME}.zip"
mkdir -p "${ROOT}/dist/${NAME}" "${WORK}/Payload"
cp -R "${WORK}/build/Build/Products/Release-iphoneos/Flare.app" "${WORK}/Payload/"
(cd "${WORK}" && zip -qrX "${ROOT}/dist/${NAME}/Flare-${VERSION}.ipa" Payload)

cd "${ROOT}/dist/${NAME}"
cp "${ROOT}/LICENSE" LICENSE.txt
HASH="$(shasum -a 256 "Flare-${VERSION}.ipa" | cut -d ' ' -f 1)"
sed -e "s/@VERSION@/${VERSION}/g" -e "s/@SHA256@/${HASH}/g" "${ROOT}/kit/iphone.html" > START-HERE.html
cd ..
zip -qrX "${NAME}.zip" "${NAME}"
echo "Ready: ${ROOT}/dist/${NAME}.zip"
