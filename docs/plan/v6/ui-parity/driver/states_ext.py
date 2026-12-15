"""Extra openers for the states still missing (scratch; same conventions as driver/states.py)."""
import sys, os, time, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lib import *
import states
from states import state, STATES, png_file

@state("s-new-06", "noffmpeg")
def new06x(a):
    a.wait_drawn("main")
    a.cmd("recording.screen_custom_region", {"settings": {"UseDefaultAfterCaptureJob": False, "AfterCaptureJob": "SaveImageToFile",
        "CaptureSettings": {"CaptureCustomRegion": {"X": 0, "Y": 0, "Width": 200, "Height": 120}}}})
    wait(lambda: a.nodes("downloader"), 30, "ffmpeg prompt")
    return "downloader", None

@state("s-tool-21")
def tool21x(a):
    a.wait_drawn("main")
    a.cmd("tools.indexer.open", {})
    a.wait_drawn("directory-indexer", 20)
    return "directory-indexer", None

@state("s-dest-02")
def dest02x(a):
    a.wait_drawn("main")
    a.cmd("settings.set", {"section": "uploaders", "path": "GoogleDriveOAuth2Info", "value": {"Client_ID": "e2e-client", "Client_Secret": "e2e-secret"}})
    a.settle(5)
    a.click("s-main-nav-window-destination-settings")
    a.wait_drawn("destination-settings")
    a.click("s-dest-nav-googledrive", "destination-settings")
    time.sleep(0.5)
    ids = [i for i in a.ids("destination-settings") if "connect" in i.lower() and "googledrive" in i.lower()]
    print("connect ids:", ids)
    cid = [i for i in ids if "disconnect" not in i][0]
    a.call("ui.clickId", {"id": cid, "viewport": "destination-settings"})
    wait(lambda: a.drawn("oauth-listener"), 15, "oauth-listener")
    return "oauth-listener", None


# ---- a tiny local HTTP host so a custom-uploader task can finish (same as use_mock_uploader in crates/e2e-client) ----
import threading, http.server

class _Host(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0)
        if n:
            self.rfile.read(n)
        body = json.dumps({"link": f"http://127.0.0.1:{self.server.server_port}/up/shot.png"}).encode()
        self.send_response(200); self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def log_message(self, *a): pass

def start_host():
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), _Host)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    return srv

def use_local_uploader(a, srv):
    host = f"http://127.0.0.1:{srv.server_port}"
    a.cmd("settings.set", {"section": "uploaders", "path": "CustomUploadersList", "value": [{
        "Version": "20.0.0", "Name": "Mock host", "DestinationType": "ImageUploader, FileUploader, TextUploader",
        "RequestMethod": "POST", "RequestURL": host + "/upload", "Body": "MultipartFormData", "FileFormName": "file", "URL": "{json:link}"}]})
    for p, v in (("CustomImageUploaderSelected", 0), ("CustomFileUploaderSelected", 0), ("CustomTextUploaderSelected", 0)):
        a.cmd("settings.set", {"section": "uploaders", "path": p, "value": v})
    for p, v in (("DefaultTaskSettings.ImageDestination", "CustomImageUploader"), ("DefaultTaskSettings.FileDestination", "CustomFileUploader"),
                 ("DefaultTaskSettings.TextDestination", "CustomTextUploader")):
        a.cmd("settings.set", {"section": "application", "path": p, "value": v})
    a.settle(5)

@state("s-dest-05")
def dest05x(a):
    a.wait_drawn("main")
    srv = start_host()
    use_local_uploader(a, srv)
    f = os.path.join(a.personal, "shot.png")
    png_file(f, 120, 80)
    a.cmd("jobs.run", {"job": "FileUpload", "file": f})
    a.settle(30)
    st = a.call("state.inspect", {})
    slices = st["slices"]
    key = [k for k in slices if "task" in k.lower() and isinstance(slices[k], dict) and slices[k].get("rows")]
    print("task slices:", key)
    rows = slices[key[0]]["rows"]
    print("task row keys:", list(rows[-1].keys())[:12], "status", rows[-1].get("status"), "url", rows[-1].get("url"))
    a.cmd("tasks.show_response", {"task": rows[-1]["id"]})
    wait(lambda: a.nodes("response"), 15, "response window")
    time.sleep(0.5)
    return "response", None


