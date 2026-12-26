//! Starts the control channel inside the app (architect §9.1 step 12; compiled only with the feature `e2e`).
//!
//! Original: none. Ported from: `$TS` `apps/desktop/src/main/e2e-hooks.ts`. Both `SHAREX_CONTROL_PORT` and
//! `SHAREX_CONTROL_TOKEN` must be set, otherwise nothing listens.

use crate::app::{TrayObserver, TrayPicks};
use crate::logging::Logger;
use egui::Context;
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};
use sx_control::{ControlConfig, EngineQueue, Extension, Router, UiBridge};
use sx_kernel::Dispatcher;
use sx_platform::tray::TrayMenuItem;
use sx_shell::{QuitIntent, ViewportKind};
use sx_ui_kit::waker::UiWaker;

/// Launch options of the e2e app on macOS: the app does not make itself the active app when it starts.
///
/// winit calls `activateIgnoringOtherApps(true)` once the event loop is up (`app_state.rs`, default of
/// `activate_ignoring_other_apps`), which takes the keyboard from the developer's own app on every test launch. The tests
/// drive the app over the control channel, so it never needs the OS focus; its windows still open on screen.
#[cfg(target_os = "macos")]
pub fn launch_without_activation(
    mut options: crate::ui_host::NativeOptions,
) -> crate::ui_host::NativeOptions {
    use winit::platform::macos::EventLoopBuilderExtMacOS as _;
    // eframe hands the event loop builder to this hook before it builds the loop
    options.event_loop_builder = Some(Box::new(|builder| {
        // `false` leaves the app inactive when another app is the active one
        builder.with_activate_ignoring_other_apps(false);
    }));
    options
}

/// A tray row as JSON: id, translated label, enabled and the nested rows (no actions, nothing user-supplied).
pub fn tray_rows_json(items: &[TrayMenuItem]) -> Value {
    Value::Array(
        items
            .iter()
            .map(|item| {
                json!({
                    "id": item.id,
                    "label": item.label,
                    "enabled": item.enabled,
                    "children": tray_rows_json(&item.children),
                })
            })
            .collect(),
    )
}

/// The `tray.*` methods: `tray.menu` lists the rows the OS tray shows now, `tray.state` the icon (shown, tooltip, white
/// variant, progress), `tray.pick {id}` chooses a row as a click would, `tray.click {button}` clicks the icon.
fn tray_extension(probe: TrayProbe, waker: UiWaker) -> Extension {
    let TrayProbe {
        observer,
        picks,
        tray,
    } = probe;
    // Each method is answered here, anything else falls through to the built-in methods
    Arc::new(move |method, params| match method {
        // The rows the app last gave the tray
        "tray.menu" => Some(Ok(json!({ "items": tray_rows_json(&observer.snapshot().menu) }))),
        // The icon as the app last applied it
        "tray.state" => {
            let snapshot = observer.snapshot();
            Some(Ok(json!({
                "shown": snapshot.shown,
                "tooltip": snapshot.tooltip,
                "white": snapshot.white,
                "progress": snapshot.progress,
                "refreshes": snapshot.refreshes,
            })))
        }
        // A click reaches the app through the tray's own sink, as the OS callback does; a hidden icon gets none
        "tray.click" => Some(match params["button"].as_str() {
            Some(name @ ("click" | "middle-click" | "double-click")) => {
                // The button name picks the event the OS would send
                let event = match name {
                    "click" => sx_platform::tray::TrayEvent::Click,
                    "middle-click" => sx_platform::tray::TrayEvent::MiddleClick,
                    _ => sx_platform::tray::TrayEvent::DoubleClick,
                };
                let delivered = tray.visible();
                // Only a shown icon can be clicked
                if delivered {
                    tray.emit(event);
                }
                Ok(json!({ "delivered": delivered }))
            }
            _ => Err("`button` must be click, middle-click or double-click".to_owned()),
        }),
        // A pick needs a string id
        "tray.pick" => Some(match params["id"].as_str() {
            // The row id goes through the same queue as a native tray click
            Some(id) => {
                picks.push(id.to_owned());
                waker.wake();
                Ok(json!("queued"))
            }
            None => Err("`id` must be a string".to_owned()),
        }),
        _ => None,
    })
}

/// The permission inspector `SHAREX_E2E_PERMISSIONS` describes: a JSON object of `slug: "granted" | "denied" |
/// "unknown"`; a slug it does not name stays undecided, and an undecided one is granted when asked.
pub fn fake_permissions(json: &str) -> sx_platform::fake::FakePermissions {
    use sx_platform::permissions::{PermissionKind, PermissionStatus};
    let fake = sx_platform::fake::FakePermissions::new();
    // A text that is not an object leaves every permission undecided
    let Ok(Value::Object(answers)) = serde_json::from_str::<Value>(json) else {
        return fake;
    };
    // One answer per known slug
    for (kind, slug) in [
        (PermissionKind::ScreenRecording, "screen-recording"),
        (PermissionKind::Accessibility, "accessibility"),
        (PermissionKind::InputMonitoring, "input-monitoring"),
        (PermissionKind::Microphone, "microphone"),
        (PermissionKind::Camera, "camera"),
    ] {
        // The named answer becomes the current status; anything else is undecided
        match answers.get(slug).and_then(Value::as_str) {
            Some("granted") => fake.set(kind, PermissionStatus::Granted),
            Some("denied") => {
                fake.set(kind, PermissionStatus::Denied);
            }
            // The OS cannot tell (`$TS` "unknown")
            Some("unknown") => fake.fail_reads(kind),
            _ => fake.set(kind, PermissionStatus::NotDetermined),
        }
    }
    fake
}

/// The recording fakes the e2e build puts into the platform bundle; the `platform.fake.*` methods read them.
#[derive(Clone)]
pub struct Fakes {
    /// The clipboard.
    pub clipboard: sx_platform::fake::RecordingClipboard,
    /// The launcher (URLs, paths, reveal).
    pub launcher: sx_platform::fake::RecordingLauncher,
    /// The sound player.
    pub sound: sx_platform::fake::RecordingSoundPlayer,
    /// The global hotkeys (registrations and injected presses).
    pub hotkeys: sx_platform::fake::FakeGlobalHotkeys,
    /// The file, folder and colour pickers: a test queues each answer, an empty queue is a cancel.
    pub dialogs: sx_platform::fake::ScriptedDialogs,
    /// The printer: the jobs it was given.
    pub printer: sx_platform::fake::RecordingPrinter,
    /// The shell's clock when `SHAREX_E2E_FAKE_CLOCK` is on: it moves only by `platform.fake.clock.advance`.
    pub clock: Option<sx_kernel::scheduler::FakeClock>,
}

/// The fakes of this process, set once before the platform is composed.
static FAKES: OnceLock<Fakes> = OnceLock::new();

/// The clock the shell runs on: the manual one of `SHAREX_E2E_FAKE_CLOCK`, or the real one.
pub fn shell_clock() -> Arc<dyn sx_kernel::scheduler::Clock> {
    // A registered manual clock replaces the real one
    match FAKES.get().and_then(|fakes| fakes.clock.clone()) {
        Some(clock) => Arc::new(clock),
        None => Arc::new(sx_kernel::scheduler::SystemClock::new()),
    }
}

/// Registers the fakes for the control channel.
pub fn register_fakes(fakes: Fakes) {
    // A second registration is ignored: the first bundle is the one in use
    let _ = FAKES.set(fakes);
}

