"""One opener per Electron state: returns (viewport, crop_to). Each runs on its own app launch (run.py)."""
import json, os, time, struct, zlib
from lib import *

STATES = {}      # id -> (launch kind, opener)


def state(sid, launch="plain"):
    def deco(fn):
        STATES[sid] = (launch, fn)
        return fn
    return deco


def png_file(path, w, h, rgba=(128, 128, 128, 255)):
    """Writes a solid-colour PNG (no PIL needed in the app's inputs)."""
    from PIL import Image
    os.makedirs(os.path.dirname(path), exist_ok=True)
    Image.new("RGBA", (w, h), rgba).save(path)
    return path


def ask(app, kind, payload, viewport="dialog"):
    app.call("upload.dialog.ask", {"kind": kind, "payload": payload})
    app.wait_drawn(viewport)
    return viewport


@state("s-com-01")
def com01(a):
    return ask(a, "message-box", {"title": "ShareX", "caption": "ShareX", "message": "Do you want to add this custom uploader?", "buttons": "YesNoCancel", "icon": "question"}), None


@state("s-com-02")
def com02(a):
    return ask(a, "input-box", {"title": "Input", "message": "Your name", "initial": "Bob"}), None


@state("s-com-03")
def com03(a):
    return ask(a, "output-box", {"title": "Output", "text": "https://example.com/abc123.png\nshown"}), None


@state("s-com-05")
def com05(a):
    return ask(a, "parser-select", {"options": ["Alpha", "Beta", "Gamma"]}), None


@state("s-dest-03")
def dest03(a):
    return ask(a, "email-upload", {"to": "", "subject": "Capture", "body": "Hello"}), None


@state("s-dest-04")
def dest04(a):
    return ask(a, "youtube-options", {"title": "My video", "description": "A description", "visibility": "public"}), None


@state("s-dest-06")
def dest06(a):
    return ask(a, "parser-select", {"options": ["alpha", "beta", "gamma"]}), None


@state("s-new-10")
def new10(a):
    return ask(a, "server-trust", {"kind": "SFTP", "host": "sftp.example.com", "port": 22,
                                   "fingerprint": "SHA256:abcdefghijklmnopqrstuvwxyz0123456789ABCDEFG", "pinned": ""}), None


@state("s-shell-08")
def shell08(a):
    a.cmd("notifications.show_tip", {"text": "Capture failed: no window was selected", "settings": {"toastWindowDuration": 60.0, "toastWindowFadeDuration": 0.0}})
    a.wait_drawn("toast")
    return "toast", None


@state("s-com-10")
def com10(a):
    return shell08(a)


# ---------------- batch 2: shell windows and settings overlays ----------------
def ids_of(a, vp):
    return [i for i in a.ids(vp)]


def find_id(a, vp, suffix=None, prefix=None, contains=None):
    for i in a.ids(vp):
        if (suffix and i.endswith(suffix)) or (prefix and i.startswith(prefix)) or (contains and contains in i):
            return i
    return None


@state("s-shell-07")
def shell07(a):
    a.wait_drawn("main")
    a.click("s-main-nav-debug")
    wait(lambda: find_id(a, "main", suffix="debug-show-log"), 10, "debug menu")
    a.click(find_id(a, "main", suffix="debug-show-log"))
    a.wait_drawn("debug-log")
    return "debug-log", None


@state("s-shell-05")
def shell05(a):
    a.wait_drawn("start-screen")
    return "start-screen", None


STATES["s-shell-05"] = ("plain-start", shell05)


@state("s-shell-13")
def shell13(a):
    a.cmd("quick_tasks.open_editor", {})
    a.wait_drawn("quick-task-editor")
    return "quick-task-editor", None


