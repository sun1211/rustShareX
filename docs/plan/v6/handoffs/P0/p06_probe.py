# Probe for P0.6: launch the e2e app, connect as soon as the port listens, call app.settle then ui.inspect(main), print the replies.
import json, os, socket, subprocess, sys, time

binary = sys.argv[1]
port = int(sys.argv[2])
env = dict(os.environ, SHAREX_CONTROL_PORT=str(port), SHAREX_CONTROL_TOKEN="t")
t0 = time.monotonic()
app = subprocess.Popen([binary, "-sandbox", "-multi"] + sys.argv[3:], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
sock = None
# Connect the moment the control channel listens (same loop as the test's `connect`)
while time.monotonic() - t0 < 60:
    try:
        sock = socket.create_connection(("127.0.0.1", port), timeout=1)
        break
    except OSError:
        time.sleep(0.02)
t_connect = time.monotonic() - t0
sock.settimeout(30)
rd = sock.makefile("r")
def call(method, params):
    sock.sendall((json.dumps({"id": 1, "method": method, "params": params}) + "\n").encode())
    return json.loads(rd.readline())
call("auth", {"token": "t"})
t1 = time.monotonic()
settle = call("app.settle", {})
t_settle = time.monotonic() - t0
inspect = call("ui.inspect", {"viewport": "main"})
nodes = inspect.get("result", {}).get("nodes")
print(f"pid={app.pid} connect@{t_connect:.2f}s settle->{json.dumps(settle)} @{t_settle:.2f}s inspect-> " +
      (f"{len(nodes)} nodes" if nodes is not None else json.dumps(inspect)[:160]))
call("app.quit", {})
try:
    app.wait(timeout=20)
except subprocess.TimeoutExpired:
    app.kill()