/// The real screen capturer, kept for the screenshots of secondary windows.
static SCREEN: OnceLock<Arc<dyn sx_platform::capture::ScreenCapturer>> = OnceLock::new();

/// Registers the real screen capturer (before a capture fixture replaces it in the platform).
pub fn register_screen(capturer: Arc<dyn sx_platform::capture::ScreenCapturer>) {
    // A second registration is ignored: the first capturer is the one in use
    let _ = SCREEN.set(capturer);
}

/// The reply of `app.windowshot`: the picture as a PNG with its size, the scale (pixels per point) and the window's outer
/// rectangle on the screen (points: x, y, width, height, null while unplaced). `rgba` holds `width` x `height` pixels.
fn shot_reply(
    (width, height, rgba): (usize, usize, &[u8]),
    ppp: f32,
    outer: Option<egui::Rect>,
    params: &Value,
) -> Result<Value, String> {
    // Encoding failure is reported to the caller
    let png = sx_control::png_rgba(width as u32, height as u32, rgba)?;
    // An optional path keeps a copy for the failure bundle
    if let Some(path) = params["path"].as_str() {
        // A failed copy only loses the bundle file
        let _ = std::fs::write(path, &png);
    }
    // `scale` is the window's own pixels per point, so the reader never has to guess it from the picture
    let outer = outer.map(|o| json!([o.min.x, o.min.y, o.width(), o.height()]));
    Ok(json!({
        "width": width, "height": height, "scale": ppp, "outer": outer, "png": sx_control::base64(&png),
    }))
}

/// The content of a window from its own pixels (owner decision D7): the platform renders only that window, so nothing in front
/// of it, no wallpaper and no other app shows. The result is checked against the size the window says it has; a picture of
/// another size is an error, never returned. `Err(None)` means the OS cannot (the caller crops the screen instead).
fn own_window_content(
    capturer: &Arc<dyn sx_platform::capture::ScreenCapturer>,
    title: Option<String>,
    (inner, outer): (egui::Rect, egui::Rect),
    ppp: f32,
) -> Result<(usize, usize, Vec<u8>), Option<String>> {
    let request = sx_platform::capture::OwnWindowRequest {
        title: title.unwrap_or_default(),
        outer: [
            f64::from(outer.min.x),
            f64::from(outer.min.y),
            f64::from(outer.width()),
            f64::from(outer.height()),
        ],
    };
    // The window's own pixels, or the reason there are none
    let frame = match capturer.capture_own_window(&request, &sx_contracts::cancel::CancelToken::default()) {
        Ok(frame) => frame,
        // This OS has no such call: the screen crop stays the way for it
        Err(sx_platform::PlatformError::Unsupported(_)) => return Err(None),
        // A window that is not on the screen (or a failed grab) is reported, not replaced by another picture
        Err(error) => return Err(Some(error.to_string())),
    };
    // The picture must be the whole window (title bar included), as large as the window says, within two pixels
    let whole = (
        (outer.width() * ppp).round() as i64,
        (outer.height() * ppp).round() as i64,
    );
    // A picture of another size is another window (or a wrong place), whatever it shows
    if (i64::from(frame.image.width) - whole.0).abs() > 2
        || (i64::from(frame.image.height) - whole.1).abs() > 2
    {
        // Refused with both sizes in the message
        return Err(Some(format!(
            "the window picture is {}x{} but the window is {}x{} pixels",
            frame.image.width, frame.image.height, whole.0, whole.1
        )));
    }
    // The content starts below the title bar: the inner rectangle's offset inside the outer one, in pixels
    let (ox, oy) = (
        ((inner.min.x - outer.min.x) * ppp).round() as u32,
        ((inner.min.y - outer.min.y) * ppp).round() as u32,
    );
    let (w, h) = (
        (inner.width() * ppp).round() as u32,
        (inner.height() * ppp).round() as u32,
    );
    // Exactly the content rectangle, or an error: a clipped picture is never passed on as the window
    let content = sx_platform::native::frame::crop(&frame.image, ox, oy, w, h).ok_or_else(|| {
        Some(format!(
            "the content {w}x{h} at ({ox}, {oy}) is not inside the window picture {}x{}",
            frame.image.width, frame.image.height
        ))
    })?;
    Ok((w as usize, h as usize, content.data.to_vec()))
}

/// `app.windowshot` (the client's `screenshot` of a secondary window): eframe cannot read back an immediate viewport, so the
/// window's content is taken from the platform, from the window's own pixels (`own_window_content`); only where the OS cannot
/// do that, the content rectangle is cropped out of a real screen capture. `None` leaves the main window to the bridge.
fn window_shot(params: &Value) -> Option<Result<Value, String>> {
    let name = params["viewport"].as_str().filter(|n| *n != "main")?;
    // While the UI stack is Down there is no window to shoot
    let Some(ctx) = current_ctx() else {
        return Some(Err(sx_control::ui_state::UI_DOWN.to_owned()));
    };
    // Without a capturer the bridge answers (and times out for an immediate viewport)
    let capturer = SCREEN.get()?;
    let id = egui::ViewportId::from_hash_of(name);
    // The window's content rectangle and its outer rectangle (with the title bar) in points, its title, and the factor
    let (rect, outer, title, ppp) = ctx.input_for(id, |i| {
        let info = i.viewport();
        (
            info.inner_rect,
            info.outer_rect,
            info.title.clone(),
            info.native_pixels_per_point.unwrap_or(1.0),
        )
    });
    // A window not yet placed has no rectangle to crop to
    let Some(rect) = rect else {
        // Tell the caller which viewport is unplaced
        return Some(Err(format!("viewport `{name}` has no window rectangle")));
    };
    // The level the app gave the window, to put it back after the shot
    let level = ctx.viewport_for(id, |viewport| viewport.builder.window_level);
    // 1. The window's own pixels, when the window says where it is
    if let Some(outer) = outer {
        // The OS does not paint a window that other windows (an IDE, a terminal) cover completely, so its picture would be the
        // empty window: float it above them for the shot (a floating level activates nothing) and give it time to paint
        ctx.send_viewport_cmd_to(
            id,
            egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop),
        );
        std::thread::sleep(std::time::Duration::from_millis(600));
        let content = own_window_content(capturer, title, (rect, outer), ppp);
        // The picture is taken (or failed): the window goes back to the level the app gave it
        ctx.send_viewport_cmd_to(
            id,
            egui::ViewportCommand::WindowLevel(level.unwrap_or(egui::WindowLevel::Normal)),
        );
        // Each outcome: a picture, a refusal to pass on, or "this OS cannot" (then the crop below)
        match content {
            Ok((w, h, rgba)) => return Some(shot_reply((w, h, &rgba), ppp, Some(outer), params)),
            Err(Some(message)) => return Some(Err(message)),
            Err(None) => {}
        }
    }
    // 2. Fallback for an OS without the call: crop a screen capture
    // The shot is a crop of the screen, so any window on top of this one (an IDE, a terminal) would be in it:
    // float the window above the other apps' windows and give the OS time to restack. `Focus` would do the same but
    // also make the test app the active app, which takes the keyboard from the developer's own app (and the e2e build
    // drops every `Focus`, see `sx_control::bridge`); a floating level does not activate anything
    ctx.send_viewport_cmd_to(
        id,
        egui::ViewportCommand::WindowLevel(egui::WindowLevel::AlwaysOnTop),
    );
    std::thread::sleep(std::time::Duration::from_millis(400));
    let request = sx_platform::capture::DisplayCaptureRequest::default();
    // Capture every display, then crop the window out of the one that holds it
    let captured = capturer.capture_displays(&request, &sx_contracts::cancel::CancelToken::default());
    // The picture is taken (or failed): the window goes back to the level the app gave it, so a window that floats by
    // design (a pin, the viewer) keeps floating and every other one stops
    ctx.send_viewport_cmd_to(
        id,
        egui::ViewportCommand::WindowLevel(level.unwrap_or(egui::WindowLevel::Normal)),
    );
    // Only a successful capture has frames to crop from
    let frames = match captured {
        Ok(frames) => frames,
        // A failed capture is reported as is
        Err(error) => return Some(Err(error.to_string())),
    };
    // The window's top-left corner and size in physical pixels
    let (left, top) = (f64::from(rect.min.x * ppp), f64::from(rect.min.y * ppp));
    let (width, height) = (
        (rect.width() * ppp).round() as usize,
        (rect.height() * ppp).round() as usize,
    );
    // The display that holds the window's corner
    let Some(frame) = frames.iter().find(|f| {
        left >= f.bounds.x
            && top >= f.bounds.y
            && left < f.bounds.x + f.bounds.width
            && top < f.bounds.y + f.bounds.height
    }) else {
        // A window off every display cannot be captured
        return Some(Err(format!("no display holds the window `{name}`")));
    };
    // The crop origin inside that display's picture
    let (ox, oy) = (
        (left - frame.bounds.x).round() as usize,
        (top - frame.bounds.y).round() as usize,
    );
    let stride = frame.image.width as usize * 4;
    let mut rgba = Vec::with_capacity(width * height * 4);
    // Copy the window's rows, clipping at the display's edge
    for row in oy..(oy + height).min(frame.image.height as usize) {
        let start = row * stride + ox * 4;
        let end = (start + width * 4).min((row + 1) * stride);
        rgba.extend_from_slice(&frame.image.data[start..end]);
    }
    let rows = rgba.len() / (width * 4).max(1);
    Some(shot_reply((width, rows, &rgba), ppp, outer, params))
}

