#!/bin/sh
# P7-05 real run (plan v7 card P7-05): `soak-real --runs 3` and `peak-real --runs 3` on the release build of HEAD.
#
#   P7-05-run-script.sh <xtask> <app-HEAD> <commit-HEAD> <out-dir>
#
# The seed is save-only, so the 38 real captures must leave the clipboard as it was: `osascript -e 'clipboard info'` is listed
# before and after and the two listings are compared. The listing alone cannot tell the app from the person using the machine, so the
# pasteboard change counter (it rises on every write by any program) is read as well, and a controlled run with no other change
# during it is the proof (REPORT.md P7-05). Each captured picture is saved under the app's own temporary personal folder,
# which the harness removes when the run ends; no picture is kept. The D-03 quiet check runs at its defaults before each scenario.
set -u
XT=$1; APP=$2; COMMIT=$3; OUT=$4
export RR_TOOLS=${RR_TOOLS:-$HOME/sharex-rev5/tools}
mkdir -p "$OUT"
cp "$APP" "$OUT/sharex-desktop-p705"
if pgrep -x 'sharex-desktop.*' >/dev/null; then echo "ABORT: a sharex-desktop process is running"; pgrep -lx 'sharex-desktop.*'; exit 3; fi
echo "preflight: $("$RR_TOOLS/preflight" 2>&1 | tr '\n' ' ')"
echo "started $(date '+%Y-%m-%d %H:%M:%S')"
cc() { osascript -l JavaScript -e 'ObjC.import("AppKit"); $.NSPasteboard.generalPasteboard.changeCount' 2>&1; }
CC_BEFORE=$(cc)
osascript -e 'clipboard info' > "$OUT/clipboard-before.txt" 2>&1
echo "clipboard before: $(cat "$OUT/clipboard-before.txt")"

for S in soak-real peak-real; do
  echo "=== $S ($(date '+%H:%M:%S'))"
  "$XT" resource --scenario "$S" --runs 3 --bin "$OUT/sharex-desktop-p705" --commit "$COMMIT" --out "$OUT/$S" > "$OUT/$S.log" 2>&1
  echo "exit code $?"
  grep -E 'quiet check|^\[soak-real\]|^\[peak-real\]|^xtask resource' "$OUT/$S.log" | cut -c1-230
  python3 -I - "$OUT/$S/$S.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
print("load: quiet=%s tries=%s" % (d["load"]["quiet"], d["load"]["tries"]))
for n in d["notes"]:
    print("  note:", n[:260])
PY
done

osascript -e 'clipboard info' > "$OUT/clipboard-after.txt" 2>&1
echo "clipboard after:  $(cat "$OUT/clipboard-after.txt")"
if cmp -s "$OUT/clipboard-before.txt" "$OUT/clipboard-after.txt"; then echo "CLIPBOARD: identical before and after"; else echo "CLIPBOARD: DIFFERENT"; fi
echo "pasteboard change counter: before $CC_BEFORE, after $(cc) (a rise is a write by some program; see REPORT.md P7-05 for who)"
echo "done $(date '+%H:%M:%S'); processes left: [$(pgrep -x 'sharex-desktop.*' | tr '\n' ' ')]"
rm -f "$OUT/sharex-desktop-p705"
