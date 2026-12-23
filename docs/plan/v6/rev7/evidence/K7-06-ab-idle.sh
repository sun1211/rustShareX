#!/bin/zsh
# K7-06: the tray idle footprint (T1a) of the build before (K7-05, 49.39 MB binary) and after (42.54 MB, emoji table deflated),
# interleaved A B A B, `idle-real --runs 1` each, an empty HOME per start (done by the harness). The point: nothing of the table
# is inflated at start, so the two must be equal within the spread.
# usage: K7-06-ab-idle.sh <out dir>
set -u
OUT=$1; XT=$HOME/sharex-v7-bins/xtask-P705
mkdir -p $OUT
for r in 1 2 3; do
  for pair in A:k705 B:k706; do
    tag=${pair%%:*}; bin=$HOME/sharex-v7-bins/sharex-desktop-${pair##*:}
    # STOP-0: nothing else may run a ShareX while this one is measured
    if [ -n "$(pgrep -x sharex-desktop)" ]; then echo "STOP-0: a sharex-desktop runs"; exit 3; fi
    echo "=== idle-real round $r $tag $(date '+%H:%M:%S')"
    $XT resource --scenario idle-real --runs 1 --quiet-wait 0 --quiet-window 3 --bin $bin --commit $tag --out $OUT/$tag-r$r 2>&1 | grep -E "load:|T1a|footprint|mark" | cut -c1-200
  done
done
echo "# finished $(date)"
