#!/bin/zsh
# P-06 driver: one pass of the scenarios of V6 P1 on one binary, results into one folder.
# usage: p06_run.sh <release bin> <e2e bin> <commit label> <out dir>
# Resumable: a scenario whose <scenario>.json exists in <out dir> is not run again.
# Safety (plan R13): one app at a time (the harness starts and stops it by pid), an empty HOME (N-21), STOP-0 before every
# scenario, the machine's load saved before and after each scenario (owner decision S1: the OS is not quiet).
set -u
BIN=$1; E2E=$2; COMMIT=$3; OUT=$4
# The harness is run as a built binary: no cargo freshness check, no compile, while a measurement runs
XT=$HOME/sharex-rev5/target-dev/debug/xtask
mkdir -p $OUT

# One block of machine load: the six busiest processes and the load average
load() {
  { echo "# $1 at $(date '+%H:%M:%S'), loadavg $(sysctl -n vm.loadavg)"; ps -A -o pid=,%cpu=,comm= -r | head -6 | cut -c1-110; } >> $OUT/load.txt
}

# run <scenario> <runs> [extra harness args]: the e2e build serves the two scenarios that need its control channel
run() {
  local sc=$1 n=$2; shift 2
  # A finished scenario is kept
  if [ -f $OUT/$sc.json ]; then echo "skip $sc (results exist)"; return; fi
  # STOP-0: nothing else may run a ShareX while this one is measured
  if [ -n "$(pgrep -x sharex-desktop)" ]; then echo "STOP-0: a sharex-desktop runs"; exit 3; fi
  local bin=$BIN
  case $sc in wake-capture|soak-35) bin=$E2E;; esac
  load "before $sc"
  echo "=== $sc runs=$n start $(date '+%H:%M:%S')"
  $XT resource --scenario $sc --runs $n "$@" --bin $bin --commit $COMMIT --out $OUT > $OUT/$sc.txt 2>&1
  echo "=== $sc exit=$? end $(date '+%H:%M:%S')"
  load "after $sc"
}

# The machine stays awake for the whole pass; the caffeinate process is this script's own (RR-11)
caffeinate -d -i -t 30000 &
KEEP=$!

echo "# pass on $COMMIT: bin=$BIN ($(stat -f %z $BIN) bytes) e2e=$E2E; displays=$(system_profiler SPDisplaysDataType 2>/dev/null | grep -c 'Resolution:'); started $(date)"
run size 1
run start-silent 10
run start-window 10
run idle-real 3
run idle-first-run 3
run idle-tray 3
run idle-window 3
# The matrix keeps E-09's 60 s window (a documented deviation: 4 variants x 3 launches)
run idle-matrix 3 --window 60
run wake-main 10
run wake-capture 10
run soak-35 3

kill $KEEP 2>/dev/null
echo "# pass finished $(date)"
