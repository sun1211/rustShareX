#!/bin/sh
# Phase A checkpoint (plan v7 section 11.3): the full measurement set on the release build of the last Phase A card (K7-06), one
# scenario after the other, never two at the same time and nothing compiled meanwhile (D-03).
#
#   PhaseA-run-script.sh <xtask> <app> <commit> <out-dir>
#
# The runs use `--quiet-wait 0 --quiet-window 3` as every card of this plan did on this machine (Finder and WindowServer are
# never idle here), so every result file carries its own `load` block and a loaded run is reported as loaded, not as quiet.
# The seed of the harness is save-only, so the clipboard must be the same before and after: the listing is compared at the end.
set -u
XT=$1; APP=$2; COMMIT=$3; OUT=$4
export RR_TOOLS=${RR_TOOLS:-$HOME/sharex-rev5/tools}
mkdir -p "$OUT"
cp "$APP" "$OUT/sharex-desktop-phasea"
# STOP-0: nothing else may run a ShareX while this one is measured
if pgrep -x 'sharex-desktop.*' >/dev/null; then echo "ABORT: a sharex-desktop process is running"; pgrep -lx 'sharex-desktop.*'; exit 3; fi
echo "preflight: $("$RR_TOOLS/preflight" 2>&1 | tr '\n' ' ')"
echo "started $(date '+%Y-%m-%d %H:%M:%S') commit $COMMIT binary $(stat -f %z "$OUT/sharex-desktop-phasea") B"
osascript -e 'clipboard info' > "$OUT/clipboard-before.txt" 2>&1
# scenario:runs, in the order of section 11.3
for SR in size:1 start-silent:10 start-window:10 wake-main:10 hotkey-real:10 idle-window:3 idle-real:3 soak-real:3 peak-real:3; do
  S=${SR%%:*}; N=${SR##*:}
  echo "=== $S x$N ($(date '+%H:%M:%S'))"
  # --quiet-wait 0: measure now, record the load; --quiet-window 3: the busiest-process sample length
  "$XT" resource --scenario "$S" --runs "$N" --quiet-wait 0 --quiet-window 3 --bin "$OUT/sharex-desktop-phasea" --commit "$COMMIT" --out "$OUT" > "$OUT/$S.log" 2>&1
  echo "exit code $?"
  grep -E '^\[|^xtask resource' "$OUT/$S.log" | cut -c1-230 | tail -14
done
echo "=== check ($(date '+%H:%M:%S'))"
"$XT" resource --check --out "$OUT" --scope ci > "$OUT/check.log" 2>&1
echo "check exit code $?"
cat "$OUT/check.log" | cut -c1-230
osascript -e 'clipboard info' > "$OUT/clipboard-after.txt" 2>&1
if cmp -s "$OUT/clipboard-before.txt" "$OUT/clipboard-after.txt"; then echo "CLIPBOARD: identical before and after"; else echo "CLIPBOARD: DIFFERENT"; fi
echo "done $(date '+%H:%M:%S'); processes left: [$(pgrep -x 'sharex-desktop.*' | tr '\n' ' ')]"
rm -f "$OUT/sharex-desktop-phasea"
