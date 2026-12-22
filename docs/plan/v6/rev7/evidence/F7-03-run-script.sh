#!/bin/sh
# F7-03 real run (plan v7 card F7-03): `idle-window --runs 10`, the window open and idle for the 5-minute window of gate T2a, ten
# independent launches, every run listed.
#
#   F7-03-run-script.sh <xtask> <out-dir> <app> <commit>
#
# The D-03 waits are skipped (--quiet-wait 0 --quiet-window 3): the machine ends `loaded` (Finder, P7-03) and each result file says so.
# The app is copied to a name of its own first so `pgrep` finds only this card's process (plan R13).
set -u
XT=$1; OUT=$2; APP=$3; COMMIT=$4
export RR_TOOLS=${RR_TOOLS:-$HOME/sharex-rev5/tools}
mkdir -p "$OUT"
if pgrep -x 'sharex-desktop.*' >/dev/null; then echo "ABORT: a sharex-desktop process is running"; pgrep -lx 'sharex-desktop.*'; exit 3; fi
echo "preflight: $("$RR_TOOLS/preflight" 2>&1 | tr '\n' ' ')"
echo "started $(date '+%Y-%m-%d %H:%M:%S')"
cp "$APP" "$OUT/sharex-desktop-f703"
"$XT" resource --scenario idle-window --runs 10 --quiet-wait 0 --quiet-window 3 --bin "$OUT/sharex-desktop-f703" --commit "$COMMIT" --out "$OUT/idle-window" > "$OUT/idle-window.log" 2>&1
echo "exit code $?"
grep -E 'quiet check|^xtask resource' "$OUT/idle-window.log" | cut -c1-220
python3 -I - "$OUT/idle-window/idle-window.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
print("load: quiet=%s tries=%s" % (d["load"]["quiet"], d["load"]["tries"]))
for i, r in enumerate(d["runs"], 1):
    print("  run %2d" % i, {k: (round(v, 4) if isinstance(v, float) else v) for k, v in sorted(r["metrics"].items())})
for n in d["notes"]:
    print("  note:", n[:230])
PY
rm -f "$OUT/sharex-desktop-f703"
echo "done $(date '+%H:%M:%S'); processes left: [$(pgrep -x 'sharex-desktop.*' | tr '\n' ' ')]"
