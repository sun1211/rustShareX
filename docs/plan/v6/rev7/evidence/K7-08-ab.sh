#!/bin/zsh
# K7-08: the real app on eframe's loop (A, the K7-07 binary) and on the loop of this repository (B, --features host-own),
# interleaved A B A B so that the load of the machine falls on both alike; start-silent, wake-main and hotkey-real, --runs 5 each
# (hotkey-real 6), an empty HOME per start (done by the harness). usage: K7-08-ab.sh <out dir>
set -u
OUT=$1; XT=$HOME/sharex-v7-bins/xtask-P705
export RR_TOOLS=${RR_TOOLS:-$HOME/sharex-rev5/tools}
mkdir -p $OUT
for r in 1 2; do
  for pair in A:k707 B:k708own; do
    tag=${pair%%:*}; bin=$HOME/sharex-v7-bins/sharex-desktop-${pair##*:}
    # STOP-0: nothing else may run a ShareX while this one is measured
    if [ -n "$(pgrep -x sharex-desktop)" ]; then echo "STOP-0: a sharex-desktop runs"; exit 3; fi
    echo "=== round $r $tag $(date '+%H:%M:%S') $(uptime | sed 's/.*load/load/')"
    for sr in start-silent:5 wake-main:5 hotkey-real:6; do
      s=${sr%%:*}; n=${sr##*:}
      $XT resource --scenario $s --runs $n --quiet-wait 0 --quiet-window 3 --bin $bin --commit $tag --out $OUT/$tag-r$r > $OUT/$tag-r$r-$s.log 2>&1
    done
  done
done
echo "# finished $(date)"