@state("s-shell-10")
def shell10(a):
    a.set_setting("ActionsToolbarList", ["RectangleRegion", "PrintScreen", "None"])
    a.cmd("actions_toolbar.close", {})
    a.cmd("actions_toolbar.toggle", {})
    a.wait_id("actions-toolbar", "s-at-handle")
    a.right_click("s-at-handle", "actions-toolbar")
    a.wait_id("actions-toolbar", "s-at-edit")
    a.click("s-at-edit", "actions-toolbar")
    a.wait_id("actions-toolbar-editor", "s-te-list")
    a.wait_drawn("actions-toolbar-editor")
    return "actions-toolbar-editor", None


@state("s-shell-11")
def shell11(a):
    a.cmd("jobs.run", {"job": "DragDropUpload"})
    a.wait_drawn("drop", 25)
    return "drop", None


@state("s-shell-02")
def shell02(a):
    a.wait_drawn("main")
    return "main", ("rect", (0, 38, 236, 720))


@state("s-shell-03")
def shell03(a):
    a.wait_drawn("main")
    a.click("s-main-nav-tools")
    a.wait_id("main", "s-main-tool-job-colorpicker")
    time.sleep(0.5)
    return "main", ("rect", (234, 46, 874, 622))


@state("s-set-03")
def set03(a):
    a.wait_drawn("main")
    a.click("s-main-nav-window-hotkey-settings")
    a.wait_id("hotkey-settings", "s-hotkeys-add")
    a.click("s-hotkeys-reset", "hotkey-settings")
    a.click("s-hotkeys-reset-confirm", "hotkey-settings")
    wait(lambda: "s-hotkeys-row-4" in a.ids("hotkey-settings"), 10, "five rows")
    a.click("s-hotkeys-row-0", "hotkey-settings")
    time.sleep(0.5)
    return "hotkey-settings", None


@state("s-set-02")
def set02(a):
    set03(a)
    eid = find_id(a, "hotkey-settings", contains="edit")
    print("edit id:", eid, [i for i in a.ids("hotkey-settings") if "hotkeys" in i][:20])
    a.click(eid, "hotkey-settings")
    a.wait_drawn("task-settings")
    return "task-settings", None


def settings_page(a, row):
    a.wait_drawn("main")
    a.click("s-main-nav-window-application-settings")
    a.wait_id("settings", "s-settings-nav-search")
    a.click(row, "settings")
    time.sleep(0.5)


@state("s-set-01a")
def set01a(a):
    settings_page(a, "clipboardformats")
    print([i for i in a.ids("settings") if "clip" in i or "format" in i][:20])
    raise RuntimeError("explore")


def task_page(a, page):
    a.wait_drawn("main")
    a.click("s-main-nav-window-task-settings")
    a.wait_id("task-settings", "s-task-nav-search")
    a.click(page, "task-settings")
    time.sleep(0.6)


@state("s-set-01a")
def set01a(a):
    settings_page(a, "clipboard-formats")
    a.click("s-format-add", "settings")
    a.wait_id("settings", "s-format-save")
    time.sleep(0.5)
    return "settings", None


@state("s-new-02")
def new02(a):
    settings_page(a, "checklist")
    return "settings", ("ids", "s-checklist-")


def task_overlay(a, page, label, root):
    task_page(a, page)
    a.click_label("task-settings", label)
    a.wait_id("task-settings", root)
    time.sleep(0.5)
    return "task-settings", None


@state("s-set-02a")
def set02a(a):
    return task_overlay(a, "t-actions", "Add", "s-sset02a")


@state("s-set-02b")
def set02b(a):
    return task_overlay(a, "t-watch-folders", "Add", "s-sset02b")


@state("s-set-02c")
def set02c(a):
    return task_overlay(a, "t-general-notifications", "Configure", "s-sset02c")


@state("s-set-02d")
def set02d(a):
    task_page(a, "t-tools-image-editor")
    a.click_label("task-settings", "Customize toolbar")
    a.wait_id("task-settings", "tbc-cancel")
    time.sleep(0.5)
    return "task-settings", None