/// The editor hub of this process, set once when the app is composed.
static EDITOR: OnceLock<sx_feature_editor::EditorHub> = OnceLock::new();

/// Registers the editor hub for `editor.probe` and `editor.pixel`.
pub fn register_editor(hub: sx_feature_editor::EditorHub) {
    // Switching the probe on makes the window publish its state every frame
    hub.enable_probe();
    // A second registration is ignored: the first hub is the one in use
    let _ = EDITOR.set(hub);
}

/// The control bridge of this process, set once when the control channel starts.
static BRIDGE: OnceLock<UiBridge> = OnceLock::new();

/// The egui context of the UI stack while there is one: `app.windowshot` reads the windows through it. The context goes with the
/// stack (plan v7 card K7-09), so nothing else may keep a clone of it.
static CURRENT_CTX: std::sync::Mutex<Option<Context>> = std::sync::Mutex::new(None);

/// The context of the UI stack, `None` while it is Down.
fn current_ctx() -> Option<Context> {
    CURRENT_CTX.lock().ok().and_then(|slot| slot.clone())
}

/// Sets or clears the context of the UI stack.
fn set_current_ctx(ctx: Option<Context>) {
    if let Ok(mut slot) = CURRENT_CTX.lock() {
        *slot = ctx;
    }
}

/// The UI stack goes Down: the context is let go, so it can be dropped.
pub fn ui_released() {
    set_current_ctx(None);
    // The bridge keeps no context and no tree of the windows that are gone
    if let Some(bridge) = BRIDGE.get() {
        bridge.release();
    }
}

/// How many egui contexts exist now, for the gauge `live_contexts`.
static LIVE_CONTEXTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Lives in the data of an egui context and counts it until the context is dropped: the gauge `live_contexts` is 0 only when no
/// clone of a context outlives the UI stack that built it (plan v7 card K7-09, teardown step "egui Context").
struct ContextProbe;

impl ContextProbe {
    /// A context exists: one more on the gauge.
    fn new() -> Self {
        let now = LIVE_CONTEXTS.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        crate::counters::set("live_contexts", now);
        Self
    }
}

impl Drop for ContextProbe {
    /// The context is gone: one less on the gauge.
    fn drop(&mut self) {
        let now = LIVE_CONTEXTS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) - 1;
        crate::counters::set("live_contexts", now);
    }
}

/// Puts the probe into the data of `ctx`; it is dropped with the context.
fn track_context(ctx: &Context) {
    ctx.data_mut(|data| {
        data.insert_temp(
            egui::Id::unique("e2e-context-probe"),
            Arc::new(ContextProbe::new()),
        )
    });
}

/// The UI stack was built again with `ctx`: the control bridge and the window shots use the new context.
pub fn ui_built(ctx: &Context) {
    // The new context is counted
    track_context(ctx);
    // The bridge watches the passes of every window through a plugin of the context
    if let Some(bridge) = BRIDGE.get() {
        bridge.install(ctx);
    }
    set_current_ctx(Some(ctx.clone()));
}

/// Tells the control channel the main window was shown or hidden, for `window.state`.
pub fn note_main_window_visible(visible: bool) {
    // Without a control channel nothing is told
    if let Some(bridge) = BRIDGE.get() {
        bridge.note_main_window_visible(visible);
    }
}

/// The scrolling window's signal of this process, set once when the app is composed.
static SCROLLING: OnceLock<Arc<sx_feature_scrolling::ScrollingSignal>> = OnceLock::new();

/// Registers the signal so `app.openWindow` can show the scrolling capture window at rest.
pub fn register_scrolling(signal: Arc<sx_feature_scrolling::ScrollingSignal>) {
    // A second registration is ignored: the first signal is the one in use
    let _ = SCROLLING.set(signal);
}

/// `app.openWindow {kind}` opens a window without running its job, as the old test hook `openWindow` did. Only the scrolling
/// capture window needs it: its job starts a capture at once.
fn open_window_extension(signal: Arc<sx_feature_scrolling::ScrollingSignal>, waker: UiWaker) -> Extension {
    Arc::new(move |method, params| {
        // Only `app.openWindow` is answered here
        if method != "app.openWindow" {
            return None;
        }
        let kind = text_param(params, "kind").unwrap_or_default();
        // The other windows open through their own jobs
        if kind != "scrolling-capture" {
            return Some(Err(format!(
                "unsupported: `app.openWindow` opens scrolling-capture only, not `{kind}`"
            )));
        }
        signal.show();
        waker.wake();
        Some(Ok(json!("opened")))
    })
}

/// The toolbar hub of this process, set once when the app is composed.
static TOOLBAR: OnceLock<Arc<sx_feature_actions_toolbar::ToolbarHub>> = OnceLock::new();

/// Registers the toolbar hub so `app.reset` can close the editors a test left open.
pub fn register_toolbar(hub: Arc<sx_feature_actions_toolbar::ToolbarHub>) {
    // A second registration is ignored: the first hub is the one in use
    let _ = TOOLBAR.set(hub);
}

/// The uploaders' window host of this process, set once when the app is composed.
static UPLOAD_DIALOGS: OnceLock<Arc<crate::upload_host::UploadDialogs>> = OnceLock::new();

