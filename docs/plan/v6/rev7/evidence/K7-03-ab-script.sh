#!/bin/zsh
# K7-03 real run: tray start footprint and heap bytes, before (A) and after (B) the lazy Fluent catalogs, interleaved A B A B A B.
# A = release build of d25d2f1d (code-identical to HEAD before K7-03), B = release build with the change.
# Per cell: `idle-real --runs 1` of the xtask (T1a footprint) and, on one more launch, `heap -s` and `footprint` at +35 s.
# usage: K7-03-ab-script.sh <xtask> <A binary> <B binary> <out dir>
set -u
XT=$1; A=$2; B=$3; OUT=$4
mkdir -p "$OUT"
echo "# displays: $(system_profiler SPDisplaysDataType 2>/dev/null | grep -c 'Resolution:'); loadavg $(sysctl -n vm.loadavg)"
for round in 1 2 3; do
  for tag in A B; do
    if [ $tag = A ]; then BIN=$A; else BIN=$B; fi
    echo "=== $tag$round idle-real ($(date '+%H:%M:%S'))"
    "$XT" resource --scenario idle-real --runs 1 --quiet-wait 0 --quiet-window 3 --bin "$BIN" --commit "k703-$tag$round" --out "$OUT/$tag$round" > "$OUT/$tag$round.log" 2>&1
    echo "exit $?"
    python3 -I - "$OUT/$tag$round/idle-real.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
m = d["runs"][0]["metrics"]
print("T1a %.2f MB; T1d %s; load quiet=%s" % (m.get("T1a", float("nan")), m.get("T1d"), d["load"]["quiet"]))
PY
    # One more launch for the heap census
    RR=$(mktemp -d $HOME/sharex-v7-runs/k703c.XXXXXX); mkdir -p $RR/h $RR/p $RR/d
    printf '{"ShowStartScreen": false}' > $RR/p/ApplicationConfig.json
    env HOME=$RR/h SHAREX_PERSONAL_FOLDER=$RR/p SHAREX_DOCUMENTS_FOLDER=$RR/d SHAREX_PERF=1 SHAREX_PERF_FILE=$RR/perf.txt "$BIN" -silent > $RR/out.log 2> $RR/err.log &
    PID=$!
    for i in $(seq 1 100); do grep -q tray_ready $RR/perf.txt 2>/dev/null && break; sleep 0.2; done
    sleep 35
    hp=$(heap -s $PID 2>&1 | grep -m1 'nodes (' | sed 's/All zones: //')
    pf=$($HOME/sharex-rev5/tools/physfoot $PID 2>&1 | head -1)
    kill $PID; sleep 2; ps -p $PID >/dev/null 2>&1 && kill -9 $PID
    echo "census $tag$round: heap $hp | $pf"
    rm -rf $RR
  done
done
echo "done $(date '+%H:%M:%S'); processes left: [$(pgrep -x sharex-desktop-f702 -x sharex-desktop-k703 | tr '\n' ' ')]"