# ---------------- batch 3: editor, effects, pin, viewer (ported from visual_editor.rs) ----------------
def ed_open_file(a, name, w, h, rgba=(255, 255, 255, 255)):
    f = png_file(os.path.join(a.personal, "editor-source", name), w, h, rgba)
    a.cmd("editor.open", {"file": f})
    wait(lambda: (a.call("editor.probe", {}) or {}).get("hasPicture") is True, 20, "picture loaded")
    return f


def ed_picture(a):
    ed_open_file(a, "blank.png", 400, 300)
    a.resize("editor", 1238, 640)


@state("s-ed-02")
def ed02(a):
    a.cmd("editor.open", {})
    a.wait_id("editor", "editor-start-new")
    a.resize("editor", 1238, 640)
    return "editor", None


@state("s-ed-03")
def ed03(a):
    a.cmd("editor.open", {})
    a.wait_id("editor", "editor-start-new")
    a.resize("editor", 1238, 640)
    a.click("editor-start-new", "editor")
    a.wait_id("editor", "s-ed-03")
    a.fill("editor", "editor-new-width", "1280")
    a.fill("editor", "editor-new-height", "720")
    a.click("editor-new-solid", "editor")
    return "editor", "s-ed-03"


def select_tool(a, tool):
    a.click("tb-" + tool, "editor")


@state("s-ed-04")
def ed04(a):
    ed_picture(a)
    # a rectangle makes the picture changed, so File > Exit asks first
    a.click("tb-Rectangle", "editor")
    a.call("ui.drag", {"from": {"x": 500, "y": 250}, "to": {"x": 650, "y": 350}, "viewport": "editor"})
    time.sleep(0.5)
    a.click("tb-File", "editor")
    a.click("file-exit", "editor")
    a.wait_id("editor", "s-ed-04")
    return "editor", "s-ed-04"


@state("s-ed-05")
def ed05(a):
    ed_picture(a)
    inc = png_file(os.path.join(a.personal, "visual-inputs", "incoming.png"), 100, 50)
    a.call("editor.answer_dialog", {"kind": "open", "path": inc}) if False else None
    raise RuntimeError("needs dialog answer API: see editor::answer_dialog")


@state("s-ed-07")
def ed07(a):
    ed_picture(a)
    a.click("tb-ImageEffects", "editor")
    a.wait_id("editor", "fx-item-adjustments-invert")
    return "editor", "effects-browser"


@state("s-ed-07a")
def ed07a(a):
    ed07(a)
    a.click("fx-item-adjustments-brightness", "editor")
    a.wait_id("editor", "s-ed-07-dialog")
    return "editor", None


@state("s-ed-08")
def ed08(a):
    ed_picture(a)
    a.call("editor.core", {"op": "customize"})
    a.wait_id("editor", "s-ed-08")
    return "editor", "s-ed-08"


@state("s-view-01")
def view01(a):
    f = png_file(os.path.join(a.personal, "visual-inputs", "viewer.png"), 320, 200)
    a.cmd("viewer.open", {"file": f})
    wait(lambda: (lambda s: s.get("open") is True and isinstance(s.get("window"), list))(a.call("viewer.probe", {})), 15, "viewer")
    a.wait_drawn("viewer")
    return "viewer", None


@state("s-pin-02", "mock")
def pin02(a):
    a.cmd("pin.run", {})
    a.wait_id("pin-startup", "pin-startup-clipboard")
    f = png_file(os.path.join(a.personal, "clipboard-source.png"), 200, 100)
    a.call("platform.fake.clipboard.write", {"file": f})
    a.click("pin-startup-clipboard", "pin-startup")
    wait(lambda: a.call("pin.probe", {}).get("count", 0) >= 1, 15, "pin")
    a.wait_drawn("pin")
    return "pin", None


@state("s-pin-03", "mock")
def pin03(a):
    pin02(a)
    a.hover(112, 62, "pin")
    a.wait_id("pin", "pin-options")
    a.click("pin-options", "pin")
    a.wait_id("pin-options", "pin-opt-placement")
    return "pin-options", None


