#!/bin/zsh
# K7-05 A/B for the start latency (T3a) of the size variant: A = HEAD (59677e45), B = A with the K7-05 variant under test, alternating,
# three rounds of ten starts each, in one session, an empty HOME per start (done by the harness). Rule N1: the harness records the load.
# usage: K7-05-ab-start.sh <B binary name in ~/sharex-v7-bins> <out dir>
set -u
BNAME=$1; OUT=$2; XT=$HOME/sharex-v7-bins/xtask-P705
mkdir -p $OUT
for r in 1 2 3; do
  for pair in A:sharex-desktop-k703 B:$BNAME; do
    tag=${pair%%:*}; bin=$HOME/sharex-v7-bins/${pair##*:}
    # STOP-0: nothing else may run a ShareX while this one is measured
    if [ -n "$(pgrep -x sharex-desktop)" ]; then echo "STOP-0: a sharex-desktop runs"; exit 3; fi
    echo "=== start-silent round $r $tag $(date '+%H:%M:%S')"
    $XT resource --scenario start-silent --runs 10 --quiet-wait 0 --quiet-window 3 --bin $bin --commit $tag --out $OUT/$tag-r$r 2>&1 | grep -E "load:|mark" | cut -c1-200
  done
done
echo "# finished $(date)"
