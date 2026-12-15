"""Scratch driver (not part of the repo): launches the e2e build of sharex-desktop, drives it through the control
channel (docs/control-protocol.md) and photographs windows, the way crates/e2e-client does."""
import base64, io, json, os, shutil, socket, subprocess, sys, tempfile, time

REPO = os.environ.get("SHAREX_REPO") or str(__import__("pathlib").Path(__file__).resolve().parents[5])
APP = REPO + "/target/e2e/sharex-desktop"
OUT = os.environ.get("PARITY_OUT", "./shots")
FIX = REPO + "/fixtures/display-layouts/"


def wait(cond, timeout=20.0, what="condition", step=0.1):
    """Polls cond() until it returns something truthy."""
    end = time.time() + timeout
    while time.time() < end:
        v = cond()
        if v:
            return v
        time.sleep(step)
    raise TimeoutError(f"timed out waiting for {what}")


def looks_like_wallpaper(png):
    """True when more than 20 % of a thumbnail is the blue wallpaper (sky/water) instead of UI."""
    import io
    from PIL import Image
    im = Image.open(io.BytesIO(png)).convert("RGB")
    im.thumbnail((80, 80))
    px = list(im.getdata())
    blue = sum(1 for r, g, b in px if b > 150 and r < 120 and g > 90) / len(px)
    return blue > 0.2