@state("s-fx-01")
def fx01(a):
    a.cmd("jobs.run", {"job": "ImageEffects"})
    a.wait_drawn("image-effects")
    return "image-effects", None


# ---------------- batch 4: recording, tools ----------------
FAKE_FFMPEG = REPO + "/target/fake-ffmpeg/ffmpeg"
REC = {"UseDefaultAfterCaptureJob": False, "AfterCaptureJob": "SaveImageToFile",
       "CaptureSettings": {"CaptureCustomRegion": {"X": 0, "Y": 0, "Width": 200, "Height": 120},
                           "ScreenRecordShowBar": False, "ScreenRecordSystemAudio": False,
                           "ScreenRecordMicrophone": False, "ScreenRecordCamera": False,
                           "FFmpegOptions": {"OverrideCLIPath": True, "CLIPath": FAKE_FFMPEG}}}


@state("s-rec-01", "mock")
def rec01(a):
    a.cmd("recording.screen_custom_region", {"settings": REC})
    a.wait_id("recorder-bar", "rec-handle", 25)
    a.wait_drawn("recorder-bar")
    return "recorder-bar", None


@state("s-rec-02", "mock")
def rec02(a):
    import copy
    st = copy.deepcopy(REC); st["CaptureSettings"]["ScreenRecordShowBar"] = True
    a.cmd("recording.screen_custom_region", {"settings": st})
    a.wait_id("recorder-setup", "rec-setup-record", 25)
    a.wait_drawn("recorder-setup")
    return "recorder-setup", None


@state("s-rec-03", "mock")
def rec03(a):
    a.cmd("recording.open_options", {})
    a.wait_drawn("ffmpeg-options")
    a.resize("ffmpeg-options", 940, 688)
    return "ffmpeg-options", None


def flyout(a, item):
    a.wait_drawn("main")
    a.click("s-main-nav-tools")
    a.wait_id("main", item)
    a.click(item)


@state("s-tool-17")
def tool17(a):
    flyout(a, "s-main-tool-tool-videoplayer"); a.wait_drawn("video-player"); return "video-player", None


@state("s-tool-18")
def tool18(a):
    # the flyout row does nothing (reported); the tray entry opens the window
    a.call("tray.pick", {"id": "tool:AnimatedGifMaker"}); a.wait_drawn("gif-maker"); return "gif-maker", None


@state("s-tool-21")
def tool21(a):
    flyout(a, "s-main-tool-job-indexfolder"); a.wait_drawn("directory-indexer", 25); return "directory-indexer", None


def job(a, name, vp):
    a.cmd("jobs.run", {"job": name})
    a.wait_drawn(vp, 25)
    return vp, None


STATES_FFMPEG = {}


@state("s-tool-14", "ffmpeg")
def tool14(a):
    return job(a, "VideoConverter", "video-converter")


@state("s-tool-15", "ffmpeg")
def tool15(a):
    return job(a, "VideoTrimmer", "video-trimmer")


@state("s-tool-16", "ffmpeg")
def tool16(a):
    return job(a, "VideoThumbnailer", "video-thumbnailer")


@state("s-tool-22", "windows")
def tool22(a):
    return job(a, "BorderlessWindow", "borderless-window")


@state("s-tool-23", "windows")
def tool23(a):
    return job(a, "InspectWindow", "inspect-window")


@state("s-tool-26")
def tool26(a):
    a.call("platform.fake.clipboard.write", {"text": "hello clipboard"})
    return job(a, "ClipboardViewer", "clipboard-viewer")


@state("s-tool-27")
def tool27(a):
    a.cmd("jobs.run", {"job": "MonitorTest"})
    a.wait_drawn("monitor-test", 25)
    return "monitor-test", "mt-panel"


def pic_job(a, name, vp, w=80, h=40):
    f = png_file(os.path.join(a.personal, "inputs", "pic.png"), w, h)
    a.cmd("jobs.run", {"job": name, "file": f})
    a.wait_drawn(vp, 25)
    time.sleep(1.0)
    return vp, None


