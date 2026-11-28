//! Starts the control channel inside the app (architect §9.1 step 12; compiled only with the feature `e2e`).
//!
//! Original: none. Ported from: `$TS` `apps/desktop/src/main/e2e-hooks.ts`. Both `SHAREX_CONTROL_PORT` and
//! `SHAREX_CONTROL_TOKEN` must be set, otherwise nothing listens.

use crate::app::TrayPicks;
use crate::logging::Logger;
use eframe::egui::Context;
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};
use sx_control::{ControlConfig, EngineQueue, Extension, Router, UiBridge};
use sx_kernel::Dispatcher;
use sx_platform::tray::TrayMenuItem;
use sx_shell::{QuitIntent, ViewportKind};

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

/// The `tray.*` methods: `tray.menu` lists the rows the OS tray shows, `tray.pick {id}` chooses one as a click would.
fn tray_extension(menu: Value, picks: TrayPicks, ctx: Context) -> Extension {
    // Each method is answered here, anything else falls through to the built-in methods
    Arc::new(move |method, params| match method {
        // The menu snapshot taken when the tray was built
        "tray.menu" => Some(Ok(json!({ "items": menu }))),
        // A pick needs a string id
        "tray.pick" => Some(match params["id"].as_str() {
            // The row id goes through the same queue as a native tray click
            Some(id) => {
                picks.push(id.to_owned());
                ctx.request_repaint();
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
}

/// The fakes of this process, set once before the platform is composed.
static FAKES: OnceLock<Fakes> = OnceLock::new();

/// Registers the fakes for the control channel.
pub fn register_fakes(fakes: Fakes) {
    // A second registration is ignored: the first bundle is the one in use
    let _ = FAKES.set(fakes);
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

/// `platform.fake.clipboard.read`, `platform.fake.shell.log`, `platform.fake.sound.log` and `app.reset`.
fn fakes_extension(fakes: Fakes) -> Extension {
    use sx_platform::clipboard::Clipboard;
    use sx_platform::fake::LaunchCall;
    use sx_platform::sound::Sound;
    // One arm per fake method; anything else is not ours
    Arc::new(move |method, params| match method {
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
        // The accelerators registered with the OS, as spelled by the registering feature
        "platform.fake.hotkeys.list" => Some(Ok(json!(fakes.hotkeys.accelerators()))),
        // A press of the registered accelerator `params.accelerator`; `pressed` is false when none matches
        "platform.fake.hotkeys.press" => {
            let accelerator = params["accelerator"].as_str().unwrap_or_default();
            Some(Ok(
                json!({ "pressed": fakes.hotkeys.press_accelerator(accelerator) }),
            ))
        }
        // A reset empties every recorder so a test starts clean
        "app.reset" => {
            fakes.clipboard.clear();
            fakes.launcher.clear();
            fakes.sound.clear();
            Some(Ok(json!("reset")))
        }
        _ => None,
    })
}

/// Chains two extensions: the first that answers wins.
fn chain(first: Extension, second: Extension) -> Extension {
    Arc::new(move |method, params| first(method, params).or_else(|| second(method, params)))
}

/// What the `tray.*` methods need: the rows built at start-up and the queue the tray callback feeds.
pub struct TrayProbe {
    /// The rows as JSON (see [`tray_rows_json`]).
    pub menu: Value,
    /// The queue of chosen rows.
    pub picks: TrayPicks,
}

/// How often the watcher looks at its parent.
const PARENT_POLL: std::time::Duration = std::time::Duration::from_millis(500);

/// Blocks until `parent_id` stops returning `expected`; true once it changed (the launcher is gone).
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
        ViewportKind::QuickTaskMenu,
        ViewportKind::AfterCapture,
        ViewportKind::FileExists,
        ViewportKind::UploadConfirm,
        ViewportKind::BackupDialog,
        ViewportKind::ImportWizard,
        ViewportKind::ImportReport,
        ViewportKind::Editor,
        ViewportKind::ImageEffects,
        ViewportKind::Pin,
        ViewportKind::PinStartup,
        ViewportKind::PinOptions,
        ViewportKind::Viewer,
    ] {
        ui.name_viewport(kind.id());
    }
    let wake_ctx = ctx.clone();
    let queue = EngineQueue::new(Arc::new(move || wake_ctx.request_repaint()));
    let quit_ctx = ctx.clone();
    // `app.quit` asks the shell to close on its next frame; `force` has no extra effect yet
    let quit_fn: Arc<dyn Fn(bool) + Send + Sync> = Arc::new(move |_force| {
        quit.request();
        quit_ctx.request_repaint();
    });
    let tray_ext = tray_extension(tray.menu, tray.picks, ctx.clone());
    // The fakes join the tray methods when the platform carries them
    let extension = match FAKES.get() {
        Some(fakes) => chain(tray_ext, fakes_extension(fakes.clone())),
        None => tray_ext,
    };
    let router = Router::new(ui, Arc::clone(&queue), quit_fn).with_extension(extension);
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
        let ext = tray_extension(json!([]), picks.clone(), Context::default());
        assert_eq!(ext("tray.menu", &json!({})), Some(Ok(json!({"items": []}))));
        assert_eq!(ext("tray.pick", &json!({"id": "x"})), Some(Ok(json!("queued"))));
        assert_eq!(picks.take(), vec!["x".to_owned()]);
        assert!(ext("tray.pick", &json!({})).is_some_and(|r| r.is_err()));
        assert!(ext("ui.click", &json!({})).is_none());
    }
}
