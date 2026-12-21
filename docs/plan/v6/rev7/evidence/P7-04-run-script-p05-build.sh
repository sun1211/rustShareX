#!/bin/sh
# P7-04 extra cell: the build of the P-05 run (4adcb05f, 397.6 ms with 2 displays) in the tray state on the displays that are on now.
# It separates "build" from "number of displays" for the part of the 160 ms that the 4 cells of P7-04-run-script.sh leave open.
#   P7-04-run-script-p05-build.sh <xtask> <app-4adcb05f> <out-dir>
set -u
XT=$1; APP=$2; OUT=$3
export RR_TOOLS=${RR_TOOLS:-$HOME/sharex-rev5/tools}
mkdir -p "$OUT"
cp "$APP" "$OUT/sharex-desktop-p704-p05"
if pgrep -x 'sharex-desktop.*' >/dev/null; then echo "ABORT: a sharex-desktop process is running"; exit 3; fi
echo "preflight: $("$RR_TOOLS/preflight" 2>&1 | tr '\n' ' ')"
echo "=== cell p05-tray ($(date '+%H:%M:%S'))"
"$XT" resource --scenario hotkey-real --runs 10 --out "$OUT/p05-tray" --bin "$OUT/sharex-desktop-p704-p05" --commit 4adcb05f > "$OUT/p05-tray.log" 2>&1
echo "exit code $?"
grep -E 'quiet check|^\[hotkey-real\]|^xtask resource' "$OUT/p05-tray.log" | cut -c1-230
python3 -I - "$OUT/p05-tray/hotkey-real.json" <<'PY'
import json, statistics as st, sys
d = json.load(open(sys.argv[1]))
print("load: quiet=%s tries=%s" % (d["load"]["quiet"], d["load"]["tries"]))
cols = sorted({k for r in d["runs"] for k in r["metrics"] if k.startswith("T3e")}) + ["pressed_to_received_ms", "received_to_grab_started_ms", "grab_ms", "done_to_window_created_ms", "created_to_first_frame_ms", "last_window_created_ms"]
for c in cols:
    v = sorted(r["metrics"][c] for r in d["runs"] if r["metrics"].get(c) is not None)
    print("  %-28s %s" % (c, "n=%d min %7.1f  p50 %7.1f  max %7.1f" % (len(v), v[0], st.median(v), v[-1]) if v else "not measured"))
for n in d["notes"]:
    print("  note:", n[:230])
PY
echo "done $(date '+%H:%M:%S'); processes left: [$(pgrep -x 'sharex-desktop.*' | tr '\n' ' ')]"
rm -f "$OUT/sharex-desktop-p704-p05"
