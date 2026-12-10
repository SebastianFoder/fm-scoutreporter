#!/bin/sh
# Start a build of the app with its own data folder and a command file (needs the `automation`
# feature), for tests and screenshots. Everything goes to target/desktop-test.
# usage: crates/desktop/scripts/run.sh <exe> <name>
#   e.g. run.sh target/release/scout-reporter.exe rel; then drive.sh rel <pid> ...
# The Windows PID: ps | grep scout-reporter (4th column).
EXE="$1"; NAME="$2"
OUT="$(cd "$(dirname "$0")/../../.." && pwd)/target/desktop-test"
mkdir -p "$OUT/ud-$NAME" "$OUT/shots"
# Off-screen and out of the taskbar unless SR_SHOW=1 (test windows must not pop up on the user).
[ -z "$SR_SHOW" ] && export SR_HEADLESS=1
export SR_AUTOMATION="$(cygpath -w "$OUT/auto-$NAME.txt")"
"$EXE" --user-data-dir="$(cygpath -w "$OUT/ud-$NAME")" > "$OUT/shots/$NAME.log" 2>&1 &