@state("s-tool-10")
def tool10(a):
    return pic_job(a, "OCR", "ocr")


@state("s-tool-13")
def tool13(a):
    return pic_job(a, "AnalyzeImage", "analyze-image")


# ---------------- batch 5: editor dialogs, effects, index folder ----------------
def to_screen(a, x, y):
    s = a.call("editor.probe", {})
    c = s["canvas"]
    z = s.get("zoom", 1.0)
    return z * x + c["x"] + s.get("offsetX", 0), z * y + c["y"] + s.get("offsetY", 0)


def click_image(a, x, y):
    sx, sy = to_screen(a, x, y)
    a.call("ui.click", {"x": sx, "y": sy, "viewport": "editor"})
    a.quiet(3)


@state("s-ed-05")
def ed05(a):
    ed_picture(a)
    inc = png_file(os.path.join(a.personal, "visual-inputs", "incoming.png"), 100, 50)
    a.call("platform.fake.dialogs.answer", {"kind": "open", "path": inc})
    a.click("tb-Image", "editor")
    click_image(a, 50, 50)
    a.wait_id("editor", "s-ed-05")
    return "editor", "s-ed-05"


@state("s-ed-06")
def ed06(a):
    ed05(a)
    a.click("insert-close", "editor")
    a.wait_no_id("editor", "s-ed-05")
    a.click("tb-Emoji", "editor")
    click_image(a, 20, 20)
    a.wait_id("editor", "s-ed-06")
    time.sleep(0.5)
    return "editor", "s-ed-06"


@state("s-tool-21")
def tool21(a):
    d = os.path.join(a.personal, "indexme"); os.makedirs(d, exist_ok=True)
    open(os.path.join(d, "a.txt"), "w").write("a"); open(os.path.join(d, "b.txt"), "w").write("b")
    a.call("platform.fake.dialogs.answer", {"kind": "folder", "path": d})
    flyout(a, "s-main-tool-job-indexfolder")
    a.wait_drawn("directory-indexer", 25)
    return "directory-indexer", None


def fx_add_canvas(a):
    vp = "image-effects"
    wanted = "s-fx-effect-0"
    idd = "s-fx-add-legacycanvas"
    end = time.time() + 40
    while time.time() < end:
        if idd not in a.ids(vp):
            a.click("s-fx-effect-add", vp); time.sleep(0.4)
        nodes = a.nodes(vp)
        height = next((n["bounds"][3] for n in nodes if n.get("id") == "s-fx-close" and isinstance(n.get("bounds"), list)), 600.0)
        t = next((n for n in nodes if n.get("id") == idd), None)
        if t and isinstance(t.get("bounds"), list):
            b = t["bounds"]
            if b[1] >= 40 and b[3] <= height - 40:
                time.sleep(0.3); a.click(idd, vp); time.sleep(0.5)
            else:
                anchor = next((n for n in nodes if (n.get("id") or "").startswith("s-fx-add-") and isinstance(n.get("bounds"), list)
                               and n["bounds"][1] >= 40 and n["bounds"][3] <= height - 40), None)
                dy = 150.0 if b[1] < 40 else -150.0
                if anchor:
                    ab = anchor["bounds"]
                    a.call("ui.wheel", {"x": (ab[0] + ab[2]) / 2, "y": (ab[1] + ab[3]) / 2, "dy": dy, "viewport": vp})
                time.sleep(0.4)
        if wanted in a.ids(vp):
            return
    raise RuntimeError("canvas effect never added")


@state("s-fx-01")
def fx01(a):
    a.cmd("jobs.run", {"job": "ImageEffects"})
    a.wait_drawn("image-effects")
    a.fill("image-effects", "s-fx-preset-name", "Visual")
    fx_add_canvas(a)
    time.sleep(2.0)
    return "image-effects", None


