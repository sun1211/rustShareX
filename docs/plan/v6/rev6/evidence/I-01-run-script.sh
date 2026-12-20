#!/bin/zsh
# I-01 driver: the gate scenarios of V6 P1 on the release binary of HEAD, results into one folder (rule N1: the load is recorded
# in each results file by the harness; nothing is refused for load).
# usage: I-01-run-script.sh <release bin> <commit label> <out dir>
# Resumable: a scenario whose <scenario>.json exists in <out dir> is not run again.
set -u
BIN=$1; COMMIT=$2; OUT=$3
# The harness runs as a built binary: no cargo freshness check and no compile while a measurement runs
XT=$HOME/sharex-rev5/target-xt/debug/xtask
mkdir -p $OUT

# run <scenario> <runs> [extra harness args]
run() {
  local sc=$1 n=$2; shift 2
  # A finished scenario is kept
  if [ -f $OUT/$sc.json ]; then echo "skip $sc (results exist)"; return; fi
  # STOP-0: nothing else may run a ShareX while this one is measured
  if [ -n "$(pgrep -x sharex-desktop)" ]; then echo "STOP-0: a sharex-desktop runs"; exit 3; fi
  echo "=== $sc runs=$n start $(date '+%H:%M:%S')"
  $XT resource --scenario $sc --runs $n "$@" --bin $BIN --commit $COMMIT --out $OUT > $OUT/$sc.txt 2>&1
  echo "=== $sc exit=$? end $(date '+%H:%M:%S')"
}

# The machine stays awake for the whole pass
caffeinate -d -i -t 30000 &
KEEP=$!

echo "# I-01 on $COMMIT: bin=$BIN ($(stat -f %z $BIN) bytes); started $(date)"
# Tray-state and size scenarios first: they open no window
run size 1
run start-silent 10
# Scenarios that open the main window
run start-window 10
run wake-main 10
run idle-window 3
# The gate run of the tray state: the 5-minute window of T2a, ten runs because the median lies in the borderline band of T1a
run idle-real 10

kill $KEEP 2>/dev/null
echo "# pass finished $(date)"
