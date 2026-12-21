#!/bin/sh
# P7-02 real run (plan v7 card P7-02). Drives the real release app on this Mac; nothing is injected into other apps.
#
#   P7-02-run-script.sh <release-binary> <out-dir>
#
# Part A  physfoot against `footprint -p` for the same pid at one sample second (the app is a tray-only start, RR-2).
# Part B  `cargo xtask resource --scenario idle-real --runs 3`; when run 3 has started, `kill -9` its app by pid. The two
#         finished runs must be in <out>/idle-real.jsonl and in the summary, which must say it is incomplete.
#
# The binary is copied to a name of its own first, so that `pgrep -f` finds only this card's process (rule R13).
set -u
BIN_SRC=$1
OUT=$2
TOOLS=${RR_TOOLS:-$HOME/sharex-rev5/tools}
mkdir -p "$OUT"
BIN="$OUT/sharex-desktop-p702"
cp "$BIN_SRC" "$BIN"

# Rule R13: nothing of ours may be running, and no other ShareX either (the hotkey would conflict)
# (by process name, not by command line: the shell that starts this script has the word in its own command line)
if pgrep -lx 'sharex-desktop.*' >/dev/null; then
  echo "ABORT: a sharex-desktop process is running:"; pgrep -lx 'sharex-desktop.*'; exit 3
fi

# RR-2: a fresh personal and documents folder in the tray state (no start screen, save-only after-capture job) and an empty HOME
RR=$(mktemp -d "$OUT/rr.XXXXXX")
mkdir -p "$RR/p" "$RR/d" "$RR/h"
echo '{"ShowStartScreen": false, "DefaultTaskSettings": {"UseDefaultAfterCaptureJob": true, "AfterCaptureJob": "SaveImageToFile"}}' > "$RR/p/ApplicationConfig.json"

echo "=== Part A: physfoot against footprint -p at one second ($(date '+%H:%M:%S'))"
HOME="$RR/h" SHAREX_PERSONAL_FOLDER="$RR/p" SHAREX_DOCUMENTS_FOLDER="$RR/d" "$BIN" -silent >"$RR/app.log" 2>&1 &
PID=$!
sleep 30
for n in 1 2 3; do
  echo "--- sample $n"
  # Both tools on the same pid, back to back: the process is idle, so the two numbers are the same second
  echo "\$ physfoot $PID";            "$TOOLS/physfoot" "$PID"
  echo "\$ footprint -p $PID | head -3"; footprint -p "$PID" | sed -n 2p
  echo "\$ footprint -p $PID -f bytes | head -3"; footprint -p "$PID" -f bytes | sed -n 2p
  sleep 5
done
kill "$PID"; sleep 3
echo "\$ ps -o pid= -p $PID   (empty = stopped)"; ps -o pid= -p "$PID"
rm -rf "$RR"

echo "=== Part B: idle-real --runs 3 with kill -9 during run 3 ($(date '+%H:%M:%S'))"
rm -f "$OUT/results/idle-real.jsonl" "$OUT/results/idle-real.json"
cd "$(git rev-parse --show-toplevel)" || exit 1
RR_TOOLS="$TOOLS" cargo xtask resource --scenario idle-real --runs 3 --bin "$BIN" --out "$OUT/results" >"$OUT/harness.log" 2>&1 &
HARNESS=$!
KILLED=""
# Wait until two runs are in the file and a third app is up, then give it a minute and kill it
while kill -0 "$HARNESS" 2>/dev/null; do
  # The file does not exist while the harness is still doing its quiet check
  FINISHED=0
  [ -f "$OUT/results/idle-real.jsonl" ] && FINISHED=$(wc -l < "$OUT/results/idle-real.jsonl" | tr -d ' ')
  if [ "$FINISHED" -ge 2 ] && [ -z "$KILLED" ]; then
    APP=$(pgrep -f "$BIN -silent" | head -1)
    if [ -n "$APP" ]; then
      echo "run 3 is up (pid $APP) with $FINISHED finished runs in the file; waiting 60 s, then kill -9"
      sleep 60
      echo "\$ kill -9 $APP ($(date '+%H:%M:%S'))"; kill -9 "$APP"; KILLED=$APP
    fi
  fi
  sleep 5
done
wait "$HARNESS"; echo "harness exit code: $?"
echo "--- harness.log (tail)"; tail -12 "$OUT/harness.log"
echo "--- idle-real.jsonl: lines (finished runs)"; wc -l < "$OUT/results/idle-real.jsonl"
echo "--- summary: runs and notes"
python3 -I -c "
import json
d = json.load(open('$OUT/results/idle-real.json'))
print('runs in the summary:', len(d['runs']))
print('T1a median (MiB):', d['median'].get('T1a'))
print('load:', {k: d['load'][k] for k in ('quiet', 'tries')})
print('notes:'); [print('  -', n) for n in d['notes']]
print('footprint_end_bytes per run:', [r['metrics'].get('footprint_end_bytes') for r in d['runs']])
"
rm -f "$BIN"
