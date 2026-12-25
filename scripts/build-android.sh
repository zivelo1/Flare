#!/usr/bin/env bash
#
# Build the Rust core for Android and put it into the app.
#
#   scripts/build-android.sh              all phones (3 processor types)
#   scripts/build-android.sh arm64-v8a    only the ones you name
#
# Needs: Rust, protoc and the Android NDK. scripts/setup-android.sh gets the NDK.

set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-${ROOT}/flare-core/target}"
LIBRARIES="${ROOT}/android/app/src/main/jniLibs"

# The versions are set in one place: the Gradle file of the app.
gradle_value() { sed -nE "s/^ *$1 = \"?([0-9.]+)\"?.*/\1/p" "${ROOT}/android/app/build.gradle.kts"; }
NDK="${ANDROID_NDK_HOME:-${ANDROID_HOME:-${ROOT}/.toolchain/android-sdk}/ndk/$(gradle_value ndkVersion)}"
API="$(gradle_value minSdk)"
TOOLS="$(echo "${NDK}"/toolchains/llvm/prebuilt/*/bin)"
[ -x "${TOOLS}/llvm-ar" ] || { echo "No Android NDK in ${NDK}. Run scripts/setup-android.sh." >&2; exit 1; }

# Keep the folder names of this computer out of the app. The page size is for
# phones with 16 KB memory pages (Android 15 and later).
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=${ROOT}=flare --remap-path-prefix=${CARGO_HOME:-${HOME}/.cargo}=cargo --remap-path-prefix=${HOME}=home -C link-arg=-Wl,-z,max-page-size=16384"
# The build of OpenSSL looks for the compiler in PATH.
export PATH="${TOOLS}:${PATH}"

for abi in "${@:-arm64-v8a armeabi-v7a x86_64}"; do
    for one in ${abi}; do
        case "${one}" in
            arm64-v8a)   target=aarch64-linux-android   clang="aarch64-linux-android${API}-clang" ;;
            armeabi-v7a) target=armv7-linux-androideabi clang="armv7a-linux-androideabi${API}-clang" ;;
            x86_64)      target=x86_64-linux-android    clang="x86_64-linux-android${API}-clang" ;;
            *) echo "Unknown processor type: ${one}" >&2; exit 1 ;;
        esac
        name="${target//-/_}"
        upper="$(echo "${name}" | tr '[:lower:]' '[:upper:]')"
        export "CC_${name}=${TOOLS}/${clang}" "CXX_${name}=${TOOLS}/${clang}++" "AR_${name}=${TOOLS}/llvm-ar" \
            "RANLIB_${name}=${TOOLS}/llvm-ranlib" "CARGO_TARGET_${upper}_LINKER=${TOOLS}/${clang}"
        (cd "${ROOT}/flare-core" && cargo build --lib --release --target "${target}")
        mkdir -p "${LIBRARIES}/${one}"
        cp "${TARGET_DIR}/${target}/release/libflare_core.so" "${LIBRARIES}/${one}/"
        # OpenSSL writes its build folder into the library, and cannot be told
        # not to. Write over it with text of the same length.
        FOLDERS="${TARGET_DIR}:${NDK}:${ROOT}:${HOME}" perl -0777 -pi -e \
            'for my $f (split /:/, $ENV{FOLDERS}) { s{\Q$f\E}{"/" . "x" x (length($f) - 1)}ge }' \
            "${LIBRARIES}/${one}/libflare_core.so"
    done
done