/// Registers the uploaders' window host for `upload.dialog.ask` and `upload.dialog.result`.
pub fn register_upload_dialogs(dialogs: Arc<crate::upload_host::UploadDialogs>) {
    // A second registration is ignored: the first host is the one in use
    let _ = UPLOAD_DIALOGS.set(dialogs);
}

/// The `upload.dialog.*` methods: `upload.dialog.ask {kind, payload}` asks one of the uploaders' questions exactly as an upload
/// thread does (the window opens, the asking thread waits) and answers `{id}` at once; `upload.dialog.result {id}` answers
/// `{done, answer}`, where `answer` is `null` for a cancelled question. Test infrastructure with no `$TS` counterpart: the mock
/// host serves HTTP only, so the server trust prompt of an FTPS or SFTP upload cannot be reached by a real upload here.
fn upload_dialogs_extension(dialogs: Arc<crate::upload_host::UploadDialogs>) -> Extension {
    use std::sync::Mutex;
    use sx_feature_upload::prompts::{DialogHost, dialog_size, parser_select_size};
    // One slot per question: `None` while it waits, the answer (itself optional) once it ended
    let slots: Arc<Mutex<Vec<Option<Option<Value>>>>> = Arc::default();
    // One arm per method of this extension; every other method belongs to the other extensions
    Arc::new(move |method, params| match method {
        "upload.dialog.ask" => {
            // The kind picks the window size, like the engine's own table
            let kind = params["kind"].as_str().unwrap_or_default().to_owned();
            let options: Vec<String> = params["payload"]["options"]
                .as_array()
                .map(|o| o.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
                .unwrap_or_default();
            let refs: Vec<&str> = options.iter().map(String::as_str).collect();
            // The select sizes itself to its options, every other kind has a fixed size
            let size = if kind == "parser-select" {
                Some(parser_select_size(&refs))
            } else {
                dialog_size(&kind)
            };
            // A kind the engine has no window size for is the caller's mistake
            let Some(size) = size else {
                // Stop here: nothing is asked
                return Some(Err(format!("unknown dialog kind `{kind}`")));
            };
            // The payload travels as the uploaders' own JSON value type
            let Ok(payload) = sx_sharex_json::to_value(&params["payload"]) else {
                // Stop here: nothing is asked
                return Some(Err("the payload is not JSON".to_owned()));
            };
            // The slot exists before the thread starts, so a result can be asked at once
            let id = {
                let mut slots = slots.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                slots.push(None);
                slots.len() - 1
            };
            let (host, store) = (Arc::clone(&dialogs), Arc::clone(&slots));
            // The asking thread waits for the user, like an upload thread does
            std::thread::spawn(move || {
                let answer = host
                    .ask(&kind, payload, size)
                    .and_then(|v| sx_sharex_json::from_value::<Value>(&v).ok());
                let mut slots = store.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                // The slot of this question gets the answer
                if let Some(slot) = slots.get_mut(id) {
                    *slot = Some(answer);
                }
            });
            Some(Ok(json!({ "id": id })))
        }
        "upload.dialog.result" => {
            let id = params["id"].as_u64().and_then(|i| usize::try_from(i).ok());
            let slots = slots.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            // An unknown id is the caller's mistake; a waiting question is not done yet
            match id.and_then(|i| slots.get(i)) {
                None => Some(Err("unknown question id".to_owned())),
                Some(None) => Some(Ok(json!({ "done": false, "answer": null }))),
                Some(Some(answer)) => Some(Ok(json!({ "done": true, "answer": answer }))),
            }
        }
        _ => None,
    })
}

/// The prompts a test asked for through the control channel and what the user answered, shared by the control thread (which asks)
/// and the UI thread (which shows them): `prompts.select` and `prompts.error` open dialogs that no product flow asks yet.
pub struct PromptHook {
    /// The asked prompts the UI thread has not shown yet, with the slot of their answer.
    asked: std::sync::Mutex<Vec<(usize, sx_shell::prompts::PromptKind)>>,
    /// One slot per asked prompt: `None` while it waits, the answer once it was given.
    answers: std::sync::Mutex<Vec<Option<Value>>>,
    /// Asks the UI for a frame. The control thread queues a prompt and returns, so without this nothing draws the prompt until some
    /// other frame happens to come (the 100 ms eframe used to put on the frames of a parked window hid that).
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl PromptHook {
    /// A hook that calls `wake` after it queued a prompt.
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self {
            asked: std::sync::Mutex::default(),
            answers: std::sync::Mutex::default(),
            wake,
        }
    }

    /// Queues a prompt and returns the slot its answer will be in.
    fn ask(&self, kind: sx_shell::prompts::PromptKind) -> usize {
        // The slot exists before the prompt is shown, so a result can be asked at once
        let mut answers = self
            .answers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        answers.push(None);
        let slot = answers.len() - 1;
        self.asked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((slot, kind));
        // The prompt is in the queue before the UI is asked for the frame that shows it
        (self.wake)();
        slot
    }
}

/// The UI thread's half of [`PromptHook`]: shows what was asked and hands the answers back; run once per frame.
pub struct PromptPump {
    hook: Arc<PromptHook>,
    /// The prompts on screen with the slot of their answer.
    shown: Vec<(usize, sx_shell::prompts::PromptId)>,
}

impl PromptPump {
    /// The pump of `hook`.
    pub fn new(hook: Arc<PromptHook>) -> Self {
        Self {
            hook,
            shown: Vec::new(),
        }
    }

    /// Shows the prompts that arrived and stores the answers of the ones the user answered.
    pub fn pump(&mut self, shell: &mut sx_shell::Shell) {
        use sx_shell::prompts::PromptAnswer;
        // 1. Each new prompt goes to the shell's dialog window, in the order it was asked
        let asked = std::mem::take(
            &mut *self
                .hook
                .asked
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        // Each asked prompt is queued in the shell and remembered with its slot
        for (slot, kind) in asked {
            self.shown.push((slot, shell.prompt(kind)));
        }
        // 2. Each answered prompt leaves its answer in its slot; the others stay on screen
        let on_screen = std::mem::take(&mut self.shown);
        // Each prompt on screen is asked once whether the user answered it
        for (slot, id) in on_screen {
            // Not answered yet: the window is still open
            let Some(answer) = shell.take_answer(id) else {
                self.shown.push((slot, id));
                continue;
            };
            let mut answers = self
                .hook
                .answers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // Only the answers of the two asked kinds are told; any other kind is not asked through this hook
            answers[slot] = Some(match answer {
                PromptAnswer::Select(chosen) => json!({ "selected": chosen }),
                PromptAnswer::Error(action) => json!({ "action": format!("{action:?}") }),
                // The other kinds are not asked through this hook
                PromptAnswer::Message(_)
                | PromptAnswer::Input(_)
                | PromptAnswer::Output
                | PromptAnswer::ParserSelect(_)
                | PromptAnswer::Email(_)
                | PromptAnswer::Youtube(_)
                | PromptAnswer::ServerTrust(_) => json!({ "other": true }),
            });
        }
    }
}

/// The prompt hook of this process, set once when the app is composed.
static PROMPTS: OnceLock<Arc<PromptHook>> = OnceLock::new();

/// Registers the prompt hook for `prompts.select`, `prompts.error` and `prompts.result`.
pub fn register_prompt_hook(hook: Arc<PromptHook>) {
    // A second registration is ignored: the first hook is the one in use
    let _ = PROMPTS.set(hook);
}

/// A text member of `params`, `None` when it is missing or not text.
fn text_param(params: &Value, key: &str) -> Option<String> {
    params[key].as_str().map(str::to_owned)
}

/// The `prompts.*` methods (test hooks, no `$TS` counterpart beyond `test-api.ts` "shows a generic dialog with a fixed payload"):
/// `prompts.select {title, message?, options: [{id, label}]}` and `prompts.error {message, details?, unhandled?,
/// can_send_bug_report?, has_log_file?}` open the dialog and answer `{id}` at once; `prompts.result {id}` answers
/// `{done, answer}` (`{selected}` for a select, `{action}` for an error window; `answer` is null until it was answered).
fn prompts_extension(hook: Arc<PromptHook>) -> Extension {
    use sx_shell::prompts::{ErrorWindowRequest, PromptKind, SelectBoxOption, SelectBoxRequest};
    // One arm per method of this extension; every other method belongs to the other extensions
    Arc::new(move |method, params| match method {
        "prompts.select" => {
            // The options keep their order; an option needs both its id and its text
            let options: Option<Vec<SelectBoxOption>> = params["options"].as_array().map(|list| {
                list.iter()
                    .filter_map(|o| {
                        Some(SelectBoxOption {
                            id: text_param(o, "id")?,
                            label: text_param(o, "label")?,
                        })
                    })
                    .collect()
            });
            // A request without a title or options is the caller's mistake
            let (Some(title), Some(options)) = (text_param(params, "title"), options) else {
                // Stop here: nothing is asked
                return Some(Err("`prompts.select` needs `title` and `options`".to_owned()));
            };
            let kind = PromptKind::Select(SelectBoxRequest {
                title,
                message: text_param(params, "message"),
                options,
            });
            Some(Ok(json!({ "id": hook.ask(kind) })))
        }
        "prompts.error" => {
            // The message is the one required member
            let Some(message) = text_param(params, "message") else {
                // Stop here: nothing is asked
                return Some(Err("`prompts.error` needs `message`".to_owned()));
            };
            let flag = |key: &str, default: bool| params[key].as_bool().unwrap_or(default);
            let kind = PromptKind::Error(ErrorWindowRequest {
                message,
                details: text_param(params, "details").unwrap_or_default(),
                unhandled: flag("unhandled", true),
                can_send_bug_report: flag("can_send_bug_report", false),
                has_log_file: flag("has_log_file", false),
            });
            Some(Ok(json!({ "id": hook.ask(kind) })))
        }
        "prompts.result" => {
            let id = params["id"].as_u64().and_then(|i| usize::try_from(i).ok());
            let answers = hook
                .answers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // An unknown id is the caller's mistake; a waiting prompt is not done yet
            match id.and_then(|i| answers.get(i)) {
                None => Some(Err("unknown prompt id".to_owned())),
                Some(None) => Some(Ok(json!({ "done": false, "answer": null }))),
                Some(Some(answer)) => Some(Ok(json!({ "done": true, "answer": answer }))),
            }
        }
        _ => None,
    })
}

/// The pin hub of this process, set once when the app is composed.
static PIN: OnceLock<sx_feature_pin::PinHub> = OnceLock::new();

/// Registers the pin hub for `pin.probe`.
pub fn register_pin(hub: sx_feature_pin::PinHub) {
    // A second registration is ignored: the first hub is the one in use
    let _ = PIN.set(hub);
}

/// `pin.probe`: the pins (newest last) with scale, opacity, bounds and picture size, plus the start-up and options windows.
fn pin_extension(hub: sx_feature_pin::PinHub) -> Extension {
    // One method; anything else is not ours
    Arc::new(move |method, _params| {
        // Only `pin.probe` is answered here
        if method != "pin.probe" {
            return None;
        }
        // Geometry and state only: never the picture or any path
        let pins: Vec<Value> = hub
            .entries()
            .iter()
            .map(|e| {
                json!({
                    "id": e.id,
                    "scale": e.state.scale,
                    "opacity": e.state.opacity,
                    "minimized": e.state.minimized,
                    "imageWidth": e.picture.width(),
                    "imageHeight": e.picture.height(),
                    "bounds": e.bounds.map(|b| json!({"x": b.x, "y": b.y, "width": b.width, "height": b.height})),
                })
            })
            .collect();
        let startup = hub.startup();
        let options = hub.options();
        Some(Ok(json!({
            "count": pins.len(),
            "pins": pins,
            "startupOpen": startup.open && !startup.hidden,
            "startupError": startup.error.map(|m| m.key()),
            "awaitingRegion": hub.is_awaiting_region(),
            "optionsOpen": hub.options_open(),
            "options": {
                "initialScale": options.initial_scale,
                "initialOpacity": options.initial_opacity,
                "borderSize": options.border_size,
                "border": options.border,
                "shadow": options.shadow,
            },
        })))
    })
}

/// The viewer hub of this process, set once when the app is composed.
static VIEWER: OnceLock<sx_feature_viewer::ViewerHub> = OnceLock::new();

/// Registers the viewer hub for `viewer.probe`.
pub fn register_viewer(hub: sx_feature_viewer::ViewerHub) {
    // A second registration is ignored: the first hub is the one in use
    let _ = VIEWER.set(hub);
}

/// `viewer.probe`: the open sessions and what the window drew (zoom, window and monitor rectangles).
fn viewer_extension(hub: sx_feature_viewer::ViewerHub) -> Extension {
    Arc::new(move |method, _params| {
        // Only `viewer.probe` is answered here
        if method != "viewer.probe" {
            return None;
        }
        let current = hub.current();
        let session = current.and_then(|id| hub.session(id));
        let probe = hub.probe();
        // Counts and geometry only: never a path or a picture
        Some(Ok(json!({
            "open": current.is_some(),
            "sessions": hub.count(),
            "count": session.as_ref().map_or(0, |s| s.files.len()),
            "index": session.as_ref().map_or(0, |s| s.index),
            "zoom": probe.zoom,
            "window": probe.window,
            "monitor": probe.monitor,
        })))
    })
}

/// `editor.probe` (the window state of the last frame) and `editor.pixel` (one pixel of the document picture).
fn editor_extension(hub: sx_feature_editor::EditorHub) -> Extension {
    // One arm per editor method; anything else is not ours
    Arc::new(move |method, params| match method {
        // The state snapshot; null while no editor window has drawn
        "editor.probe" => Some(Ok(hub.probe().map_or(Value::Null, |p| p.json))),
        // A core command the window applies on its next frame (`{op: style|select|deselect, ...}`)
        "editor.core" => {
            hub.push_command(params.clone());
            Some(Ok(json!("queued")))
        }
        // The RGBA of one pixel of the picture
        "editor.pixel" => {
            let at = |key: &str| params.get(key).and_then(Value::as_u64).unwrap_or(0);
            let (x, y) = (at("x"), at("y"));
            // No picture published yet means no pixel to answer
            let Some(image) = hub.probe().and_then(|p| p.image) else {
                // Answer null instead of failing the probe
                return Some(Ok(Value::Null));
            };
            // Outside the picture there is no pixel
            if x >= u64::from(image.width()) || y >= u64::from(image.height()) {
                return Some(Ok(Value::Null));
            }
            // Four bytes per pixel, rows top to bottom
            let offset = ((y * u64::from(image.width()) + x) * 4) as usize;
            // A missing byte range (a short buffer) reads as null
            Some(Ok(match image.data().get(offset..offset + 4) {
                Some(px) => json!([px[0], px[1], px[2], px[3]]),
                None => Value::Null,
            }))
        }
        _ => None,
    })
}

/// The width and height in a PNG's IHDR chunk.
fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    // Width and height are the two big-endian words at offsets 16 and 20
    let word = |at: usize| {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    };
    Some((word(16)?, word(20)?))
}

/// `platform.fake.clipboard.read`, `platform.fake.shell.log`, `platform.fake.sound.log` and `app.reset` (`queue` runs the commands
/// the reset needs on the UI thread).
fn fakes_extension(fakes: Fakes, queue: Arc<EngineQueue>) -> Extension {
    use sx_platform::clipboard::Clipboard;
    use sx_platform::fake::LaunchCall;
    use sx_platform::sound::Sound;
    // One arm per fake method; anything else is not ours
    Arc::new(move |method, params| {
        // One arm per fake method of the platform
        match method {
        // What the clipboard holds, one kind at a time
        "platform.fake.clipboard.read" => {
            let image = fakes.clipboard.read_image().ok().flatten();
            let size = image
                .as_ref()
                .and_then(|i| png_size(&i.bytes))
                .map(|(width, height)| json!({ "width": width, "height": height }));
            let files: Vec<String> = fakes
                .clipboard
                .read_files()
                .unwrap_or_default()
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            Some(Ok(json!({
                "text": fakes.clipboard.read_text().ok().flatten(),
                "hasImage": image.is_some(),
                "imageSize": size,
                "files": files,
            })))
        }
        // A test puts text, or the PNG at `file`, on the clipboard; no text and no file empties it
        "platform.fake.clipboard.write" => {
            // The clipboard source: text, a PNG file, or neither
            let result: Result<(), String> = match (params.get("text").and_then(Value::as_str), params.get("file").and_then(Value::as_str)) {
                // Text wins when both are given
                (Some(text), _) => fakes.clipboard.write_text(text).map_err(|e| e.to_string()),
                // A file that can be read becomes the clipboard image
                (None, Some(file)) => match std::fs::read(file) {
                    Ok(bytes) => fakes.clipboard.write_image(&bytes).map_err(|e| e.to_string()),
                    // An unreadable file is the caller's mistake
                    Err(error) => return Some(Err(error.to_string())),
                },
                // The inherent clear of the recording fake empties it
                (None, None) => {
                    fakes.clipboard.clear();
                    Ok(())
                }
            };
            Some(result.map(|()| json!("written")))
        }
        // The launcher calls, oldest first
        "platform.fake.shell.log" => Some(Ok(Value::Array(
            fakes
                .launcher
                .calls()
                .into_iter()
                // Each recorded launch becomes one log entry
                .map(|c| match c {
                    LaunchCall::Url(u) => json!({ "kind": "url", "target": u }),
                    LaunchCall::Path(p) => json!({ "kind": "path", "target": p.to_string_lossy() }),
                    LaunchCall::Reveal(p) => json!({ "kind": "reveal", "target": p.to_string_lossy() }),
                })
                .collect(),
        ))),
        // The sounds played, oldest first
        "platform.fake.sound.log" => Some(Ok(Value::Array(
            fakes
                .sound
                .played()
                .into_iter()
                // A built-in tone is named, a file is a path
                .map(|s| match s {
                    Sound::Builtin(n) => json!(format!("builtin:{n}")),
                    Sound::File(p) => json!(format!("file:{}", p.to_string_lossy())),
                })
                .collect(),
        ))),
        // `{ms}` moves the manual clock; the timers that fell due fire on the frame this call waits for
        "platform.fake.clock.advance" => {
            // Without the switch there is no manual clock to move
            let Some(clock) = &fakes.clock else {
                return Some(Err(
                    "unsupported: `platform.fake.clock.advance` needs SHAREX_E2E_FAKE_CLOCK=1".to_owned(),
                ));
            };
            let ms = params["ms"].as_u64().unwrap_or(0);
            clock.advance(std::time::Duration::from_millis(ms));
            // A frame ran when the answer came back: the due timers were moved into the inbox
            let _ = queue.busy();
            Some(Ok(json!({ "advancedMs": ms })))
        }
        // The accelerators registered with the OS, as spelled by the registering feature
        "platform.fake.hotkeys.list" => Some(Ok(json!(fakes.hotkeys.accelerators()))),
        // A press of the registered accelerator `params.accelerator`; `pressed` is false when none matches
        "platform.fake.hotkeys.press" => {
            let accelerator = params["accelerator"].as_str().unwrap_or_default();
            Some(Ok(
                json!({ "pressed": fakes.hotkeys.press_accelerator(accelerator) }),
            ))
        }
        // `{kind: open|save|folder|color, path | color}` queues the answer of the next picker; no path is a cancel
        "platform.fake.dialogs.answer" => {
            let path = params["path"].as_str().map(std::path::PathBuf::from);
            // One queue per picker kind
            match params["kind"].as_str().unwrap_or_default() {
                "open" => fakes.dialogs.answer_open(path.into_iter().collect()),
                "save" => fakes.dialogs.answer_save(path),
                "folder" => fakes.dialogs.answer_folder(path),
                "color" => {
                    // A colour answer is four bytes; anything else is a cancel
                    let bytes: Vec<u8> = params["color"]
                        .as_array()
                        .map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as u8)).collect())
                        .unwrap_or_default();
                    fakes.dialogs.answer_color(<[u8; 4]>::try_from(bytes).ok());
                }
                // A dialog kind the fake does not script is the caller's mistake
                other => return Some(Err(format!("unknown dialog kind `{other}`"))),
            }
            Some(Ok(json!("queued")))
        }
        // The titles of the pickers shown, oldest first
        "platform.fake.dialogs.shown" => Some(Ok(Value::Array(
            fakes
                .dialogs
                .shown()
                .into_iter()
                .map(|d| json!({ "title": d.title, "fileName": d.file_name, "extensions": d.extensions }))
                .collect(),
        ))),
        // The print jobs: picture size and copies only, never pixels
        "platform.fake.print.log" => Some(Ok(Value::Array(
            fakes
                .printer
                .jobs()
                .into_iter()
                .map(|(width, height, settings)| {
                    json!({ "width": width, "height": height, "copies": settings.copies })
                })
                .collect(),
        ))),
        // A reset empties every recorder so a test starts clean
        "app.reset" => {
            fakes.clipboard.clear();
            fakes.launcher.clear();
            fakes.sound.clear();
            fakes.dialogs.clear();
            fakes.printer.clear();
            // An editor session left over by the last test is cancelled, which closes its window
            if let Some(hub) = EDITOR.get() {
                // Nothing active means nothing to close
                if let Some(active) = hub.active() {
                    hub.finish(active.id, sx_feature_editor::hub::SessionOutcome::Cancelled);
                }
            }
            // The toolbar editors a test left open go too: a test that opens one expects the saved list in it
            if let Some(hub) = TOOLBAR.get() {
                hub.set_editor(false);
                hub.set_quick_editor(false);
            }
            // A browser sign-in a test left waiting is cancelled like the window's Cancel button does, which closes its window and
            // lets its job end (a failed run of the command, say with no upload feature, leaves nothing waiting)
            let _ = queue.execute("upload.account.cancel", Value::Null);
            // The window closes in the pass after the command, so a lookup right after the reset does not find it
            if let Some(bridge) = BRIDGE.get() {
                bridge.wait_command_effects();
            }
            Some(Ok(json!("reset")))
        }
        _ => None,
    }
    })
}

