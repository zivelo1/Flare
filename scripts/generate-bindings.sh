#!/usr/bin/env bash
#
# Write the Swift and Kotlin code that calls the Rust core.
# Run this after every change in flare-core/src/ffi.rs.

set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${ROOT}/flare-core"

cargo build --lib
TARGET_DIR="${CARGO_TARGET_DIR:-${ROOT}/flare-core/target}"
case "$(uname -s)" in
    Darwin) LIBRARY="${TARGET_DIR}/debug/libflare_core.dylib" ;;
    *)      LIBRARY="${TARGET_DIR}/debug/libflare_core.so" ;;
esac

bindgen() {
    cargo run --quiet --bin uniffi-bindgen generate --library "${LIBRARY}" --no-format \
        --language "$1" --out-dir "$2"
}
bindgen swift "${ROOT}/ios/FlareCore/Generated"
bindgen kotlin "${ROOT}/android/app/src/main/java"
