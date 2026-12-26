#!/usr/bin/env python3
"""Samples the running app once a second through idle and active phases, and writes samples.csv + summary.json.

Every number comes from /proc. Run it through run.sh (it needs an X screen, a window manager and a session bus).
usage: phases.py <sharex-desktop binary> <output folder> [extra]
"""
import csv, glob, json, os, re, shutil, statistics, subprocess, sys, tempfile, time

TICK = os.sysconf("SC_CLK_TCK")
BIN, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
PART = sys.argv[3] if len(sys.argv) > 3 else "full"
HOME = tempfile.mkdtemp(prefix="sx-bench-")
ENV = dict(os.environ, SHAREX_PERSONAL_FOLDER=HOME, SHAREX_NO_QUIT_PROMPT="1")
rows, checks, phase_name = [], {}, "os-before"


def read(path):
    try:
        return open(path).read()
    except OSError:
        return ""


def field(text, key):
    found = re.search(rf"^{key}:\s+(\d+)", text, re.M)
    return int(found.group(1)) if found else 0


def proc(pid):
    """CPU seconds, private memory (MiB), resident memory (MiB), threads, wake-ups of one process."""
    stat = read(f"/proc/{pid}/stat")
    if not stat:
        return None
    parts = stat.rsplit(")", 1)[1].split()
    smaps = read(f"/proc/{pid}/smaps_rollup")
    tasks = glob.glob(f"/proc/{pid}/task/*/status")
    return {
        "cpu": (int(parts[11]) + int(parts[12])) / TICK,
        "mem": sum(field(smaps, k) for k in ("Pss_Anon", "Pss_Shmem", "SwapPss")) / 1024,
        "rss": field(read(f"/proc/{pid}/status"), "VmRSS") / 1024,
        "threads": len(tasks),
        "wakes": sum(field(read(t), "voluntary_ctxt_switches") for t in tasks),
    }


def children(root):
    parents = {}
    for path in glob.glob("/proc/[0-9]*/stat"):
        stat = read(path)
        if stat:
            parents[int(path.split("/")[2])] = int(stat.rsplit(")", 1)[1].split()[1])
    found, todo = [], [root]
    while todo:
        top = todo.pop()
        for pid, parent in parents.items():
            if parent == top:
                found.append(pid)
                todo.append(pid)
    return found


def system():
    cpu = [int(v) for v in read("/proc/stat").splitlines()[0].split()[1:]]
    mem = read("/proc/meminfo")
    return sum(cpu), cpu[3] + cpu[4], (field(mem, "MemTotal") - field(mem, "MemAvailable")) / 1024


def phase(name, seconds, app=None):
    """Samples for `seconds`; one row per second."""
    global phase_name
    phase_name = name
    last_sys, last = system(), {}
    pids = ([app.pid] + children(app.pid)) if app else []
    for pid in pids:
        last[pid] = proc(pid)
    end, then = time.time() + seconds, time.time()
    while time.time() < end:
        time.sleep(1)
        now, this_sys = time.time(), system()
        span = now - then
        row = {"phase": name, "t": round(now - START, 1)}
        busy = 1 - (this_sys[1] - last_sys[1]) / max(1, this_sys[0] - last_sys[0])
        row["sys_cpu_pct_all_cores"] = round(busy * 100, 1)
        row["sys_used_mib"] = round(this_sys[2], 1)
        if app:
            pids = [app.pid] + children(app.pid)
            seen = {pid: proc(pid) for pid in pids}
            main = seen.get(app.pid)
            if main is None:
                sys.exit(f"the app ended during {name}")
            before = last.get(app.pid) or main
            row["app_cpu_pct_one_core"] = round((main["cpu"] - before["cpu"]) / span * 100, 1)
            row["app_mem_mib"] = round(main["mem"], 1)
            row["app_rss_mib"] = round(main["rss"], 1)
            row["app_threads"] = main["threads"]
            row["app_wakeups_per_s"] = round(max(0, main["wakes"] - before["wakes"]) / span, 1)
            helpers = [(pid, s) for pid, s in seen.items() if pid != app.pid and s]
            row["helper_cpu_pct_one_core"] = round(
                sum(s["cpu"] - (last[p]["cpu"] if last.get(p) else 0) for p, s in helpers) / span * 100, 1)
            row["helper_mem_mib"] = round(sum(s["mem"] for _, s in helpers), 1)
            last = seen
        rows.append(row)
        last_sys, then = this_sys, now


def sh(*argv):
    return subprocess.run(argv, capture_output=True, text=True).stdout


def key(combo):
    subprocess.run(["xdotool", "key", combo], check=True)


def windows(pid):
    found = re.findall(r"0x[0-9a-f]+", sh("xprop", "-root", "_NET_CLIENT_LIST"))
    return [w for w in found if sh("xprop", "-id", w, "_NET_WM_PID").split()[-1:] == [str(pid)]]


def close_windows(pid):
    for window in windows(pid):
        subprocess.run(["wmctrl", "-i", "-c", window])