@state("s-fx-02")
def fx02(a):
    fx01(a)
    a.click("s-fx-package", "image-effects")
    a.wait_id("image-effects", "s-fx-02")
    a.fill("image-effects", "s-fx-pack-output", "Visual.sxie")
    return "image-effects", None


@state("s-fx-03")
def fx03(a):
    fx01(a)
    a.click("s-fx-effect-clear", "image-effects")
    a.wait_id("image-effects", "s-fx-03")
    return "image-effects", None


# ---------------- batch 6: pipeline dialogs, upload entries, tiles ----------------
def pipeline_cfg(a, **patch):
    base = {"afterCapture": 0, "saveDir": os.path.join(a.personal, "Screenshots"), "recoveryDir": os.path.join(a.personal, "Recovery"),
            "namePattern": "shot", "fileExistAction": "UniqueName", "imageFormat": "PNG", "autoUseJpeg": False, "autoUseJpegSize": 2048,
            "autoJpegQuality": False, "thumbnailWidth": 200, "thumbnailHeight": 0, "thumbnailName": "-thumbnail",
            "thumbnailCheckSize": False, "playSound": False, "showToast": False}
    base.update(patch)
    a.cmd("tasks.configure_pipeline", base)


def capture_full(a, flags="SaveImageToFile", wait_idle=True):
    a.cmd("capture.fullscreen", {"settings": {"UseDefaultAfterCaptureJob": False, "AfterCaptureJob": flags}})
    if wait_idle:
        a.quiet(15)


@state("s-pipe-04", "mock")
def pipe04(a):
    a.quiet(15)
    pipeline_cfg(a, fileExistAction="Ask")
    a.set_setting("DefaultTaskSettings.ImageSettings.FileExistAction", "Ask")
    capture_full(a)
    capture_full(a, wait_idle=False)
    a.wait_drawn("file-exists", 25)
    return "file-exists", None


@state("s-pipe-05", "mock")
def pipe05(a):
    a.quiet(15)
    a.set_setting("ShowLargeFileSizeWarning", 1)
    f = os.path.join(a.personal, "e2e-input", "big.bin"); os.makedirs(os.path.dirname(f), exist_ok=True)
    open(f, "wb").write(b"\0" * 1_500_000)
    a.cmd("jobs.run", {"job": "FileUpload", "file": f})
    a.wait_drawn("upload-confirm", 25)
    return "upload-confirm", None


@state("s-pipe-06", "mock")
def pipe06(a):
    a.quiet(15)
    a.set_setting("ShowMultiUploadWarning", True)
    d = os.path.join(a.personal, "e2e-input", "many"); os.makedirs(d, exist_ok=True)
    for i in range(11):
        open(os.path.join(d, f"f{i}.txt"), "w").write("x" * (10 + i))
    a.cmd("jobs.run", {"job": "FileUpload", "file": d})
    a.wait_drawn("upload-confirm", 25)
    return "upload-confirm", None


@state("s-shell-12", "mock")
def shell12(a):
    a.quiet(15)
    pipeline_cfg(a)
    capture_full(a, "ShowQuickTaskMenu", wait_idle=False)
    a.wait_drawn("quick-task-menu", 25)
    return "quick-task-menu", None


@state("s-shell-01a", "mock")
def shell01a(a):
    a.quiet(15)
    pipeline_cfg(a)
    capture_full(a); capture_full(a)
    wait(lambda: any((i or "").startswith("s-main-tile-image-") for i in a.ids("main")), 20, "tiles")
    time.sleep(1.0)
    return "main", None


def upl(a, text, job, vp):
    a.call("platform.fake.clipboard.write", {"text": text})
    a.cmd("jobs.run", {"job": job})
    a.wait_drawn(vp, 25)
    return vp, None


@state("s-upl-01", "mock")
def upl01(a):
    return upl(a, "hello clipboard", "ClipboardUploadWithContentViewer", "clipboard-upload")


