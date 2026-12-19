#!/bin/zsh
# P-02 break-it: a timed launch with the REAL HOME must show the Keychain wait in the time to tray_ready (so the empty-HOME
# check can be trusted to see it). usage: p02_keychain.sh <release binary>
# Safety: one process at a time, started and stopped by its own pid, a throwaway personal folder (no ShareX data of the
# owner is read), and nothing is typed or clicked: a dialog, if it shows, is left to the owner.
set -u
SRC=$1
SCR=/private/tmp/claude-501/s/351269813281/scratchpad
RR=$(mktemp -d $SCR/kc.XXXXXX); mkdir -p $RR/bin $RR/eh $RR/p $RR/d
# A fresh copy: a binary the Keychain has never been asked about under this path
cp $SRC $RR/bin/sharex-desktop-kc
BIN=$RR/bin/sharex-desktop-kc
if [ -n "$(pgrep -x sharex-desktop-kc)$(pgrep -x sharex-desktop)" ]; then echo "STOP-0: a sharex process runs"; exit 3; fi
# The tray state seed of RR-2, save-only
echo '{"ShowStartScreen": false, "DefaultTaskSettings": {"UseDefaultAfterCaptureJob": true, "AfterCaptureJob": "SaveImageToFile"}}' > $RR/p/ApplicationConfig.json
idle() { ioreg -c IOHIDSystem | awk '/HIDIdleTime/ {printf "%.1f", $NF/1000000000; exit}'; }
agents() { pgrep -x SecurityAgent | wc -l | tr -d ' '; }
# One launch: $1 label, $2 HOME to use, $3 seconds to wait for tray_ready
one() {
  local label=$1 home=$2 secs=$3 pf=$RR/perf.$1.txt
  echo "## $label: HOME=$( [ "$home" = "$HOME" ] && echo 'the real HOME' || echo 'an empty folder' ); HIDIdle before: $(idle) s; SecurityAgent processes before: $(agents)"
  env HOME=$home SHAREX_PERSONAL_FOLDER=$RR/p SHAREX_DOCUMENTS_FOLDER=$RR/d SHAREX_PERF=1 SHAREX_PERF_FILE=$pf $BIN -silent >$RR/out.$label.log 2>$RR/err.$label.log &
  local pid=$!
  local waited=0 got=0
  # Wait for the tray mark, at most $secs seconds, looking every 0.25 s
  while [ $waited -lt $((secs*4)) ]; do
    if grep -q tray_ready $pf 2>/dev/null; then got=1; break; fi
    sleep 0.25; waited=$((waited+1))
  done
  echo "   marks written: $(grep -o ' [a-z_]*$' $pf 2>/dev/null | tr -d ' ' | tr '\n' ' ')"
  if [ $got = 1 ]; then echo "   tray_ready: $(grep tray_ready $pf | awk '{print $2}') (the run waited $((waited/4)) s of $secs)"; else echo "   tray_ready: NOT reached in $secs s"; fi
  echo "   SecurityAgent processes now: $(agents); HIDIdle now: $(idle) s"
  # Stop the process this step started, by pid (RR-10)
  kill $pid 2>/dev/null; sleep 3; if ps -p $pid >/dev/null 2>&1; then kill -9 $pid; sleep 1; fi
  echo "   after stop: pid alive: $(ps -p $pid >/dev/null 2>&1 && echo yes || echo no); SecurityAgent processes: $(agents); pgrep sharex: '$(pgrep -x sharex-desktop-kc)'"
}
echo "# binary copy: $BIN ($(stat -f %z $BIN) bytes), source $SRC"
one empty-home $RR/eh 15
echo
one real-home $HOME 15
echo "# RR=$RR"
