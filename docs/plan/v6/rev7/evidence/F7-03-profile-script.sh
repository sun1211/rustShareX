#!/bin/sh
# F7-03 step 2: `idle-window --runs N` with a profile of each run. For every launch of the app (found by the private name of its
# copy) this takes `vmmap -summary` at +15 s, records `xcrun xctrace record --template 'Time Profiler'` from +85 s for 300 s (the CPU
# window of the harness is +90 s to +391 s), and takes `vmmap -summary` again after it. Every step is timed from the launch of the
# app (`ps etime`), not from the moment this script saw it, and runs in the background, so a slow save of one trace cannot make the
# next run's profile late. The recording must end before the app does: `xctrace` hangs while saving when its target exits first.
# Only this card's own processes are touched.
#
#   F7-03-profile-script.sh <xtask> <out-dir> <app> <commit> <runs>
set -u
XT=$1; OUT=$2; APP=$3; COMMIT=$4; RUNS=$5
export RR_TOOLS=${RR_TOOLS:-$HOME/sharex-rev5/tools}
mkdir -p "$OUT"
if pgrep -x 'sharex-desktop.*' >/dev/null; then echo "ABORT: a sharex-desktop process is running"; pgrep -lx 'sharex-desktop.*'; exit 3; fi
# Seconds since the process started, from `ps -o etime=` ([[dd-]hh:]mm:ss); empty when the process is gone
age() {
  ps -o etime= -p "$1" 2>/dev/null | tr -d ' ' | awk -F'[-:]' 'NF { n = NF; s = $n + 60 * $(n-1); if (n >= 3) s += 3600 * $(n-2); if (n >= 4) s += 86400 * $(n-3); print s }'
}
# Waits until the process is $2 seconds old; false when it is gone first
wait_age() {
  while :; do
    A=$(age "$1"); [ -z "$A" ] && return 1
    [ "$A" -ge "$2" ] && return 0
    sleep 1
  done
}
profile_one() {
  P=$1; K=$2
  wait_age "$P" 15 || return
  vmmap -summary "$P" > "$OUT/vmmap-run$K-15s.txt" 2>&1
  wait_age "$P" 85 || return
  echo "run $K: recording starts at age $(age "$P") s ($(date '+%H:%M:%S'))"
  xcrun xctrace record --template 'Time Profiler' --attach "$P" --time-limit 300s --output "$OUT/profile-run$K.trace" --no-prompt > "$OUT/xctrace-run$K.log" 2>&1
  echo "run $K: recording ended $(date '+%H:%M:%S')"
}
echo "started $(date '+%Y-%m-%d %H:%M:%S')"
cp "$APP" "$OUT/sharex-desktop-f703p"
"$XT" resource --scenario idle-window --runs "$RUNS" --quiet-wait 0 --quiet-window 3 --bin "$OUT/sharex-desktop-f703p" --commit "$COMMIT" --out "$OUT/idle-window" > "$OUT/idle-window.log" 2>&1 &
HARNESS=$!
N=0; LAST=""
# One profile per launch: a pid that is new starts a background job that follows the schedule
while kill -0 "$HARNESS" 2>/dev/null; do
  PID=$(pgrep -x sharex-desktop-f703p | head -1)
  if [ -n "$PID" ] && [ "$PID" != "$LAST" ]; then
    LAST=$PID; N=$((N + 1))
    echo "run $N pid $PID $(date '+%H:%M:%S')"
    profile_one "$PID" "$N" &
  fi
  sleep 1
done
wait "$HARNESS"
echo "harness exit $?"
# The recordings that are still being saved
wait
grep -E '^\[idle-window run [0-9]+\] (window|\+90s|\+end)' "$OUT/idle-window.log" | cut -c1-200
rm -f "$OUT/sharex-desktop-f703p"
echo "done $(date '+%H:%M:%S'); processes left: [$(pgrep -x 'sharex-desktop.*' | tr '\n' ' ')]"
