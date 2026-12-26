#!/usr/bin/env bash
# Makes a bare X server and session bus a desktop: window manager without its own Print keys, a background, the F13 to F17 keys
# the tests press, sound, an unlocked keyring. Then runs the command it is given:
#   xvfb-run -a -s "-screen 0 1280x800x24 -noreset" dbus-run-session -- scripts/ci/linux-session.sh cargo test
# `linux-desktop.sh` reads it in without a command.
out="${out:-$PWD/target/smoke}"
mkdir -p "$out"
sed '/key="A-Print"/,/<\/keybind>/d;/key="Print"/,/<\/keybind>/d' /etc/xdg/openbox/rc.xml >"$out/openbox.xml"
openbox --config-file "$out/openbox.xml" >/dev/null 2>&1 &
hsetroot -solid '#205080' >/dev/null
for n in 13 14 15 16 17; do xmodmap -e "keycode $((n + 178)) = F$n"; done
pulseaudio --start --exit-idle-time=-1 --load='module-null-sink sink_name=out' --load=module-native-protocol-unix
printf 'test' | gnome-keyring-daemon --unlock --components=secrets >/dev/null
# The exit code is the one of the command
[ "$#" -eq 0 ] || exec "$@"
