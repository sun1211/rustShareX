//! Starts the control channel inside the app (architect §9.1 step 12; compiled only with the feature `e2e`).
//!
//! Original: none. Ported from: `$TS` `apps/desktop/src/main/e2e-hooks.ts`. Both `SHAREX_CONTROL_PORT` and
//! `SHAREX_CONTROL_TOKEN` must be set, otherwise nothing listens.

use crate::app::TrayPicks;
use crate::logging::Logger;
use eframe::egui::Context;
use serde_json::{Value, json};
use std::sync::Arc;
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
    // The windows a test can address: the main window and the R5-12 toast and pipeline dialogs
    for kind in [
        ViewportKind::Main,
        ViewportKind::Toast,
        ViewportKind::QuickTaskMenu,
        ViewportKind::AfterCapture,
        ViewportKind::FileExists,
        ViewportKind::UploadConfirm,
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
    let router = Router::new(ui, Arc::clone(&queue), quit_fn).with_extension(tray_extension(
        tray.menu,
        tray.picks,
        ctx.clone(),
    ));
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
