#!/bin/sh
# F7-01 idle regression check: `idle-real --runs 1` (T2a CPU over 5 minutes, T2b wake-ups per second, T2d threads) for each build.
#
#   F7-01-idle-script.sh <xtask> <out-dir> <name>=<app>=<commit> [<name>=<app>=<commit> ...]
#
# Removing eframe's 100 ms throttle for an invisible window must not make the tray state busier: this puts the numbers of the two
# builds side by side. The D-03 waits are skipped (--quiet-wait 0 --quiet-window 3); both runs are `loaded` (Finder, P7-03).
set -u
XT=$1; OUT=$2; shift 2
export RR_TOOLS=${RR_TOOLS:-$HOME/sharex-rev5/tools}
mkdir -p "$OUT"
if pgrep -x 'sharex-desktop.*' >/dev/null; then echo "ABORT: a sharex-desktop process is running"; pgrep -lx 'sharex-desktop.*'; exit 3; fi
echo "started $(date '+%Y-%m-%d %H:%M:%S')"
for SPEC in "$@"; do
  NAME=${SPEC%%=*}; REST=${SPEC#*=}; APP=${REST%%=*}; COMMIT=${REST#*=}
  cp "$APP" "$OUT/sharex-desktop-f701i-$NAME"
  echo "=== idle cell $NAME ($COMMIT) $(date '+%H:%M:%S')"
  "$XT" resource --scenario idle-real --runs 1 --quiet-wait 0 --quiet-window 3 --bin "$OUT/sharex-desktop-f701i-$NAME" --commit "$COMMIT" --out "$OUT/$NAME" > "$OUT/$NAME.log" 2>&1
  echo "exit code $?"
  grep -E 'quiet check|^xtask resource|T2|cpu|wake' "$OUT/$NAME.log" | cut -c1-220 | head -12
  python3 -I - "$OUT/$NAME/idle-real.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
print("load: quiet=%s tries=%s" % (d["load"]["quiet"], d["load"]["tries"]))
for i, r in enumerate(d["runs"], 1):
    print("  run", i, {k: (round(v, 4) if isinstance(v, float) else v) for k, v in sorted(r["metrics"].items()) if k.startswith("T2") or k in ("cpu_percent", "wakeups_per_s", "threads")})
PY
  rm -f "$OUT/sharex-desktop-f701i-$NAME"
done
echo "done $(date '+%H:%M:%S'); processes left: [$(pgrep -x 'sharex-desktop.*' | tr '\n' ' ')]"
