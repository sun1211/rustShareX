#!/usr/bin/env bash
# Runs the native contract tests and then the real app on the X server and session bus this script is started in:
#   xvfb-run -a -s "-screen 0 1280x800x24" dbus-run-session -- scripts/ci/linux-desktop.sh
# Pictures and logs go to `target/smoke/`. Exit code 1 when a test or a capture failed.
set -u
cd "$(dirname "$0")/../.."
out="$PWD/target/smoke"
mkdir -p "$out"
failed=0

# 1. A desktop: window manager without its own Print keys, a background, the F13 to F17 keys the tests press, sound, secrets
sed '/key="A-Print"/,/<\/keybind>/d;/key="Print"/,/<\/keybind>/d' /etc/xdg/openbox/rc.xml >"$out/openbox.xml"
openbox --config-file "$out/openbox.xml" >/dev/null 2>&1 &
hsetroot -solid '#205080' >/dev/null
# The first simulated key makes the server use another keyboard, so it comes before the change of the keys
xdotool key Shift_L
for n in 13 14 15 16 17; do xmodmap -e "keycode $((n + 178)) = F$n"; done
pulseaudio --start --exit-idle-time=-1 --load='module-null-sink sink_name=out' --load=module-native-protocol-unix
printf 'test' | gnome-keyring-daemon --unlock --components=secrets >/dev/null

# 2. The native backends against the contract suites
cargo test -p sx-platform --features native-tests --no-fail-fast -- --nocapture 2>&1 | tee "$out/native-tests.log"
[ "${PIPESTATUS[0]}" -eq 0 ] || failed=1
cargo test -p sx-catalog -p sharex-desktop --lib 2>&1 | tee "$out/app-tests.log"
[ "${PIPESTATUS[0]}" -eq 0 ] || failed=1

# 3. The real app with real keys
cargo build -p sharex-desktop -p sharex-cli || exit 1
xterm -T target -geometry 60x12+100+300 &
export SHAREX_PERSONAL_FOLDER="$out/personal"
target/debug/sharex-desktop >"$out/app.log" 2>&1 &
app=$!
sleep 15
import -window root "$out/start.png" 2>/dev/null || true
# Waits until there are $1 pictures; $2 says what was asked for
expect() {
  for _ in $(seq 40); do
    count=$(find "$SHAREX_PERSONAL_FOLDER" -path '*Screenshots*' -name '*.png' 2>/dev/null | wc -l)
    [ "$count" -ge "$1" ] && echo "PASS $2" && return
    sleep 0.5
  done
  echo "FAIL $2 ($count pictures)"
  failed=1
}
xdotool key Print
expect 1 "Print captures the screen"
xdotool search --name '^target$' windowactivate --sync
xdotool key alt+Print
expect 2 "Alt+Print captures the active window"
target/debug/sharex-desktop -PrintScreen
expect 3 "a second launch hands its command to the running app"
kill -0 "$app" 2>/dev/null || { echo "FAIL the app has ended"; failed=1; }
kill "$app" 2>/dev/null
exit "$failed"
