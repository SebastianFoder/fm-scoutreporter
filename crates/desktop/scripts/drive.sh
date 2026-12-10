#!/bin/sh
# Send automation commands to an app started with run.sh, and take screenshots of its window.
# usage: crates/desktop/scripts/drive.sh <name> <windows pid> <step>...
#   step: "shot:<file>" (PNG in target/desktop-test/shots, drawn by the app: works off-screen),
#   "pshot:<file>" (PrintWindow: the real window, only right when it is on a screen),
#   "wait:<seconds>", or a command:
#   go <screen> | scan search|club|full | sample | use <n> | useclub <n> | theme light|dark|system
#   lang <code> | settings weights|columns|look|app | row <n> | search <text> | key <name>
#   focus | setting <json> | fakeupdate <version> | install | check
#   close | show | bench <n> | quit        (see App::automation in src/app.rs)
SCRIPTS="$(cd "$(dirname "$0")" && pwd)"
OUT="$(cd "$SCRIPTS/../../.." && pwd)/target/desktop-test"
NAME="$1"; PID="$2"; shift 2
for step in "$@"; do
  case "$step" in
    shot:*) echo "shot $(cygpath -w "$OUT/shots")\\${step#shot:}.png" >> "$OUT/auto-$NAME.txt"; sleep 0.8 ;;
    pshot:*) powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$SCRIPTS/shot.ps1")" -ProcessId "$PID" -Out "$(cygpath -w "$OUT/shots")\\${step#pshot:}.png" ;;
    wait:*) sleep "${step#wait:}" ;;
    *) echo "$step" >> "$OUT/auto-$NAME.txt"; sleep 0.6 ;;
  esac
done
