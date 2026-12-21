#!/bin/sh
# P7-05 attempt 2 of the card's clipboard check: one `soak-real` (35 real captures, 5 wake/close cycles) on the release build of HEAD
# with the save-only seed, while the pasteboard is watched.
#
#   P7-05-clipboard-run.sh <xtask> <app-HEAD> <commit-HEAD> <out-dir>
#
# Three records: `osascript -e 'clipboard info'` before and after (the card), the pasteboard change counter before and after (it
# rises on every write by any program), and the counter once a second during the run with the time, so a rise can be placed.
# The D-03 waits are skipped (--quiet-wait 0 --quiet-window 3): this run is about the clipboard, not about a latency, and the run is
# marked `loaded` in its result either way (Finder, P7-03).
set -u
XT=$1; APP=$2; COMMIT=$3; OUT=$4
export RR_TOOLS=${RR_TOOLS:-$HOME/sharex-rev5/tools}
mkdir -p "$OUT"
cp "$APP" "$OUT/sharex-desktop-p705c"
if pgrep -x 'sharex-desktop.*' >/dev/null; then echo "ABORT: a sharex-desktop process is running"; pgrep -lx 'sharex-desktop.*'; exit 3; fi
cc() { osascript -l JavaScript -e 'ObjC.import("AppKit"); $.NSPasteboard.generalPasteboard.changeCount' 2>&1; }
echo "started $(date '+%Y-%m-%d %H:%M:%S')"
osascript -e 'clipboard info' > "$OUT/clipboard-before.txt" 2>&1
echo "clipboard before: $(cat "$OUT/clipboard-before.txt")"
echo "change counter before: $(cc)"
# The watcher: one line per second, only when the counter moved, plus the first line
( last=""; while :; do now=$(cc); if [ "$now" != "$last" ]; then echo "$(date '+%H:%M:%S') counter=$now" >> "$OUT/counter.log"; last=$now; fi; sleep 1; done ) &
WATCH=$!
"$XT" resource --scenario soak-real --runs 1 --quiet-wait 0 --quiet-window 3 --bin "$OUT/sharex-desktop-p705c" --commit "$COMMIT" --out "$OUT/soak" > "$OUT/soak.log" 2>&1
echo "soak exit code $?"
kill "$WATCH" 2>/dev/null
grep -E '^\[soak-real\]|quiet check' "$OUT/soak.log" | cut -c1-200
osascript -e 'clipboard info' > "$OUT/clipboard-after.txt" 2>&1
echo "clipboard after:  $(cat "$OUT/clipboard-after.txt")"
if cmp -s "$OUT/clipboard-before.txt" "$OUT/clipboard-after.txt"; then echo "CLIPBOARD LISTING: identical before and after"; else echo "CLIPBOARD LISTING: DIFFERENT"; fi
echo "change counter after: $(cc)"
echo "counter log (a line per change, with the time):"; cat "$OUT/counter.log"
echo "done $(date '+%H:%M:%S'); processes left: [$(pgrep -x 'sharex-desktop.*' | tr '\n' ' ')]"
rm -f "$OUT/sharex-desktop-p705c"
