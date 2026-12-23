#!/bin/bash
# U7-05 real run: the OS windows of the real app (e2e profile, eframe host) before a toast, while it shows and after it expired.
# Usage: U7-05-real-run.sh <app binary> <winall tool> <out file>. The app is started by this script and stopped by its pid.
set -u
APP=$1; WINALL=$2; OUT=$3
RR=$(mktemp -d); mkdir -p "$RR/h" "$RR/p"
# A tray app that shows its main window first, with a one second toast
echo '{"ShowTray": true, "FirstTimeMinimizeToTray": false, "DefaultTaskSettings": {"GeneralSettings": {"ToastWindowDuration": 1}}}' > "$RR/p/ApplicationConfig.json"
PORT=$((20000 + RANDOM % 20000)); TOKEN=real$$
HOME="$RR/h" SHAREX_PERSONAL_FOLDER="$RR/p" SHAREX_DOCUMENTS_FOLDER="$RR/p/Documents" SHAREX_CONTROL_PORT=$PORT \
  SHAREX_CONTROL_TOKEN=$TOKEN SHAREX_E2E_SHELL_STUB=1 SHAREX_E2E_PARENT_PID=$$ "$APP" -multi -NSAppSleepDisabled YES > "$RR/app.log" 2>&1 &
PID=$!
sleep 6
{
  echo "pid $PID"
  echo "== before a toast"; "$WINALL" $PID
  python3 -I - "$PORT" "$TOKEN" <<'PY'
import json, socket, sys
port, token = int(sys.argv[1]), sys.argv[2]
s = socket.create_connection(("127.0.0.1", port)); f = s.makefile("rw")
def call(i, method, params):
    f.write(json.dumps({"id": i, "method": method, "params": params}) + "\n"); f.flush()
    return f.readline().strip()[:160]
print("auth", call(1, "auth", {"token": token}))
print("show", call(2, "engine.execute", {"id": "notifications.show", "params": {"context": {"title": "ShareX", "text": "U7-05"}, "durationOverride": 3.0}}))
PY
  sleep 1; echo "== while the toast shows"; "$WINALL" $PID
  sleep 6; echo "== after it expired"; "$WINALL" $PID
} > "$OUT" 2>&1
# Only the app this script started is stopped
kill $PID 2>/dev/null; sleep 1; kill -9 $PID 2>/dev/null
rm -rf "$RR"
