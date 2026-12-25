#!/usr/bin/env bash
#
# Test the file that "Give Flare to a friend" makes on an iPhone. The test
# changes an app in the way an installer does, and then looks for the traces.
#
# Usage: ios/tests/app-copy.sh path/to/Flare.app
# The app must be a Release build for an iPhone.

set -euo pipefail
SOURCES="$(cd "$(dirname "${BASH_SOURCE[0]}")/../Flare/Sources/Util" && pwd)"
TESTS="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TRACE="trace-of-the-owner"
WORK="$(mktemp -d)"
trap 'rm -r "${WORK}"' EXIT
fail() { echo "FAILED   $1" >&2; exit 1; }

# Without the marks of macOS: codesign refuses them.
cp -RX "$1" "${WORK}/Flare.app"
APP="${WORK}/Flare.app"
echo "${TRACE}" > "${APP}/embedded.mobileprovision"
plutil -replace CFBundleIdentifier -string "com.flare.mesh.${TRACE}" "${APP}/Info.plist"
plutil -insert ALTDeviceID -string "${TRACE}" "${APP}/Info.plist"
codesign --force --sign - --identifier "${TRACE}" "${APP}"
grep -aq "${TRACE}" "${APP}/Flare" || fail "the test program holds no trace"

cp "${TESTS}/app-copy.swift" "${WORK}/main.swift"
swiftc -swift-version 5 -warnings-as-errors -o "${WORK}/test" "${WORK}/main.swift" \
    "${SOURCES}/AppCopy.swift" "${SOURCES}/ProgramFile.swift"
"${WORK}/test" "${WORK}"

mkdir "${WORK}/copy"
unzip -q "${WORK}/copy.ipa" -d "${WORK}/copy"
COPY="${WORK}/copy/Payload/Flare.app"
[ -d "${COPY}" ] || fail "the copy has the wrong folders"
if grep -raq "${TRACE}" "${WORK}/copy"; then fail "the copy holds a trace of the owner"; fi
echo "ok       no trace of the owner in the copy"
diff -r "$1" "${COPY}" -x Flare -x Info.plist || fail "the copy differs from the original app"
# The order inside this file may change, but not the values. Only the name can:
# the builder of the app may use a name of their own.
values() { plutil -replace CFBundleIdentifier -string com.flare.mesh -o - "$1/Info.plist" | plutil -convert xml1 -o - -; }
diff <(values "$1") <(plutil -convert xml1 -o - "${COPY}/Info.plist") || fail "the copy has another Info.plist"
echo "ok       all other parts are the same as in the original app"
[ -x "${COPY}/Flare" ] || fail "the program cannot be started"
codesign --force --sign - "${COPY}"
codesign --verify --strict "${COPY}" || fail "the copy cannot be signed again"
echo "ok       another person can sign the copy"