def second_launch(*args):
    subprocess.run([BIN, *args], env=ENV, timeout=30)


def files(*suffixes):
    return sorted(p for p in glob.glob(f"{HOME}/**/*", recursive=True) if p.lower().endswith(suffixes))


with open(f"{HOME}/ApplicationConfig.json", "w") as seed:
    json.dump({"ShowStartScreen": False, "DefaultTaskSettings": {
        "UseDefaultAfterCaptureJob": True, "AfterCaptureJob": "SaveImageToFile"}}, seed)

os.makedirs(OUT, exist_ok=True)
START = time.time()
phase("os-before", 30)
def drag(x1, y1, x2, y2):
    """A drag with pauses, so the overlay sees the pointer move."""
    subprocess.run(["xdotool", "mousemove", str(x1), str(y1)], check=True)
    time.sleep(0.5)
    subprocess.run(["xdotool", "mousedown", "1"], check=True)
    for step in range(1, 6):
        time.sleep(0.2)
        subprocess.run(["xdotool", "mousemove", str(x1 + (x2 - x1) * step // 5), str(y1 + (y2 - y1) * step // 5)], check=True)
    time.sleep(0.2)
    subprocess.run(["xdotool", "mouseup", "1"], check=True)


def record(app):
    """The recording phases, with a screenshot of each step and the video's properties."""
    moving = subprocess.Popen(["xterm", "-fn", "fixed", "-geometry", "80x24+200+200", "-e", "sh", "-c", "while :; do date +%N; sleep 0.1; done"])
    try:
        time.sleep(2)
        key("shift+Print")
        phase("recording-select", 4, app)
        subprocess.run(["import", "-window", "root", f"{OUT}/rec-select.png"])
        drag(100, 100, 1380, 820)
        phase("recording", 45, app)
        subprocess.run(["import", "-window", "root", f"{OUT}/rec-running.png"])
        key("shift+Print")
        phase("recording-stopping", 10, app)
    finally:
        moving.terminate()
    videos = files(".mp4")
    checks["video"] = sh("ffprobe", "-v", "error", "-select_streams", "v", "-show_entries",
                         "stream=codec_name,width,height,duration,nb_frames", "-of", "csv=p=0", videos[-1]).strip() if videos else None


def window_and_recording(app):
    """Second run: does the window really close, and does its memory come back? Then the recording."""
    phase("idle-tray", 20, app)
    second_launch()
    phase("idle-window", 20, app)
    checks["windows_open"] = len(windows(app.pid))
    close_windows(app.pid)
    phase("window-closed", 150, app)
    checks["windows_after_close"] = len(windows(app.pid))
    subprocess.run(["import", "-window", "root", f"{OUT}/window-closed.png"])
    record(app)
    phase("idle-after-recording", 90, app)


def full(app):
    phase("start", 10, app)
    phase("idle-tray", 120, app)
    second_launch()
    phase("window-opening", 5, app)
    checks["main_windows_open"] = len(windows(app.pid))
    phase("idle-window", 60, app)
    close_windows(app.pid)
    phase("window-closed", 90, app)  # graphics are released 60 s after the last window
    for _ in range(3):
        key("ctrl+Print")
        phase("region-overlay", 4, app)
        key("Escape")
        phase("after-overlay", 2, app)
    before = len(files(".png", ".jpg"))
    for _ in range(20):
        key("Print")
        phase("captures-x20", 2, app)
    checks["capture_files"] = len(files(".png", ".jpg")) - before
    phase("idle-after-captures", 90, app)
    picture = f"{HOME}/editor-input.png"
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=1920x1080", "-frames:v", "1", picture], check=True)
    second_launch("-ImageEditor", picture)
    phase("editor-opening", 5, app)
    checks["editor_windows"] = len(windows(app.pid))
    phase("editor-idle", 45, app)
    close_windows(app.pid)
    phase("editor-closed", 90, app)
    record(app)
    close_windows(app.pid)
    phase("idle-after-recording", 90, app)


app = subprocess.Popen([BIN, "-silent"], env=ENV, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    (window_and_recording if PART == "extra" else full)(app)
finally:
    app.terminate()
    app.wait(timeout=30)
phase("os-after", 30)

columns = list(max(rows, key=len).keys())
with open(f"{OUT}/samples.csv", "w", newline="") as out:
    writer = csv.DictWriter(out, columns, restval="")
    writer.writeheader()
    writer.writerows(rows)
summary = {"checks": checks, "phases": {}}
for name in dict.fromkeys(r["phase"] for r in rows):
    group = [r for r in rows if r["phase"] == name]
    stats = {"seconds": len(group)}
    for column in columns[2:]:
        values = [r[column] for r in group if column in r]
        if values:
            stats[column] = {"median": round(statistics.median(values), 1), "mean": round(statistics.fmean(values), 1), "max": max(values)}
    summary["phases"][name] = stats
json.dump(summary, open(f"{OUT}/summary.json", "w"), indent=1)
print(json.dumps(checks))
shutil.rmtree(HOME, ignore_errors=True)
