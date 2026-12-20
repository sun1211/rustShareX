#!/bin/zsh
# R-01 real run: a RELEASE build opens one tool window by its command-line job name and then sits idle; CPU and idle wakeups of
# the process are read from `top`, the windows from `winlist`, and the app's own log is scanned.
# usage: R-01-run-script.sh <release binary> <label> <job> [<job> ...]     (job = AutoCapture, VideoConverter, ...)
# Safety (plan R13/INV): one app at a time, started and stopped by its own pid, an empty HOME, a save-only seed (the owner's
# clipboard is never written), and the run is refused when another sharex-desktop is running (a second instance would be
# handed the job instead of this one).
set -u

BIN=$1; LABEL=$2; shift 2
TOOLS=$HOME/sharex-rev5/tools
SCR=${TMPDIR:-/tmp}/r01-real.$$
mkdir -p $SCR

# STOP-0: another sharex-desktop would receive the job through the single-instance loop
if [ -n "$(pgrep -x sharex-desktop)" ]; then echo "STOP-0: another sharex-desktop runs"; exit 3; fi

echo "# label=$LABEL bin=$BIN ($(stat -f %z $BIN) bytes) jobs=$*"
echo "# date: $(date '+%Y-%m-%d %H:%M:%S')"
echo "# uptime: $(uptime)"
echo "# busiest 5 (ps, by cpu):"; ps -A -o pid=,%cpu=,comm= -r | head -5 | sed 's/^/#   /' | cut -c1-120

# Total CPU time of a process in milliseconds (`ps` prints [dd-]hh:mm:ss or mm:ss.cc)
cpu_ms() { ps -o cputime= -p $1 | awk '{n=split($1,a,":"); s=a[n]; m=(n>=2)?a[n-1]:0; h=(n>=3)?a[n-2]:0; printf "%d", ((h*60+m)*60+s)*1000}'; }

for JOB in "$@"; do
  RR=$SCR/$JOB; mkdir -p $RR/h $RR/p $RR/d
  # The tray state of RR-2: no start screen, captures only saved, never copied to the clipboard
  cat > $RR/p/ApplicationConfig.json <<'EOF'
{"ShowStartScreen": false, "DefaultTaskSettings": {"UseDefaultAfterCaptureJob": true, "AfterCaptureJob": "SaveImageToFile"}}
EOF
  env HOME=$RR/h SHAREX_PERSONAL_FOLDER=$RR/p SHAREX_DOCUMENTS_FOLDER=$RR/d \
    $BIN -silent -$JOB >$RR/out.log 2>$RR/err.log &
  PID=$!
  # Wait for the tool window (at most 20 s)
  W=0
  for i in $(seq 1 100); do
    sleep 0.2
    W=$("$TOOLS/winlist" $PID 2>&1 | grep -c '^onscreen')
    [ "$W" -ge 1 ] && break
  done
  # The window's own first passes are over after ten seconds
  sleep 10
  WL=$("$TOOLS/winlist" $PID 2>&1 | grep -E '^onscreen|^total' | tr '\n' ' ')
  # The CPU time the process used in 20 idle seconds: a window that draws five times a second shows as milliseconds here
  C0=$(cpu_ms $PID); sleep 20; C1=$(cpu_ms $PID)
  # Three samples three seconds apart; the third is a full interval of idle (information next to the CPU time)
  top -l 3 -s 3 -pid $PID -stats pid,cpu,idlew,power > $RR/top.txt 2>&1
  LAST=$(grep -E "^ *$PID " $RR/top.txt | tail -1)
  ERRS=$(cat $RR/out.log $RR/err.log 2>/dev/null | grep -ciE 'panic|error|fatal')
  ALIVE=$(ps -p $PID >/dev/null 2>&1 && echo alive || echo DEAD)
  echo "$LABEL | job=$JOB | windows: $WL | cpu in 20 s: $((C1-C0)) ms | top(pid cpu idlew power): $LAST | log lines with panic/error/fatal: $ERRS | $ALIVE"
  # Stop the app this script started, by pid only
  kill $PID 2>/dev/null; sleep 2; if ps -p $PID >/dev/null 2>&1; then kill -9 $PID; fi
done
echo "# uptime after: $(uptime)"
rm -rf $SCR
