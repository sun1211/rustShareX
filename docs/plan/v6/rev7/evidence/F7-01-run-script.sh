#!/bin/sh
# F7-01 real run (plan v7 card F7-01) and later hotkey cells: `hotkey-real --runs 10` in the tray state, one cell per argument.
#
#   F7-01-run-script.sh <xtask> <out-dir> <name>=<app>=<commit>[=window-open] [...]
#
# A fourth field `window-open` runs the cell with the main window open (information in D-02, not the gate).
# Each cell types Ctrl+Option+1 (the region capture) ten times with TOOLS/inject and reads the marks of every press from the app's
# perf file (P7-04). The D-03 waits are skipped (--quiet-wait 0 --quiet-window 3): the machine ends `loaded` in every run (Finder,
# P7-03), the cells are compared with each other, and each result file says so. The apps are copied to names of their own first so that
# `pgrep` finds only this card's processes (plan R13).
set -u
XT=$1; OUT=$2; shift 2
export RR_TOOLS=${RR_TOOLS:-$HOME/sharex-rev5/tools}
mkdir -p "$OUT"
if pgrep -x 'sharex-desktop.*' >/dev/null; then echo "ABORT: a sharex-desktop process is running"; pgrep -lx 'sharex-desktop.*'; exit 3; fi
echo "preflight: $("$RR_TOOLS/preflight" 2>&1 | tr '\n' ' ')"
echo "started $(date '+%Y-%m-%d %H:%M:%S')"
for SPEC in "$@"; do
  NAME=${SPEC%%=*}; REST=${SPEC#*=}; APP=${REST%%=*}; REST=${REST#*=}; COMMIT=${REST%%=*}; FLAG=""
  # The optional fourth field
  case "$REST" in *=window-open) FLAG="--window-open";; esac
  cp "$APP" "$OUT/sharex-desktop-f701-$NAME"
  echo "=== cell $NAME ($COMMIT) $(date '+%H:%M:%S')"
  "$XT" resource --scenario hotkey-real --runs 10 --quiet-wait 0 --quiet-window 3 --bin "$OUT/sharex-desktop-f701-$NAME" --commit "$COMMIT" $FLAG --out "$OUT/$NAME" > "$OUT/$NAME.log" 2>&1
  echo "exit code $?"
  grep -E 'quiet check|^xtask resource' "$OUT/$NAME.log" | cut -c1-200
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
  rm -f "$OUT/sharex-desktop-f701-$NAME"
done
echo "done $(date '+%H:%M:%S'); processes left: [$(pgrep -x 'sharex-desktop.*' | tr '\n' ' ')]"
