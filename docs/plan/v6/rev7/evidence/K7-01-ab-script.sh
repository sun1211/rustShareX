#!/bin/zsh
# K7-01 real run: the grab before and after row K-01, same harness, interleaved (A B A B).
# A = sharex-desktop-4adcb05f (the last build before K-01), B = sharex-desktop-3755b37f (the first build with K-01).
# Both are rev 5 release builds with perf marks; only K-01 changed the grab between them (git log 4adcb05f..54bb14a2 for the grab code).
# usage: K7-01-ab-script.sh <xtask> <out dir>
set -u
XT=$1; OUT=$2; BIN=$HOME/sharex-rev5/bin
mkdir -p "$OUT"
echo "# displays: $(system_profiler SPDisplaysDataType 2>/dev/null | grep -c 'Resolution:'); loadavg $(sysctl -n vm.loadavg)"
for round in 1 2; do
  for pair in "A=sharex-desktop-4adcb05f=4adcb05f" "B=sharex-desktop-3755b37f=3755b37f"; do
    tag=${pair%%=*}; rest=${pair#*=}; bin=${rest%%=*}; commit=${rest#*=}
    for scen in peak-real hotkey-real; do
      runs=3; [ $scen = hotkey-real ] && runs=10
      echo "=== $tag$round $scen ($(date '+%H:%M:%S')) $bin"
      "$XT" resource --scenario $scen --runs $runs --quiet-wait 0 --quiet-window 3 --bin "$BIN/$bin" --commit "$commit-$tag$round" --out "$OUT/$tag$round-$scen" > "$OUT/$tag$round-$scen.log" 2>&1
      echo "exit $?"
      grep -E '^\[peak-real\]|^  (T3e|pressed|grab|done)|T1c|peak' "$OUT/$tag$round-$scen.log" | cut -c1-200 | head -12
    done
  done
done
echo "done $(date '+%H:%M:%S'); processes left: [$(pgrep -x sharex-desktop | tr '\n' ' ')]"