/// Chains two extensions: the first that answers wins.
fn chain(first: Extension, second: Extension) -> Extension {
    Arc::new(move |method, params| first(method, params).or_else(|| second(method, params)))
}

/// `app.panic {message}` panics on a new thread named `e2e-panic` (the app keeps running: only that thread unwinds). It is how a test
/// raises the unhandled-exception window the way a bug would; the hook and the window are the product's own.
#[allow(
    clippy::panic,
    reason = "the call exists to raise a real panic for the panic hook (D9) to report"
)]
fn panic_extension() -> Extension {
    Arc::new(|method, params| {
        // Only `app.panic` is answered here
        if method != "app.panic" {
            return None;
        }
        let message = text_param(params, "message").unwrap_or_else(|| "e2e panic".to_owned());
        // The thread is detached: nobody joins a panic that is meant to be reported by the hook
        let spawned = std::thread::Builder::new()
            .name("e2e-panic".to_owned())
            .spawn(move || panic!("{message}"));
        Some(spawned.map(|_| Value::from("queued")).map_err(|e| e.to_string()))
    })
}

/// What the `tray.*` methods need: what the tray shows now, the queue the tray callback feeds and the tray itself.
pub struct TrayProbe {
    /// The rows and the icon state the app keeps current.
    pub observer: TrayObserver,
    /// The queue of chosen rows.
    pub picks: TrayPicks,
    /// The tray state, to deliver a click through its sink.
    pub tray: sx_platform::native::desktop::tray::NativeTray,
}

