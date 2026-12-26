#!/usr/bin/env python3
"""Drives the RELEASE app like a user (second launches carry jobs) and samples memory and CPU of the app and its children.
usage: active.py <bin> <workdir> <scenario> [seconds]
scenarios: capture, editor, record, gif, gif-encode-fails
Only processes started here are stopped (by pid)."""
import json, os, subprocess, sys, time, shutil, glob, signal

TOOLS = os.path.dirname(os.path.abspath(__file__))
BIN, WORK, SCEN = sys.argv[1], sys.argv[2], sys.argv[3]
SECS = float(sys.argv[4]) if len(sys.argv) > 4 else 10
P = f"{WORK}/p"
shutil.rmtree(WORK, ignore_errors=True)
for d in ("p", "d", "home"):
    os.makedirs(f"{WORK}/{d}")

task = {"UseDefaultAfterCaptureJob": True, "AfterCaptureJob": "SaveImageToFile", "GeneralSettings": {"PlaySoundAfterCapture": False, "PlaySoundAfterAction": False, "PlaySoundAfterUpload": False, "ShowToastNotificationAfterTaskCompleted": True},
        "CaptureSettings": {"CaptureCustomRegion": {"X": 100, "Y": 100, "Width": 1280, "Height": 720}, "ScreenRecordFPS": 30, "ScreenRecordShowBar": False, "ScreenRecordSystemAudio": False,
                            "FFmpegOptions": {"OverrideCLIPath": True, "CLIPath": os.environ.get("FFMPEG", "/opt/homebrew/bin/ffmpeg")}}}
json.dump({"ShowStartScreen": False, "DefaultTaskSettings": task}, open(f"{P}/ApplicationConfig.json", "w"))
env = {**os.environ, "HOME": f"{WORK}/home", "SHAREX_PERSONAL_FOLDER": P, "SHAREX_DOCUMENTS_FOLDER": f"{WORK}/d",
       "SHAREX_PERF": "1", "SHAREX_PERF_FILE": f"{WORK}/perf.txt"}


def out(*a):
    return subprocess.run(a, capture_output=True, text=True).stdout


def foot(pid):
    t = out(f"{TOOLS}/physfoot", str(pid))
    return int(t.split("=")[1]) / 1048576 if "=" in t else 0.0


def cpu(pid):
    t = out("ps", "-o", "time=", "-p", str(pid)).strip()
    if not t:
        return None
    s = 0.0
    for part in t.replace("-", ":").split(":"):
        s = s * 60 + float(part)
    return s


def kids(pid):
    seen, todo = [], [pid]
    rows = [l.split(None, 2) for l in out("ps", "-axo", "pid=,ppid=,comm=").splitlines()]
    while todo:
        q = todo.pop()
        for r in rows:
            if int(r[1]) == q:
                seen.append((int(r[0]), os.path.basename(r[2])))
                todo.append(int(r[0]))
    return seen


def job(*args):
    r = subprocess.run([BIN, *args], env={**env, "SHAREX_PERF": "0"}, capture_output=True, text=True, timeout=20)
    return r.returncode


def watch(secs, label):
    """peak footprint and mean CPU share over `secs`, app and children apart"""
    t0, c0, peak, kpeak, kc = time.time(), cpu(app.pid), 0, 0, {}
    names = set()
    while time.time() - t0 < secs:
        peak = max(peak, foot(app.pid))
        k = 0
        for pid, name in kids(app.pid):
            names.add(name)
            k += foot(pid)
            c = cpu(pid)
            if c is not None:
                kc.setdefault(pid, [c, c])[1] = c
        kpeak = max(kpeak, k)
        time.sleep(0.25)
    dt = time.time() - t0
    row = {"phase": label, "secs": round(dt, 1), "app_peak_mib": round(peak, 1), "app_end_mib": round(foot(app.pid), 1),
           "app_cpu_pct": round(100 * (cpu(app.pid) - c0) / dt, 1), "helpers_peak_mib": round(kpeak, 1),
           "helpers_cpu_pct": round(100 * sum(b - a for a, b in kc.values()) / dt, 1), "helpers": sorted(names)}
    print(json.dumps(row), flush=True)
    return row


def files():
    return sorted(f[len(P) + 1:] + f" {os.path.getsize(f)} B" for f in glob.glob(P + "/Screenshots/**/*", recursive=True) if os.path.isfile(f))


if out("pgrep", "-x", "sharex-desktop").strip():
    sys.exit("another sharex-desktop runs; not touching it")
app = subprocess.Popen([BIN, "-silent"], env=env, stdout=open(f"{WORK}/out.txt", "w"), stderr=subprocess.STDOUT)
try:
    time.sleep(8)
    watch(5, "tray idle")
    if SCEN == "capture":
        for i in range(10):
            print("exit", job("-PrintScreen"), end=" ")
            time.sleep(0.5)
        print()
        watch(5, "after 10 full-screen captures")
        time.sleep(25)
        watch(5, "30 s later")
    elif SCEN == "editor":
        print("exit", job("-ImageEditor", os.environ["PICTURE"]))
        watch(6, "editor opens a 4K picture")
        watch(10, "editor open, no input")
        print("closed:", out(f"{TOOLS}/axclose", str(app.pid)).strip())
        watch(5, "just after closing")
        time.sleep(62)
        watch(5, "70 s after closing")
    else:
        gif = SCEN.startswith("gif")
        if os.environ.get("OPEN_MAIN"):
            print("main window open, exit", job()); time.sleep(3); watch(3, "main window open")
        name = "-ScreenRecorderGIFCustomRegion" if gif else "-ScreenRecorderCustomRegion"
        print("start exit", job(name))
        time.sleep(2)
        watch(SECS, "recording 1280x720 at 30 fps")
        print("files while recording:", files())
        print("stop exit", job("-StopScreenRecording"))
        watch(12, "stopping and encoding")
        time.sleep(3)
        watch(5, "after the recording")
    print("files:", json.dumps(files(), indent=1))
    print("children left:", kids(app.pid))
finally:
    app.send_signal(signal.SIGTERM)
    try:
        app.wait(5)
    except subprocess.TimeoutExpired:
        app.kill()
    print("log tail:", out("sh", "-c", f"tail -n 12 {P}/Logs/*"))