class App:
    def __init__(self, env=None, seed=None, args=None):
        self.personal = tempfile.mkdtemp(prefix="sxdrv-")
        for name, text in (seed or {}).items():
            p = os.path.join(self.personal, name)
            os.makedirs(os.path.dirname(p), exist_ok=True)
            open(p, "w").write(text)
        s = socket.socket(); s.bind(("127.0.0.1", 0)); port = s.getsockname()[1]; s.close()
        self.token = f"t{os.getpid()}"
        e = dict(os.environ)
        e.update({
            "SHAREX_PERSONAL_FOLDER": self.personal,
            "SHAREX_CONTROL_PORT": str(port),
            "SHAREX_CONTROL_TOKEN": self.token,
            "SHAREX_E2E_SHELL_STUB": "1",
            "SHAREX_DOCUMENTS_FOLDER": os.path.join(self.personal, "Documents"),
            "SHAREX_E2E_PARENT_PID": str(os.getpid()),
        })
        e.update(env or {})
        self.log = open(os.path.join(self.personal, "app.log"), "w")
        self.proc = subprocess.Popen([APP, *(args or []), "-multi", "-NSAppSleepDisabled", "YES"], env=e,
                                     stdout=self.log, stderr=self.log)
        self.sock = None
        end = time.time() + 40
        while time.time() < end:
            try:
                self.sock = socket.create_connection(("127.0.0.1", port), timeout=5)
                break
            except OSError:
                time.sleep(0.1)
        if not self.sock:
            raise RuntimeError("app never listened")
        self.sock.settimeout(120)
        self.f = self.sock.makefile("rwb")
        self.n = 0
        self.call("auth", {"token": self.token})
        try:
            self.settle(30)
        except Exception:
            pass

    def call(self, method, params=None):
        self.n += 1
        self.f.write((json.dumps({"id": self.n, "method": method, "params": params or {}}) + "\n").encode())
        self.f.flush()
        line = self.f.readline()
        if not line:
            raise RuntimeError(f"{method}: app closed the connection")
        r = json.loads(line)
        if "error" in r:
            raise RuntimeError(f"{method}: {r['error']}")
        return r.get("result")

    def settle(self, secs=5):
        return self.call("app.settle", {"timeout_ms": int(secs * 1000)})

    def quiet(self, secs=5):
        try:
            self.settle(secs)
        except Exception:
            pass

    def cmd(self, id, params=None):
        return self.call("engine.execute", {"id": id, "params": params or {}})

    def inspect(self, viewport="main"):
        return self.call("ui.inspect", {"viewport": viewport})

    def nodes(self, viewport="main"):
        try:
            return self.inspect(viewport).get("nodes", [])
        except Exception:
            return []

    def ids(self, viewport="main"):
        return [n.get("id") for n in self.nodes(viewport) if n.get("id")]

    def node(self, viewport, id):
        for n in self.nodes(viewport):
            if n.get("id") == id:
                return n
        return None

    def drawn(self, viewport):
        return any(isinstance(n.get("bounds"), list) for n in self.nodes(viewport))

    def wait_drawn(self, viewport, timeout=20):
        wait(lambda: self.drawn(viewport), timeout, f"window {viewport}")
        self.quiet(5)
        time.sleep(0.5)

    def wait_id(self, viewport, id, timeout=20):
        wait(lambda: id in self.ids(viewport), timeout, f"{id} in {viewport}")
        time.sleep(0.25)

    def wait_no_id(self, viewport, id, timeout=20):
        wait(lambda: id not in self.ids(viewport), timeout, f"{id} gone from {viewport}")

    def click(self, id, viewport="main", timeout=10, settle=True):
        end = time.time() + timeout
        while True:
            try:
                self.call("ui.clickId", {"id": id, "viewport": viewport})
                break
            except RuntimeError:
                if time.time() > end:
                    raise
                time.sleep(0.1)
        if settle:
            self.quiet(3)

    def right_click(self, id, viewport="main"):
        n = self.node(viewport, id)
        x0, y0, x1, y1 = n["bounds"]
        self.call("ui.click", {"x": (x0 + x1) / 2, "y": (y0 + y1) / 2, "viewport": viewport, "button": "right"})
        self.quiet(3)

    def click_label(self, viewport, label, exact=False):
        for n in self.nodes(viewport):
            lb = n.get("label") or ""
            if isinstance(n.get("bounds"), list) and (lb == label if exact else lb.startswith(label)):
                x0, y0, x1, y1 = n["bounds"]
                self.call("ui.click", {"x": (x0 + x1) / 2, "y": (y0 + y1) / 2, "viewport": viewport})
                self.quiet(3)
                return n.get("id")
        raise RuntimeError(f"no node labelled {label!r} in {viewport}")

    def hover(self, x, y, viewport="main"):
        self.call("ui.hover", {"x": x, "y": y, "viewport": viewport})

    def fill(self, viewport, id, text):
        self.click(id, viewport); time.sleep(0.2)
        self.click(id, viewport); time.sleep(0.2)
        self.call("ui.key", {"key": "A", "modifiers": ["command"], "viewport": viewport})
        if text == "":
            self.call("ui.key", {"key": "Backspace", "viewport": viewport})
        else:
            self.call("ui.text", {"text": text, "viewport": viewport})
        time.sleep(0.25)

    def key(self, key, viewport="main", mods=()):
        self.call("ui.key", {"key": key, "modifiers": list(mods), "viewport": viewport})
        self.quiet(3)

    def resize(self, viewport, w, h):
        self.call("ui.resize", {"width": w, "height": h, "viewport": viewport})
        time.sleep(0.6)
        self.quiet(3)

    def set_setting(self, path, value, section="application"):
        return self.cmd("settings.set", {"section": section, "path": path, "value": value})

    def theme(self, name):
        self.set_setting("ThemeOptions.UseSystemTheme", False)
        self.set_setting("ThemeOptions.Theme", name)
        self.quiet(5)
        time.sleep(0.7)
        self.quiet(2)

    def shot(self, viewport):
        method = "ui.screenshot" if viewport == "main" else "app.windowshot"
        last = None
        for _ in range(25):
            try:
                r = self.call(method, {"viewport": viewport})
                png = base64.b64decode(r["png"])
                # reject a crop of the desktop wallpaper (window not on the cropped display region yet)
                if viewport != "main" and looks_like_wallpaper(png):
                    last = RuntimeError("picture is the desktop wallpaper, not the window")
                    time.sleep(0.8)
                    continue
                return png
            except RuntimeError as e:
                last = e
                time.sleep(0.4)
        raise last

    def capture(self, sid, viewport, crop_to=None, themes=("dark", "light")):
        """Photographs `viewport` (or its element `crop_to`) in each theme to OUT/<sid>.<theme>.png."""
        from PIL import Image
        os.makedirs(OUT, exist_ok=True)
        meta = []
        for th in themes:
            self.theme("Dark" if th == "dark" else "Light")
            if callable(crop_to):
                png = crop_to()
                crop_to = None
            else:
                png = self.shot(viewport)
            img = Image.open(io.BytesIO(png)).convert("RGB")
            if crop_to:
                if isinstance(crop_to, tuple) and crop_to[0] == "rect":
                    x0, y0, x1, y1 = crop_to[1]
                elif isinstance(crop_to, tuple) and crop_to[0] == "ids":
                    bs = [n["bounds"] for n in self.nodes(viewport) if (n.get("id") or "").startswith(crop_to[1]) and isinstance(n.get("bounds"), list)]
                    x0 = min(b[0] for b in bs) - 16; y0 = min(b[1] for b in bs) - 52
                    x1 = max(b[2] for b in bs) + 16; y1 = max(b[3] for b in bs) + 16
                else:
                    n = self.node(viewport, crop_to)
                    if not n or not isinstance(n.get("bounds"), list) or not all(isinstance(v, (int, float)) for v in n["bounds"]):
                        # The element has no rectangle of its own: keep the whole window and say so
                        meta.append({"theme": th, "size": img.size, "viewport": viewport, "crop_to": None, "note": f"element {crop_to} has no bounds: whole window kept"})
                        img.save(f"{OUT}/{sid}.{th}.png")
                        continue
                    x0, y0, x1, y1 = n["bounds"]
                x0, y0, x1, y1 = [int(round(v)) for v in (x0, y0, x1, y1)]
                img = img.crop((max(0, x0), max(0, y0), min(img.width, x1), min(img.height, y1)))
            img.save(f"{OUT}/{sid}.{th}.png")
            meta.append({"theme": th, "size": img.size, "viewport": viewport, "crop_to": str(crop_to)})
        json.dump(meta, open(f"{OUT}/{sid}.json", "w"))
        return meta

    def close(self):
        try:
            self.call("app.quit", {"force": True})
        except Exception:
            pass
        try:
            self.proc.wait(timeout=8)
        except Exception:
            self.proc.kill()
        shutil.rmtree(self.personal, ignore_errors=True)

    def log_tail(self, n=30):
        try:
            return "".join(open(os.path.join(self.personal, "app.log")).readlines()[-n:])
        except Exception:
            return ""
