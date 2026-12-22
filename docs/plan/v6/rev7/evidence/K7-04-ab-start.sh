#!/bin/zsh
# K7-04 A/B for the start latency (T3a / T3f): three release builds, alternating, three rounds of ten starts each, in one session,
# an empty HOME per start (done by the harness). Rule N1: the load of the machine is recorded by the harness line "load:".
#   A = HEAD (59677e45, K7-03)            sharex-desktop-k703
#   B = A + wgpu asks for Metal only      sharex-desktop-k704-metal
#   C = B + the kernel composed on a thread, joined in the window loop's creator   sharex-desktop-k704-thread
# usage: K7-04-ab-start.sh <scenario: start-silent|start-window> <out dir>
set -u
SCENARIO=$1; OUT=$2; XT=$HOME/sharex-v7-bins/xtask-P705
mkdir -p $OUT
for r in 1 2 3; do
  for pair in A:k703 B:k704-metal C:k704-thread; do
    tag=${pair%%:*}; bin=$HOME/sharex-v7-bins/sharex-desktop-${pair##*:}
    # STOP-0: nothing else may run a ShareX while this one is measured
    if [ -n "$(pgrep -x sharex-desktop)" ]; then echo "STOP-0: a sharex-desktop runs"; exit 3; fi
    echo "=== $SCENARIO round $r $tag $(date '+%H:%M:%S')"
    $XT resource --scenario $SCENARIO --runs 10 --quiet-wait 0 --quiet-window 3 --bin $bin --commit $tag --out $OUT/$tag-r$r 2>&1 | grep -E "load:|mark|cpu" | cut -c1-200
  done
done
echo "# finished $(date)"