/// How often the watcher looks at its parent.
#[cfg(unix)]
const PARENT_POLL: std::time::Duration = std::time::Duration::from_millis(500);

/// Blocks until `parent_id` stops returning `expected`; true once it changed (the launcher is gone).
#[cfg(any(unix, test))]
fn watch_parent(expected: u32, every: std::time::Duration, mut parent_id: impl FnMut() -> u32) -> bool {
    // Poll until the parent id differs: a dead parent leaves the process adopted by init (pid 1 or a subreaper).
    while parent_id() == expected {
        std::thread::sleep(every);
    }
    true
}

/// Ends the app when the test process named by `SHAREX_E2E_PARENT_PID` exits without closing it (a per-file session
/// lives in a static that never drops, so nothing else would stop the app).
#[cfg(unix)]
fn spawn_parent_watch(env: &dyn Fn(&str) -> Option<String>) {
    // Without the variable (a manual run) the app lives on its own.
    let Some(expected) = env("SHAREX_E2E_PARENT_PID").and_then(|v| v.parse::<u32>().ok()) else {
        return;
    };
    std::thread::spawn(move || {
        // Returns only once the launcher is gone, then the app exits at once.
        watch_parent(expected, PARENT_POLL, std::os::unix::process::parent_id);
        std::process::exit(0);
    });
}

