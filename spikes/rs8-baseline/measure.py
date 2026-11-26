#!/usr/bin/env python3
"""RS8 harness: spawn a command, time spawn -> marker line, then sample RSS / footprint / idle CPU of the process tree.
Usage: measure.py <marker> <settle_s> <idle_s> -- cmd args...
Prints one JSON line."""
import json, re, subprocess, sys, threading, time

marker, settle, idle = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
cmd = sys.argv[sys.argv.index("--") + 1:]


def tree(pid):
    """All descendant pids (including pid) via ps."""
    out = subprocess.run(["ps", "-axo", "pid=,ppid="], capture_output=True, text=True).stdout
    kids = {}
    for line in out.split("\n"):
        p = line.split()
        if len(p) == 2:
            kids.setdefault(int(p[1]), []).append(int(p[0]))
    res, todo = [], [pid]
    while todo:
        x = todo.pop()
        res.append(x)
        todo += kids.get(x, [])
    return res


def rss_mb(pids):
    out = subprocess.run(["ps", "-o", "rss=", "-p", ",".join(map(str, pids))], capture_output=True, text=True).stdout
    return sum(int(x) for x in out.split()) / 1024


def cpu_s(pids):
    """Total cumulative CPU seconds of the tree (ps time = [[dd-]hh:]mm:ss.xx)."""
    out = subprocess.run(["ps", "-o", "time=", "-p", ",".join(map(str, pids))], capture_output=True, text=True).stdout
    tot = 0.0
    for t in out.split():
        parts = t.split(":")
        sec = float(parts[-1]) + 60 * int(parts[-2]) + (3600 * int(parts[-3].split("-")[-1]) if len(parts) > 2 else 0)
        tot += sec
    return tot


def footprint_mb(pids):
    """Sum of phys_footprint (what Activity Monitor shows as Memory) via the `footprint` tool."""
    tot = 0.0
    for p in pids:
        r = subprocess.run(["footprint", "-p", str(p)], capture_output=True, text=True).stdout
        m = re.search(r"Footprint:\s+([\d.]+)\s+(KB|MB|GB)", r) or re.search(r"phys_footprint:\s+([\d.]+)\s+(KB|MB|GB)", r)
        if m:
            tot += float(m.group(1)) * {"KB": 1 / 1024, "MB": 1, "GB": 1024}[m.group(2)]
    return tot


t0 = time.time()
proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
found = {}
lines = []


def reader():
    for line in proc.stdout:
        lines.append(line.rstrip())
        if marker in line and "t" not in found:
            found["t"] = time.time() - t0


threading.Thread(target=reader, daemon=True).start()
while "t" not in found and time.time() - t0 < 60 and proc.poll() is None:
    time.sleep(0.005)
res = {"cmd": " ".join(cmd[-2:]), "marker_ms": round(found["t"] * 1e3, 1) if "t" in found else None}
if "t" in found:
    time.sleep(settle)
    p = tree(proc.pid)
    res["procs"] = len(p)
    res["rss_mb_settled"] = round(rss_mb(p), 1)
    res["footprint_mb_settled"] = round(footprint_mb(p), 1)
    c0, w0 = cpu_s(tree(proc.pid)), time.time()
    time.sleep(idle)
    p = tree(proc.pid)
    res["idle_cpu_pct"] = round(100 * (cpu_s(p) - c0) / (time.time() - w0), 2)
    res["rss_mb_after_idle"] = round(rss_mb(p), 1)
res["markers"] = [l for l in lines if re.match(r"^[A-Z_]+ ", l)][:6]
for pid in tree(proc.pid)[::-1]:
    try:
        subprocess.run(["kill", str(pid)])
    except Exception:
        pass
print(json.dumps(res, ensure_ascii=False))
