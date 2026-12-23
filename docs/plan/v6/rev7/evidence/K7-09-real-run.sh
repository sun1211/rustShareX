#!/bin/zsh
# K7-09 real run of the release host-own binary on an empty HOME (owner decision D25): the tray start (S0), a second launch that
# wakes the main window, a close through the accessibility API, then the footprint 70 s later (the linger is 60 s) and the
# windows the process still owns. usage: K7-09-real-run.sh <bin> <cycles> <out file>. Screenshots are never taken.
set -u
BIN=$1; CYCLES=$2; OUT=$3
T=$HOME/sharex-rev5/tools
RR=$(mktemp -d $HOME/sharex-v7-runs/k709.XXXXXX)
mkdir -p $RR/h $RR/p $RR/d
# The same seed as the harness: no start screen; an after-capture job that only saves (the clipboard stays untouched)
echo '{"ShowStartScreen": false, "DefaultTaskSettings": {"UseDefaultAfterCaptureJob": true, "AfterCaptureJob": "SaveImageToFile"}}' > $RR/p/ApplicationConfig.json
if [ -n "$(pgrep -x sharex-desktop)" ]; then echo "STOP-0: a sharex-desktop runs" | tee -a $OUT; exit 3; fi
env HOME=$RR/h SHAREX_PERSONAL_FOLDER=$RR/p SHAREX_DOCUMENTS_FOLDER=$RR/d $BIN -silent > $RR/app.log 2>&1 &
PID=$!
echo "# pid $PID bin $BIN $(date '+%H:%M:%S') $(uptime | sed 's/.*load/load/')" | tee -a $OUT
sleep 12
echo "S0 (tray, +12 s): $($T/physfoot $PID)  windows: [$($T/winlist $PID | tr '\n' ' ')]" | tee -a $OUT
for c in $(seq 1 $CYCLES); do
  # The second launch wakes the first instance; its own process ends at once
  env HOME=$RR/h SHAREX_PERSONAL_FOLDER=$RR/p SHAREX_DOCUMENTS_FOLDER=$RR/d $BIN > /dev/null 2>&1
  sleep 4
  echo "cycle $c Up (+4 s): $($T/physfoot $PID)  windows: [$($T/winlist $PID | tr '\n' ' ')]" | tee -a $OUT
  $T/axclose $PID >> $OUT 2>&1
  sleep 70
  echo "cycle $c +70 s after the close: $($T/physfoot $PID)  windows: [$($T/winlist $PID | tr '\n' ' ')]" | tee -a $OUT
done
# Only this run's own process is stopped, by its pid
kill $PID 2>/dev/null; sleep 1
rm -rf $RR
find $HOME/sharex-v7-runs -type f \( -name '*.jpg' -o -name '*.png' \) | wc -l | sed 's/^/pictures left: /' | tee -a $OUT
