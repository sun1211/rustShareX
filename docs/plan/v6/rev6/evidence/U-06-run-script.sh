#!/bin/zsh
# U-06 (copy of rev5 P-05-run-script.sh, one change: the CPU time of the process over the presses is printed) real-hotkey run: RR-2 `tray` launch of a release binary, then N region-capture presses (RR-5, keycode 18 = Ctrl+Option+1).
# The region capture saves nothing (the overlay is cancelled), so no image of the owner's screen is ever written.
# usage: p05_run.sh <release binary> <presses> <label>
# Safety (plan R13): one app at a time, started and stopped by its own pid, an empty HOME, a save-only seed, and a key is
# typed only when the frontmost application is that pid (otherwise the app is stopped and started again).
set -u

BIN=$1; N=$2; LABEL=$3
TOOLS=$HOME/sharex-rev5/tools
SCR=${TMPDIR:-/tmp}
RR=$(mktemp -d $SCR/rr5.XXXXXX)
mkdir -p $RR/h $RR/p $RR/d

# No other ShareX may run (STOP-0): a hotkey would reach the wrong process
if [ -n "$(pgrep -x sharex-desktop)" ]; then echo "STOP-0: another sharex-desktop runs"; exit 3; fi

# The tray state of RR-2: no start screen, captures are saved to a file and never copied to the clipboard
cat > $RR/p/ApplicationConfig.json <<'EOF'
{"ShowStartScreen": false, "DefaultTaskSettings": {"UseDefaultAfterCaptureJob": true, "AfterCaptureJob": "SaveImageToFile"}}
EOF

echo "# label=$LABEL bin=$BIN ($(stat -f %z $BIN) bytes) presses=$N rr=$RR"
echo "# displays: $(system_profiler SPDisplaysDataType 2>/dev/null | grep -c 'Resolution:')"
echo "# load before (ps, top 6 by cpu):"; ps -A -o pid=,%cpu=,comm= -r | head -6 | sed 's/^/#   /' | cut -c1-120
echo "# loadavg before: $(sysctl -n vm.loadavg)"

# Pid of the application that is frontmost now (empty when it cannot be read)
frontpid() { lsappinfo list 2>/dev/null | awk '/\(in front\)/{f=1;next} f&&/pid = /{print $3; exit}'; }

# Start the app in the tray state with perf marks into its own file; sets PID and PF
launch() {
  K=$((K+1)); PF=$RR/perf.$K.txt
  env HOME=$RR/h SHAREX_PERSONAL_FOLDER=$RR/p SHAREX_DOCUMENTS_FOLDER=$RR/d SHAREX_PERF=1 SHAREX_PERF_FILE=$PF \
    $BIN ${=LAUNCH_ARGS--silent} >$RR/out.$K.log 2>$RR/err.$K.log &
  PID=$!
  # Wait for the tray to be ready (at most 10 s)
  for i in $(seq 1 100); do grep -q tray_ready $PF 2>/dev/null && break; sleep 0.1; done
  echo "# launch $K pid=$PID: $(grep -c . $PF) marks, tray_ready=$(grep tray_ready $PF | awk '{print $2}')"
  # Let the start-up warm-up finish before a key is pressed
  sleep 12
}

# Stop the app this script started, by pid only (RR-10)
stop() { kill $PID 2>/dev/null; sleep 3; if ps -p $PID >/dev/null 2>&1; then kill -9 $PID; fi; }

# Total CPU time of a process in milliseconds (`ps` prints [dd-]hh:mm:ss or mm:ss.cc)
cpu_ms() { ps -o cputime= -p $1 | awk '{n=split($1,a,":"); s=a[n]; m=(n>=2)?a[n-1]:0; h=(n>=3)?a[n-2]:0; printf "%d", ((h*60+m)*60+s)*1000}'; }

K=0
launch
CPU0=$(cpu_ms $PID)
for n in $(seq 1 $N); do
  m0=$(grep -c . $PF)
  "$TOOLS/inject" 18 ca >/dev/null
  # Wait for the first frame of the overlay (at most 4 s)
  for i in $(seq 1 80); do tail -n +$((m0+1)) $PF | grep -q overlay_first_frame && break; sleep 0.05; done
  sleep 0.4
  during=$("$TOOLS/winlist" $PID 2>&1 | grep -c .)
  fp=$(frontpid)
  # Dismiss: Escape only when the overlay's own app is frontmost, else stop and start again
  if [ "$fp" = "$PID" ]; then
    "$TOOLS/inject" 53 - >/dev/null; sleep 1.5
    after=$("$TOOLS/winlist" $PID 2>&1 | grep -c .)
    how=escape
  else
    after=-; how=restart
  fi
  echo "press $n: marks+$(( $(grep -c . $PF) - m0 )) windows_during=$during frontpid=$fp (app $PID) dismissed_by=$how windows_after=$after"
  if [ "$how" = restart ]; then stop; launch; fi
done
CPU1=$(cpu_ms $PID)
echo "# cpu of the process over the $N presses: $((CPU1-CPU0)) ms"
stop
echo "# after stop: pgrep -x sharex-desktop -> '$(pgrep -x sharex-desktop)'"
echo "# files saved by the captures: $(find $RR/p -type f \( -name '*.png' -o -name '*.jpg' \) | wc -l | tr -d ' ') (a cancelled region capture saves none)"
echo "# load after (ps, top 6 by cpu):"; ps -A -o pid=,%cpu=,comm= -r | head -6 | sed 's/^/#   /' | cut -c1-120
echo "# loadavg after: $(sysctl -n vm.loadavg)"
echo "# RR=$RR"
