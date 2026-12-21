#!/bin/zsh
# I-01 A/B for the start latency (T3a): the release build before rev6's code changes (4adcb05f) and HEAD (6850a566), alternating,
# three rounds of ten starts each, in one session, an empty HOME per start (done by the harness). Rule N1: load is recorded.
# usage: I-01-ab-start.sh <out dir>
set -u
OUT=$1; XT=$HOME/sharex-rev5/bin/xtask-i01
mkdir -p $OUT
for r in 1 2 3; do
  for pair in 4adcb05f:sharex-desktop-4adcb05f 6850a566:sharex-desktop-6850a566; do
    commit=${pair%%:*}; bin=$HOME/sharex-rev5/bin/${pair##*:}
    # STOP-0: nothing else may run a ShareX while this one is measured
    if [ -n "$(pgrep -x sharex-desktop)" ]; then echo "STOP-0: a sharex-desktop runs"; exit 3; fi
    echo "=== round $r $commit $(date '+%H:%M:%S')"
    $XT resource --scenario start-silent --runs 10 --bin $bin --commit $commit --out $OUT/$commit-r$r 2>&1 | grep -E "load:|mark" | cut -c1-200
  done
done
echo "# finished $(date)"
