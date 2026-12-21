#!/bin/sh
# P7-04 real run (plan v7 card P7-04): the 4-cell matrix of `hotkey-real`, state {tray, window open} x build {482e40c0, HEAD}.
#
#   P7-04-run-script.sh <xtask> <app-HEAD> <commit-HEAD> <app-482e40c0> <out-dir>
#
# Each cell is `cargo xtask resource --scenario hotkey-real --runs 10` with the quiet check of D-03 at its defaults (30 s look, three
# looks, 10 minutes between). The harness types Ctrl+Option+1 (region capture) with TOOLS/inject, reads the six marks of every press
# from the app's perf file and closes the overlay with Escape while the app is frontmost. The apps are copied to names of their own
# first so that `pgrep` finds only this card's processes (plan R13). Order: HEAD tray, 482 tray, 482 window, HEAD window.
set -u
XT=$1; APP_HEAD=$2; COMMIT_HEAD=$3; APP_OLD=$4; OUT=$5
export RR_TOOLS=${RR_TOOLS:-$HOME/sharex-rev5/tools}
mkdir -p "$OUT"
cp "$APP_HEAD" "$OUT/sharex-desktop-p704-head"
cp "$APP_OLD" "$OUT/sharex-desktop-p704-old"

# Rule R13: nothing of ShareX may run, or its hotkey would answer instead (the harness checks this too, STOP-0)
if pgrep -x 'sharex-desktop.*' >/dev/null; then echo "ABORT: a sharex-desktop process is running"; pgrep -lx 'sharex-desktop.*'; exit 3; fi
echo "preflight: $("$RR_TOOLS/preflight" 2>&1 | tr '\n' ' ')"
echo "started $(date '+%Y-%m-%d %H:%M:%S')"

cell() { # <name> <xtask-flags...>
  NAME=$1; shift
  echo "=== cell $NAME ($(date '+%H:%M:%S'))"
  "$XT" resource --scenario hotkey-real --runs 10 --out "$OUT/$NAME" "$@" > "$OUT/$NAME.log" 2>&1
  echo "exit code $?"
  # The press lines and the notes of the cell, then its summary
  grep -E 'quiet check|^\[hotkey-real\]|^xtask resource' "$OUT/$NAME.log" | cut -c1-230
  python3 -I - "$OUT/$NAME/hotkey-real.json" <<'PY'
import json, statistics as st, sys
d = json.load(open(sys.argv[1]))
print("load: quiet=%s tries=%s" % (d["load"]["quiet"], d["load"]["tries"]))
names = sorted({k for r in d["runs"] for k in r["metrics"] if k.startswith("T3e")})
cols = names + ["pressed_to_received_ms", "received_to_grab_started_ms", "grab_ms", "done_to_window_created_ms", "created_to_first_frame_ms", "last_window_created_ms"]
for c in cols:
    v = sorted(r["metrics"][c] for r in d["runs"] if r["metrics"].get(c) is not None)
    if v:
        print("  %-28s n=%d min %7.1f  p50 %7.1f  max %7.1f" % (c, len(v), v[0], st.median(v), v[-1]))
    else:
        print("  %-28s not measured" % c)
for n in d["notes"]:
    print("  note:", n[:230])
PY
}

cell head-tray    --bin "$OUT/sharex-desktop-p704-head" --commit "$COMMIT_HEAD"
cell old-tray     --bin "$OUT/sharex-desktop-p704-old"  --commit 482e40c0
cell old-window   --bin "$OUT/sharex-desktop-p704-old"  --commit 482e40c0 --window-open
cell head-window  --bin "$OUT/sharex-desktop-p704-head" --commit "$COMMIT_HEAD" --window-open
echo "done $(date '+%H:%M:%S'); processes left: [$(pgrep -x 'sharex-desktop.*' | tr '\n' ' ')]"
rm -f "$OUT/sharex-desktop-p704-head" "$OUT/sharex-desktop-p704-old"
