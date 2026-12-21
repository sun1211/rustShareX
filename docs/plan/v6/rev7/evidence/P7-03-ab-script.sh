#!/bin/sh
# P7-03 A/B (plan v7 card P7-03, hypothesis H1): does the per-start empty HOME under the temp root load Finder?
#
#   P7-03-ab-script.sh <xtask-A> <xtask-B> <release-binary> <out-dir>
#
# A = today's root (`<temp>/sx-resource-*`), B = `<temp>/sharex-homes.noindex/sx-resource-*` with the marker file.
# Order A B A B A B (interleaved, so a drift of Finder's own load over the hour lands on both). Each variant starts the
# same release app once through `idle-real --runs 1`; Finder's cumulative CPU time (`ps -o time=`) is read just before
# and just after, so "Finder CPU %" is the CPU seconds Finder used divided by the wall seconds of that run. A first
# window with NO app running at all gives Finder's load without any harness (the baseline). Finder is only read.
set -u
XA=$1; XB=$2; BIN_SRC=$3; OUT=$4
mkdir -p "$OUT"
BIN="$OUT/sharex-desktop-p703"
cp "$BIN_SRC" "$BIN"
FINDER=$(pgrep -x Finder | head -1)

# `ps` prints the cumulative CPU time as [h:]mm:ss.cc; this turns it into seconds
secs() { ps -o time= -p "$FINDER" | awk -F: '{ s = 0; for (i = 1; i <= NF; i++) s = s * 60 + $i; printf "%.2f", s }'; }

if pgrep -lx 'sharex-desktop.*' >/dev/null; then echo "ABORT: a sharex-desktop process is running"; exit 3; fi

echo "Finder pid $FINDER; started $(date '+%H:%M:%S')"
# Baseline: 120 s with nothing of ours running
T0=$(secs); W0=$(date +%s); sleep 120; T1=$(secs); W1=$(date +%s)
echo "BASELINE (no app, no harness): Finder CPU $(echo "$T1 $T0 $W1 $W0" | awk '{ printf "%.1f", ($1 - $2) / ($3 - $4) * 100 }') % over $((W1 - W0)) s"

for I in 1 2 3; do
  for V in A B; do
    if [ "$V" = A ]; then X=$XA; else X=$XB; fi
    D="$OUT/$V$I"
    T0=$(secs); W0=$(date +%s)
    "$X" resource --scenario idle-real --runs 1 --bin "$BIN" --out "$D" --quiet-wait 0 --quiet-window 30 >"$D.log" 2>&1
    RC=$?
    T1=$(secs); W1=$(date +%s)
    # Where the harness put the HOME of this start: the line of the app's own log does not say, so the jsonl is the proof of the run
    echo "RUN $V$I: exit $RC, Finder CPU $(echo "$T1 $T0 $W1 $W0" | awk '{ printf "%.1f", ($1 - $2) / ($3 - $4) * 100 }') % over $((W1 - W0)) s; T1a $(python3 -I -c "import json;print(round(json.load(open('$D/idle-real.json'))['runs'][0]['metrics']['T1a'],3))" 2>/dev/null) MiB; load $(python3 -I -c "import json;d=json.load(open('$D/idle-real.json'))['load'];print('quiet=%s busiest=%s' % (d['quiet'], [(b['command'], b['cpu']) for b in d['busiest']][:2]))" 2>/dev/null)"
  done
done
echo "done $(date '+%H:%M:%S')"
rm -f "$BIN"