@state("s-upl-02", "mock")
def upl02(a):
    return upl(a, "https://example.com/page", "UploadURL", "url-upload")


@state("s-upl-03", "mock")
def upl03(a):
    return upl(a, "https://example.com/page", "ShortenURL", "url-upload")


# ---------------- batch 7: the rest ----------------
PERMS = json.dumps({"screen-recording": "denied", "accessibility": "granted", "input-monitoring": "unknown"})


@state("s-new-01", "perms")
def new01(a):
    a.wait_drawn("onboarding", 30)
    return "onboarding", None


@state("s-com-08", "update")
def com08(a):
    wait(lambda: True, 1)
    time.sleep(3)
    a.call("platform.fake.clock.advance", {"ms": 60000})
    a.wait_drawn("update-message", 30)
    return "update-message", None


@state("s-com-07")
def com07(a):
    ed_open_file(a, "print.png", 120, 80, (128, 128, 128, 255))
    a.click("bb-print", "editor")
    a.wait_drawn("print-options", 20)
    return "print-options", None


@state("s-cap-02", "overlay")
def cap02(a):
    a.cmd("jobs.run", {"job": "ScreenColorPicker"})
    a.wait_drawn("screen-color-picker", 25)
    time.sleep(0.8)
    a.hover(41, 31, "screen-color-picker")
    time.sleep(0.5)
    return "screen-color-picker", None


@state("s-cu-01a")
def cu01a(a):
    item = {"Version": "20.0.0", "Name": "Mock host", "DestinationType": "ImageUploader, FileUploader",
            "RequestMethod": "POST", "RequestURL": "https://example.com/upload", "Body": "MultipartFormData",
            "FileFormName": "file", "URL": "{json:link}"}
    a.call("settings.patch", {}) if False else None
    # same document the helper writes
    patch = {"CustomUploadersList": [item], "CustomImageUploaderSelected": 0, "CustomFileUploaderSelected": 0,
             "CustomTextUploaderSelected": 0, "CustomURLShortenerSelected": 0, "CustomSocialNetworkUploaderSelected": 0}
    a.cmd("settings.patch_uploaders", {"patch": patch}) if False else None
    raise RuntimeError("needs uploaders document patch command")


@state("s-new-03")
def new03(a):
    settings_page(a, "settings")
    a.click("s-control-importexisting", "settings")
    a.wait_id("import-wizard", "s-import-browse")
    a.wait_drawn("import-wizard")
    return "import-wizard", None


@state("s-dest-07")
def dest07(a):
    a.wait_drawn("main")
    a.call("tray.pick", {"id": "tool:RemoteStorageBrowser"})
    a.wait_drawn("remote-storage", 20)
    return "remote-storage", None


@state("s-new-09")
def new09(a):
    pic_job(a, "OCR", "ocr")
    a.click_label("ocr", "Manage")
    a.wait_drawn("ocr-packs", 15)
    return "ocr-packs", None


# ---------------- batch 8: forced-size recaptures (same id as the suite, own output folder) ----------------
CU_ITEM = {"Version": "20.0.0", "Name": "Mock host", "DestinationType": "ImageUploader, FileUploader, TextUploader",
           "RequestMethod": "POST", "RequestURL": "https://example.com/upload", "Body": "MultipartFormData",
           "FileFormName": "file", "URL": "{json:link}"}


def seed_cu(a):
    a.cmd("settings.set", {"section": "uploaders", "path": "CustomUploadersList", "value": [CU_ITEM]})
    for m in ("CustomImageUploaderSelected", "CustomTextUploaderSelected", "CustomFileUploaderSelected",
              "CustomURLShortenerSelected", "CustomURLSharingServiceSelected"):
        a.cmd("settings.set", {"section": "uploaders", "path": m, "value": 0})
    a.quiet(5)


def open_cu(a):
    a.wait_drawn("main")
    a.click("s-main-nav-window-custom-uploader-settings")
    a.wait_id("custom-uploader-settings", "s-cu-01")
    a.wait_drawn("custom-uploader-settings")


