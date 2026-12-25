#!/usr/bin/env bash
#
# Build the Rust core for iPhones and for the simulator, and pack both into
# ios/FlareCore/FlareCore.xcframework. Run this before you open the Xcode project.
#
# Needs: Xcode 16 or newer, Rust with the two targets below, and protoc.

set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-${ROOT}/flare-core/target}"
OUT="${ROOT}/ios/FlareCore/FlareCore.xcframework"
TARGETS=(aarch64-apple-ios aarch64-apple-ios-sim)

# Keep the folder names of this computer out of the app.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=${ROOT}=flare --remap-path-prefix=${CARGO_HOME:-${HOME}/.cargo}=cargo --remap-path-prefix=${HOME}=home"
export IPHONEOS_DEPLOYMENT_TARGET=16.0

HEADERS="$(mktemp -d)"
trap 'rm -r "${HEADERS}"' EXIT
cp "${ROOT}/ios/FlareCore/Generated/flare_coreFFI.h" "${HEADERS}/"
cp "${ROOT}/ios/FlareCore/Generated/flare_coreFFI.modulemap" "${HEADERS}/module.modulemap"

ARGUMENTS=()
for target in "${TARGETS[@]}"; do
    (cd "${ROOT}/flare-core" && cargo build --lib --release --target "${target}")
    ARGUMENTS+=(-library "${TARGET_DIR}/${target}/release/libflare_core.a" -headers "${HEADERS}")
done

rm -rf "${OUT}"
xcodebuild -create-xcframework "${ARGUMENTS[@]}" -output "${OUT}"
