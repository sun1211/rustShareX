"""python3 run.py <id> [<id> ...]   (or: all). Launches the app per state, opens it, captures both themes."""
import os, sys, traceback, time, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import states

FAKE_WINDOWS = '{"windows":[{"id":"101","title":"Notes - Editor","processName":"notes","bounds":{"x":20,"y":30,"width":200,"height":120}}],"active":"101"}'
LAUNCH = {
    "plain": lambda: dict(),
    "mock": lambda: dict(env={"SHAREX_E2E_FAKE_CAPTURE": FIX + "single"}),
    "overlay": lambda: dict(env={"SHAREX_E2E_FAKE_CAPTURE": FIX + "negative-origin"}),
    "ffmpeg": lambda: dict(env={"PATH": REPO + "/target/fake-ffmpeg:/usr/bin:/bin", "SHAREX_E2E_FAKE_CAPTURE": FIX + "single"}),
    "windows": lambda: dict(env={"SHAREX_E2E_FAKE_CAPTURE": FIX + "negative-origin", "SHAREX_E2E_FAKE_WINDOWS": FAKE_WINDOWS}),
    "perms": lambda: dict(env={"SHAREX_E2E_FAKE_CAPTURE": FIX + "single", "SHAREX_E2E_PERMISSIONS": '{"screen-recording":"denied","accessibility":"granted","input-monitoring":"unknown"}'}),
    "update": lambda: dict(env={"SHAREX_E2E_FAKE_CAPTURE": FIX + "single", "SHAREX_E2E_FAKE_CLOCK": "1", "SHAREX_E2E_FAKE_UPDATE": '{"check":"available"}'}),
    "noffmpeg": lambda: dict(env={"PATH": REPO + "/target/e2e/empty-path", "SHAREX_E2E_FAKE_CAPTURE": FIX + "single"}),
    "plain-start": lambda: dict(env={"SHAREX_E2E_START_SCREEN": "1"}),
}

ids = sys.argv[1:]
if ids == ["all"]:
    ids = sorted(states.STATES)
results = {}
for sid in ids:
    launch, fn = states.STATES[sid]
    t = time.time()
    a = None
    try:
        a = App(**LAUNCH[launch]())
        viewport, crop = fn(a)
        meta = a.capture(sid, viewport, crop)
        results[sid] = ("ok", meta[0]["size"])
        if sid.endswith("@f"):
            import os as _o
            for th in ("dark", "light"):
                _o.replace(f"{OUT}/{sid}.{th}.png", f"{OUT}/{sid[:-2]}.{th}.png")
    except Exception as e:
        results[sid] = ("FAIL", str(e)[:300])
        if a:
            print(sid, "log tail:\n", a.log_tail(8))
    finally:
        if a:
            a.close()
    print(f"{sid}: {results[sid]} ({time.time()-t:.1f}s)", flush=True)
json.dump(results, open(OUT + "/_results.%d.json" % os.getpid(), "w"))
