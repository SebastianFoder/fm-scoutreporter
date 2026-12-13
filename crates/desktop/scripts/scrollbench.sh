#!/bin/sh
# Scroll a screen of a test instance (started by run.sh with SR_FRAME_LOG=1) step by step through
# the automation file and summarise what the frames cost (the software renderer's draw).
# usage: scrollbench.sh <name> <screen> [step px] [steps]
NAME="$1"; SCREEN="$2"; STEP="${3:-40}"; STEPS="${4:-20}"
OUT="$(cd "$(dirname "$0")/../../.." && pwd)/target/desktop-test"
LOG="$OUT/shots/$NAME.log"; AUTO="$OUT/auto-$NAME.txt"
echo "go $SCREEN" >> "$AUTO"; echo "scroll 0" >> "$AUTO"; sleep 1.5
N0=$(grep -c '' "$LOG")
i=1
while [ $i -le "$STEPS" ]; do
  echo "scroll $((i * STEP))" >> "$AUTO"; sleep 0.3; i=$((i + 1))
done
sleep 0.5
tail -n +$((N0 + 1)) "$LOG" | grep '\[frame\] [0-9]' | awk -v s="$SCREEN" '{d+=$4; n++; if($4>m)m=$4} END {printf "%s: %d frames, draw avg %.2f ms, max %.2f ms\n", s, n, (n ? d/n : 0), m}'
tail -n +$((N0 + 1)) "$LOG" | grep '\[frame\]   ' | tail -1
