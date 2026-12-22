"""K7-04: the per-build medians of an A/B directory written by K7-04-ab-start.sh
(usage: python3 -I K7-04-summary.py <dir> <metric: T3a for start-silent, T3b for start-window>)."""
import glob
import json
import os
import statistics
import sys

root = sys.argv[1]
# Every cell is <tag>-r<round>/<scenario>.jsonl, one line per start
cells = {}
for path in sorted(glob.glob(os.path.join(root, "*-r*", "*.jsonl"))):
    tag, rnd = os.path.basename(os.path.dirname(path)).split("-r")
    values = [json.loads(line)["metrics"] for line in open(path) if line.strip()]
    cells.setdefault(tag, {})[int(rnd)] = values
metric = sys.argv[2]
print("%-3s %-9s %-34s %s" % ("tag", "metric", "median of each round (ms)", "all 30: median / p95 / min / max"))
for tag in sorted(cells):
    rounds = cells[tag]
    allv = [m[metric] for r in sorted(rounds) for m in rounds[r] if metric in m]
    per = [statistics.median([m[metric] for m in rounds[r] if metric in m]) for r in sorted(rounds)]
    allv.sort()
    p95 = allv[min(len(allv) - 1, int(round(0.95 * (len(allv) - 1))))]
    print("%-3s %-9s %-34s %.1f / %.1f / %.1f / %.1f   (n=%d)" % (
        tag, metric, " ".join("%.1f" % v for v in per), statistics.median(allv), p95, allv[0], allv[-1], len(allv)))
    # The CPU of the first 5 s (T3f, in seconds when the metric is the start-silent one)
    cpu = [m["cpu_5s_ms"] for r in sorted(rounds) for m in rounds[r] if "cpu_5s_ms" in m]
    if cpu:
        print("%-3s %-9s median %.0f ms  max %.0f ms" % (tag, "cpu_5s", statistics.median(cpu), max(cpu)))
