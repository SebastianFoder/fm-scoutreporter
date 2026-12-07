#!/bin/sh
# Start the app several times on one data folder and print its startup timings (stderr lines
# "[timing] ...: N ms since start"), quitting each run. Needs the `automation` feature.
# usage: crates/desktop/scripts/startup.sh <exe> <name> [runs]
EXE="$1"; NAME="$2"; RUNS="${3:-3}"
OUT="$(cd "$(dirname "$0")/../../.." && pwd)/target/desktop-test"
mkdir -p "$OUT/ud-$NAME" "$OUT/shots"
export SR_AUTOMATION="$(cygpath -w "$OUT/auto-$NAME.txt")"
i=0
while [ $i -lt "$RUNS" ]; do
  "$EXE" --user-data-dir="$(cygpath -w "$OUT/ud-$NAME")" > "$OUT/shots/startup-$NAME-$i.log" 2>&1 &
  sleep 4
  echo "quit" >> "$OUT/auto-$NAME.txt"
  sleep 1.5
  grep timing "$OUT/shots/startup-$NAME-$i.log" | tr '\n' ' '
  echo
  i=$((i+1))
done