@state("s-cu-01")
def cu01(a):
    seed_cu(a)
    open_cu(a)
    a.click("s-cu-01-item-0", "custom-uploader-settings")
    a.click("s-cu-01-tab-request", "custom-uploader-settings")
    a.resize("custom-uploader-settings", 1000, 700)
    return "custom-uploader-settings", None


@state("s-cu-01a")
def cu01a(a):
    seed_cu(a)
    open_cu(a)
    a.click("s-cu-01-item-0", "custom-uploader-settings")
    a.click("s-cu-01-tab-response", "custom-uploader-settings")
    a.click("s-cu-01-test-syntax", "custom-uploader-settings")
    a.wait_id("custom-uploader-settings", "s-cu-01a")
    return "custom-uploader-settings", None


@state("s-dest-01")
def dest01(a):
    a.wait_drawn("main")
    a.click("s-main-nav-window-destination-settings")
    a.wait_drawn("destination-settings")
    a.resize("destination-settings", 1000, 700)
    return "destination-settings", None


@state("s-cap-05")
def cap05(a):
    a.cmd("jobs.run", {"job": "AutoCapture"}); a.wait_drawn("auto-capture")
    a.resize("auto-capture", 460, 498)
    return "auto-capture", None


@state("s-com-06")
def com06(a):
    a.cmd("jobs.run", {"job": "ColorPicker"}); a.wait_drawn("color-picker")
    a.resize("color-picker", 790, 600)
    return "color-picker", None


@state("s-pin-01")
def pin01(a):
    a.cmd("pin.run", {}); a.wait_id("pin-startup", "pin-startup-clipboard")
    a.resize("pin-startup", 560, 360)
    return "pin-startup", None


@state("s-tool-24")
def tool24(a):
    a.cmd("jobs.run", {"job": "Ruler"}); a.wait_drawn("ruler")
    a.resize("ruler", 320, 200)
    return "ruler", None


# ---------------- batch 9: more forced-size recaptures (registry keys end in @f, files are saved under the plain id) ----------------
def forced(sid, launch, w, h, vp, opener):
    def fn(a):
        opener(a)
        a.resize(vp, w, h)
        return vp, None
    STATES[sid + "@f"] = (launch, fn)


forced("s-cap-03", "plain", 900, 618, "scrolling-capture", lambda a: (a.cmd("jobs.run", {"job": "ScrollingCapture"}), a.wait_drawn("scrolling-capture")))
forced("s-tool-02", "plain", 680, 520, "image-splitter", lambda a: (a.cmd("jobs.run", {"job": "ImageSplitter"}), a.wait_drawn("image-splitter")))
forced("s-tool-25", "plain", 620, 820, "mouse-highlighter", lambda a: (a.cmd("jobs.run", {"job": "MouseHighlighter"}), a.wait_drawn("mouse-highlighter")))
forced("s-tool-22", "windows", 580, 520, "borderless-window", lambda a: (a.cmd("jobs.run", {"job": "BorderlessWindow"}), a.wait_drawn("borderless-window")))
forced("s-shell-13", "plain", 1000, 700, "quick-task-editor", lambda a: (a.cmd("quick_tasks.open_editor", {}), a.wait_drawn("quick-task-editor")))


@state("s-new-06", "noffmpeg")
def new06(a):
    a.cmd("jobs.run", {"job": "VideoConverter"})
    a.wait_drawn("dialog", 25)
    time.sleep(0.5)
    return "dialog", None


@state("s-cap-03")
def cap03(a):
    a.cmd("jobs.run", {"job": "ScrollingCapture"})
    a.wait_drawn("scrolling-capture")
    return "scrolling-capture", None


@state("s-com-07")
def com07(a):
    a.cmd("print.edit_settings", {})
    a.wait_drawn("print-options", 20)
    time.sleep(0.4)
    return "print-options", None
