#!/usr/bin/env python3
"""Live proofs on the RELEASE app. usage: proofs.py <bin> <workdir> <case>
saveas | beautify | annotate (control) | join-fails | gif-fails | exit-upload"""
import json, os, subprocess, sys, time, shutil, glob, signal

T = os.path.dirname(os.path.abspath(__file__))
BIN, WORK, CASE = sys.argv[1:4]
P = f"{WORK}/p"
shutil.rmtree(WORK, ignore_errors=True)
for d in ("p", "d", "home"):
    os.makedirs(f"{WORK}/{d}")
FLAGS = {"saveas": "SaveImageToFileWithDialog", "beautify": "BeautifyImage, SaveImageToFile",
         "annotate": "AnnotateImage, SaveImageToFile"}
ff = f"{WORK}/ffmpeg"
# a real FFmpeg, except that the join (concat list) or the GIF pass (palettegen) ends with an error, as on a full disk
word = {"join-fails": "concat", "gif-fails": "palettegen"}.get(CASE, "@@never@@")
open(ff, "w").write(f'#!/bin/sh\ncase "$*" in *{word}*) echo "No space left on device" >&2; exit 1;; esac\nexec /opt/homebrew/bin/ffmpeg "$@"\n')
os.chmod(ff, 0o755)
task = {"UseDefaultAfterCaptureJob": True, "AfterCaptureJob": FLAGS.get(CASE, "SaveImageToFile"), "GeneralSettings": {"PlaySoundAfterCapture": False, "PlaySoundAfterAction": False},
        "CaptureSettings": {"CaptureCustomRegion": {"X": 100, "Y": 100, "Width": 640, "Height": 360}, "ScreenRecordSystemAudio": False, "ScreenRecordShowBar": False,
                            "FFmpegOptions": {"OverrideCLIPath": True, "CLIPath": ff}}}
json.dump({"ShowStartScreen": False, "DefaultTaskSettings": task}, open(f"{P}/ApplicationConfig.json", "w"))
env = {**os.environ, "HOME": f"{WORK}/home", "SHAREX_PERSONAL_FOLDER": P, "SHAREX_DOCUMENTS_FOLDER": f"{WORK}/d"}


def out(*a):
    return subprocess.run(a, capture_output=True, text=True).stdout.strip()


def job(*a):
    return subprocess.run([BIN, *a], env=env, capture_output=True, timeout=20).returncode


def disk(label):
    fs = [f for f in glob.glob(WORK + "/**/*", recursive=True) if os.path.isfile(f)]
    media = [f"{f[len(WORK)+1:]} ({os.path.getsize(f)} B)" for f in fs if f.endswith((".png", ".jpg", ".mp4", ".gif", ".mkv", ".txt")) and "/Logs/" not in f and "History" not in f]
    print(f"{label}: pictures and videos on disk = {json.dumps(media)}", flush=True)


if out("pgrep", "-x", "sharex-desktop"):
    sys.exit("another sharex-desktop runs; not touching it")
app = subprocess.Popen([BIN, "-silent"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    time.sleep(5)
    if os.environ.get("OPEN_MAIN"):
        job(); time.sleep(3)
    if CASE in FLAGS:
        n = 1
        for i in range(n):
            print("capture sent, exit", job("-PrintScreen"))
            time.sleep(5)
            disk(f"{5*(i+1)} s after capture {i+1}")
        print("windows of the app:\n" + out(f"{T}/winlist", str(app.pid)))
        if True:
            os.kill(app.pid, signal.SIGKILL)
            app.wait()
            disk("after a crash (kill -9)")
    elif CASE == "exit-upload":
        pass
    else:
        job("-ScreenRecorderGIFCustomRegion" if CASE == "gif-fails" else "-ScreenRecorderCustomRegion")
        time.sleep(6)
        disk("recording")
        if CASE == "join-fails":
            job("-PauseScreenRecording"); time.sleep(3)
            disk("paused")
            job("-PauseScreenRecording"); time.sleep(5)
            disk("second segment")
        job("-StopScreenRecording"); time.sleep(6)
        disk("after stop")
        print("windows of the app:\n" + out(f"{T}/winlist", str(app.pid)))
finally:
    if app.poll() is None:
        app.send_signal(signal.SIGTERM)
        try:
            app.wait(5)
        except subprocess.TimeoutExpired:
            app.kill()
    print("log tail:\n" + out("sh", "-c", f"tail -n 8 {P}/Logs/*"))