/// Starts the listener when both variables are set. The returned hook belongs in the frame loop: it answers the
/// engine calls on the UI thread and keeps the server alive for as long as the app lives.
pub fn start(
    ctx: &Context,
    waker: UiWaker,
    ui_state: Arc<sx_control::ui_state::UiStateCell>,
    quit: QuitIntent,
    log: &Logger,
    tray: TrayProbe,
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<crate::app::FrameHook> {
    // No variables, no listener
    let config = ControlConfig::from_env(env)?;
    #[cfg(unix)]
    spawn_parent_watch(env);
    let ui = UiBridge::new();
    ui.install(ctx);
    // The first context is counted too
    track_context(ctx);
    set_current_ctx(Some(ctx.clone()));
    // The app tells the bridge when it shows or hides the main window (see `note_main_window_visible`)
    let _ = BRIDGE.set(ui.clone());
    // The windows a test can address: the main window, the R5-12 toast and pipeline dialogs and the R5-13 settings
    for kind in [
        ViewportKind::Main,
        ViewportKind::Onboarding,
        ViewportKind::About,
        ViewportKind::DebugLog,
        ViewportKind::StartScreen,
        ViewportKind::Settings,
        ViewportKind::HotkeySettings,
        ViewportKind::TaskSettings,
        ViewportKind::Toast,
        // The shell's message box (S-COM-01): a test answers a question such as the delete confirmation
        ViewportKind::Dialog,
        ViewportKind::QuickTaskMenu,
        ViewportKind::AfterCapture,
        ViewportKind::BeforeUpload,
        ViewportKind::ImageEffectsChoice,
        ViewportKind::FileExists,
        ViewportKind::AfterUpload,
        ViewportKind::UploadConfirm,
        ViewportKind::ClipboardUpload,
        ViewportKind::UrlUpload,
        ViewportKind::TextUpload,
        ViewportKind::Response,
        ViewportKind::Drop,
        ViewportKind::History,
        ViewportKind::ImageHistory,
        ViewportKind::RemoteStorage,
        ViewportKind::DestinationSettings,
        ViewportKind::CustomUploaderSettings,
        ViewportKind::OauthListener,
        ViewportKind::BackupDialog,
        ViewportKind::ImportWizard,
        ViewportKind::ImportReport,
        ViewportKind::Editor,
        ViewportKind::ImageEffects,
        ViewportKind::Pin,
        ViewportKind::PinStartup,
        ViewportKind::PinOptions,
        ViewportKind::Viewer,
        ViewportKind::Ocr,
        ViewportKind::OcrPacks,
        ViewportKind::QrCode,
        ViewportKind::HashChecker,
        ViewportKind::MetadataTool,
        ViewportKind::DirectoryIndexer,
        ViewportKind::AnalyzeImage,
        ViewportKind::AnalyzeOptions,
        ViewportKind::BackgroundRemover,
        ViewportKind::ImageCombiner,
        ViewportKind::ImageSplitter,
        ViewportKind::ImageResizer,
        ViewportKind::ImageConverter,
        ViewportKind::ImageWatermark,
        ViewportKind::ImageThumbnailer,
        ViewportKind::ImageComparer,
        ViewportKind::IconConverter,
        ViewportKind::ColorPicker,
        ViewportKind::ScreenColorPicker,
        ViewportKind::Ruler,
        ViewportKind::MouseHighlighter,
        ViewportKind::MouseOverlay,
        ViewportKind::BorderlessWindow,
        ViewportKind::InspectWindow,
        ViewportKind::ClipboardViewer,
        ViewportKind::MonitorTest,
        ViewportKind::NetworkMonitor,
        ViewportKind::RecorderBar,
        ViewportKind::RecorderBorder,
        ViewportKind::RecorderSetup,
        ViewportKind::FfmpegOptions,
        ViewportKind::Downloader,
        ViewportKind::FfmpegMissing,
        ViewportKind::VideoConverter,
        ViewportKind::VideoThumbnailer,
        ViewportKind::VideoTrimmer,
        ViewportKind::VideoPlayer,
        ViewportKind::GifMaker,
        ViewportKind::GifTrimmer,
        ViewportKind::Studio,
        ViewportKind::StudioHud,
        ViewportKind::StudioWebcam,
        ViewportKind::ScrollingCapture,
        ViewportKind::AutoCapture,
        // The toolbar windows (S-SHELL-09, S-SHELL-10, S-SHELL-13): the strip, its editor and the quick task editor
        ViewportKind::ActionsToolbar,
        ViewportKind::ActionsToolbarEditor,
        ViewportKind::QuickTaskEditor,
        // The print windows (S-COM-07, S-COM-07a): the options and the preview
        ViewportKind::PrintOptions,
        ViewportKind::PrintPreview,
        // The update question (S-COM-08)
        ViewportKind::UpdateMessage,
        // The frame around the region a scrolling capture scrolls (S-CAP-04)
        ViewportKind::ScrollBorder,
    ] {
        ui.name_viewport(kind.id());
    }
    // The region overlay has one window per display; a test addresses them by display index
    for index in 1..=8 {
        ui.name_viewport(&sx_feature_capture::ui::overlay::window_name(&index.to_string()));
    }
    // The control threads reach the app through the waker, never through a context: the context goes with the UI stack
    let wake_queue = waker.clone();
    let queue = EngineQueue::new(Arc::new(move || wake_queue.wake()));
    let quit_waker = waker.clone();
    // `app.quit` asks the shell to close on its next frame; `force` has no extra effect yet
    let quit_fn: Arc<dyn Fn(bool) + Send + Sync> = Arc::new(move |_force| {
        quit.request();
        quit_waker.wake();
    });
    let tray_ext = tray_extension(tray, waker.clone());
    // The fakes join the tray methods when the platform carries them
    let extension = match FAKES.get() {
        Some(fakes) => chain(tray_ext, fakes_extension(fakes.clone(), Arc::clone(&queue))),
        None => tray_ext,
    };
    // The editor probe joins when the app registered its hub
    let extension = match EDITOR.get() {
        Some(hub) => chain(extension, editor_extension(hub.clone())),
        None => extension,
    };
    // The uploaders' questions can be asked by a test when the app registered its window host
    let extension = match UPLOAD_DIALOGS.get() {
        Some(dialogs) => chain(extension, upload_dialogs_extension(Arc::clone(dialogs))),
        None => extension,
    };
    // The prompt hook joins when the app registered it
    let extension = match PROMPTS.get() {
        Some(hook) => chain(extension, prompts_extension(Arc::clone(hook))),
        None => extension,
    };
    // `app.panic` raises a real panic on a new thread, which the panic hook turns into the error window
    let extension = chain(extension, panic_extension());
    // The pin probe joins when the app registered its hub
    let extension = match PIN.get() {
        Some(hub) => chain(extension, pin_extension(hub.clone())),
        None => extension,
    };
    // The viewer probe joins when the app registered its hub
    let extension = match VIEWER.get() {
        Some(hub) => chain(extension, viewer_extension(hub.clone())),
        None => extension,
    };
    // The window hook joins when the app registered the scrolling signal
    let extension = match SCROLLING.get() {
        Some(signal) => chain(
            extension,
            open_window_extension(Arc::clone(signal), waker.clone()),
        ),
        None => extension,
    };
    // Secondary windows are shot from the real screen
    let extension = chain(
        Arc::new(move |method, params| {
            // Only `app.windowshot` is answered here
            if method == "app.windowshot" {
                window_shot(params)
            } else {
                None
            }
        }),
        extension,
    );
    let router = Router::new(ui, Arc::clone(&queue), quit_fn)
        .with_extension(extension)
        .with_ui_state(ui_state);
    // A port that cannot be bound is logged; the app still runs
    let server = match sx_control::start(&config, router) {
        Ok(server) => server,
        Err(error) => {
            log.info(&format!("control channel failed: {error}"));
            // A port that cannot be bound leaves the app running without a channel
            return None;
        }
    };
    log.info(&format!("control channel listening on {}", server.addr()));
    Some(Box::new(move |dispatcher: &mut Dispatcher| {
        // The server lives as long as this hook
        let _ = &server;
        queue.pump(dispatcher);
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [UI-S-04-39] The e2e permission answers (`$TS` `PermissionState`): "unknown" is a permission the OS cannot tell
    /// about (the checklist shows "Needs attention"); a slug the text does not name stays undecided.
    #[test]
    fn an_unknown_permission_answer_cannot_be_read() {
        use sx_platform::permissions::{PermissionInspector, PermissionKind, PermissionStatus};
        // One answer of each kind: refused, unknown, and a permission left out
        let fake = fake_permissions(r#"{"screen-recording":"denied","input-monitoring":"unknown"}"#);
        assert!(
            fake.status(PermissionKind::InputMonitoring).is_err(),
            "unknown must not read as a status"
        );
        assert_eq!(
            fake.status(PermissionKind::ScreenRecording).ok(),
            Some(PermissionStatus::Denied)
        );
        assert_eq!(
            fake.status(PermissionKind::Camera).ok(),
            Some(PermissionStatus::NotDetermined)
        );
    }

    /// The watcher ends the app once the test process that launched it is gone (the leak of a never-dropped session).
    #[test]
    fn orphan_watch_fires_when_the_parent_changes() {
        let parent = std::sync::atomic::AtomicU32::new(42);
        let mut polls = 0;
        // The parent id changes on the third poll, as when the test binary exits and init adopts the app.
        let fired = watch_parent(42, std::time::Duration::from_millis(1), || {
            polls += 1;
            // The third poll sees the parent change
            if polls == 3 {
                parent.store(1, std::sync::atomic::Ordering::SeqCst);
            }
            parent.load(std::sync::atomic::Ordering::SeqCst)
        });
        assert!(fired);
        assert_eq!(polls, 3);
    }

    /// Rows keep their nesting, enabled state and label; nothing else leaves the process.
    #[test]
    fn tray_rows_json_keeps_nesting_and_state() {
        // A disabled child inside an enabled parent
        let leaf = TrayMenuItem {
            id: "a".into(),
            label: "A".into(),
            enabled: false,
            children: Vec::new(),
        };
        let parent = TrayMenuItem {
            id: "p".into(),
            label: "P".into(),
            enabled: true,
            children: vec![leaf],
        };
        let json = tray_rows_json(&[parent]);
        assert_eq!(json[0]["label"], "P");
        assert_eq!(json[0]["children"][0]["id"], "a");
        assert_eq!(json[0]["children"][0]["enabled"], false);
    }

    /// `tray.pick` queues the id for the UI thread; `tray.menu` answers the snapshot; other methods pass.
    #[test]
    fn tray_methods_queue_picks_and_answer_the_menu() {
        // The extension over an empty menu and a fresh pick queue
        let picks = TrayPicks::default();
        let ext = tray_extension(
            TrayProbe {
                observer: TrayObserver::default(),
                picks: picks.clone(),
                tray: sx_platform::native::desktop::tray::NativeTray::new(),
            },
            UiWaker::from_fn(|_| {}),
        );
        assert_eq!(ext("tray.menu", &json!({})), Some(Ok(json!({"items": []}))));
        assert_eq!(ext("tray.pick", &json!({"id": "x"})), Some(Ok(json!("queued"))));
        assert_eq!(picks.take(), vec!["x".to_owned()]);
        assert!(ext("tray.pick", &json!({})).is_some_and(|r| r.is_err()));
        assert!(ext("ui.click", &json!({})).is_none());
    }
}