def settings_page_x(a):
    a.wait_drawn("main")
    a.click("s-main-nav-window-application-settings")
    a.wait_drawn("settings")
    a.click("s-set-nav-settings", "settings")
    time.sleep(0.5)

@state("s-new-04")
def new04x(a):
    import shutil, tempfile
    src = os.path.join(a.personal, "orig-sharex", "ShareX")
    os.makedirs(src, exist_ok=True)
    json.dump({"ApplicationVersion": "17.0.0"}, open(os.path.join(src, "ApplicationConfig.json"), "w"))
    json.dump({"ImgurOAuth2Info": {"Client_ID": "orig-client", "Client_Secret": "", "Token": {"access_token": "imported-access", "refresh_token": "imported-refresh", "expires_in": 3600, "token_type": "bearer"}},
               "CustomUploadersList": [{"Version": "17.0.0", "Name": "Imported host", "DestinationType": "ImageUploader", "RequestMethod": "POST", "RequestURL": "https://imported.example.com/up", "Body": "MultipartFormData", "FileFormName": "file"}]},
              open(os.path.join(src, "UploadersConfig.json"), "w"))
    states.settings_page(a, "settings")
    a.click("s-control-importexisting", "settings")
    a.wait_id("import-wizard", "s-import-browse")
    a.call("platform.fake.dialogs.answer", {"kind": "folder", "path": src})
    a.click("s-import-browse", "import-wizard")
    time.sleep(1.5)
    a.click("s-import-next", "import-wizard")
    time.sleep(1.0)
    ids = a.ids("import-wizard")
    # only destinations and custom uploaders stay ticked, as in the $TS case (import-wizard.test.ts)
    for item in ("settings", "history", "workflows", "imageeffects"):
        a.click("s-import-item-" + item, "import-wizard")
    a.click("s-import-run", "import-wizard")
    time.sleep(3.0)
    a.wait_drawn("import-report", 20)
    return "import-report", None


class _Hold(http.server.BaseHTTPRequestHandler):
    """Answers nothing for 90 s: the download stays in progress (like the $TS mock host that holds the answer)."""
    def do_GET(self):
        time.sleep(90)
    do_POST = do_GET
    do_HEAD = do_GET
    def log_message(self, *a): pass

HOLD = {}
def start_hold():
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), _Hold)
    srv.daemon_threads = True
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    HOLD["srv"] = srv
    return srv

@state("s-com-09", "noffmpeg-hold")
def com09x(a):
    a.wait_drawn("main")
    a.cmd("recording.screen_custom_region", {"settings": {"UseDefaultAfterCaptureJob": False, "AfterCaptureJob": "SaveImageToFile",
        "CaptureSettings": {"CaptureCustomRegion": {"X": 0, "Y": 0, "Width": 200, "Height": 120}}}})
    wait(lambda: a.nodes("downloader"), 30, "ffmpeg prompt")
    ids = a.ids("downloader")
    print("downloader ids:", ids)
    dl = [i for i in ids if "download" in i.lower() and "choose" not in i.lower()]
    print("download candidates:", dl)
    a.click_label("downloader", "Download")
    time.sleep(2.0)
    time.sleep(1.5)
    for n in a.nodes("downloader"):
        if n.get("role") in ("TextRun", "Label", "Button", "ProgressIndicator"):
            print("TREE", n.get("id"), n.get("role"), repr(n.get("value") or n.get("label")), n.get("bounds"))
    return "downloader", None


@state("s-cap-03")
def cap03x(a):
    a.wait_drawn("main")
    a.cmd("jobs.run", {"job": "ScrollingCapture"})
    a.wait_drawn("scrolling-capture", 20)
    time.sleep(0.8)
    # Stop: the capture ends and the window is idle again (its status text is then not "Ready")
    a.click("sc-capture", "scrolling-capture")
    time.sleep(1.0)
    print("sc ids:", [i for i in a.ids("scrolling-capture")])
    for n in a.nodes("scrolling-capture"):
        if n.get("id") in ("sc-status", "sc-capture", "sc-empty"): print("TREE", n.get("id"), repr(n.get("label") or n.get("value")), n.get("bounds"))
    return "scrolling-capture", None


@state("s-shell-06")
def shell06x(a):
    a.wait_drawn("main")
    a.click("s-main-nav-about")
    a.wait_drawn("about", 20)
    time.sleep(0.8)
    return "about", None
