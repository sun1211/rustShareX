//! Method routing of the control channel (App. D §2 method table).
//!
//! Original: none. Ported from: `$TS` `__sharexTest`. Each method group goes to one owner: `engine.*` and
//! `state.inspect` to the UI-thread queue, `ui.*` to the accessibility bridge, `app.*` here. Methods whose fakes do not
//! exist yet answer an explicit `unsupported` error naming the missing piece, never a silent success.

use crate::bridge::UiBridge;
use crate::counters;
use crate::engine::EngineQueue;
use crate::ui_state::{UI_DOWN, UiStateCell};
use crate::wire::Handler;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Default wait of `app.settle`.
const SETTLE_DEFAULT_MS: u64 = 5_000;
/// How long the UI may take to finish drawing before the engine is asked again. The question itself makes the app draw, so a
/// pause shorter than a slow frame would keep the UI busy for ever; a UI that is done earlier ends the wait at once.
const UI_WAIT: Duration = Duration::from_secs(1);

/// What the app adds to the channel: answers a method it owns, `None` for any other (used for `tray.*`).
pub type Extension = Arc<dyn Fn(&str, &Value) -> Option<Result<Value, String>> + Send + Sync>;

/// Routes authenticated requests.
pub struct Router {
    ui: UiBridge,
    engine: Arc<EngineQueue>,
    quit: Arc<dyn Fn(bool) + Send + Sync>,
    extension: Option<Extension>,
    /// Where the UI stack is; an app with no lifecycle stays Up.
    ui_state: Arc<UiStateCell>,
}

impl Router {
    /// `quit(force)` asks the app to end.
    pub fn new(ui: UiBridge, engine: Arc<EngineQueue>, quit: Arc<dyn Fn(bool) + Send + Sync>) -> Self {
        Self {
            ui,
            engine,
            quit,
            extension: None,
            ui_state: Arc::new(UiStateCell::default()),
        }
    }

    /// Lets the lifecycle of the UI stack drive `ui.state` and the `ui_down` answer (plan v7 card K7-09).
    #[must_use]
    pub fn with_ui_state(mut self, cell: Arc<UiStateCell>) -> Self {
        self.ui_state = cell;
        self
    }

    /// Lets the app answer the methods of its own groups (the tray menu), after the built-in groups.
    #[must_use]
    pub fn with_extension(mut self, extension: Extension) -> Self {
        self.extension = Some(extension);
        self
    }

    /// `app.settle`: waits until the engine and the UI are idle, or fails listing what is still busy.
    fn settle(&self, params: &Value) -> Result<Value, String> {
        let timeout = Duration::from_millis(params["timeout_ms"].as_u64().unwrap_or(SETTLE_DEFAULT_MS));
        let start = Instant::now();
        // Retry until idle or out of time
        loop {
            let mut busy = self.engine.busy()?;
            // A UI stack that is Down has no window, so it is idle by definition; otherwise the UI counts as busy until its
            // repaint delays are long and no input is queued
            let ui_idle = self.ui_state.get() == crate::ui_state::UiState::Down
                || self
                    .ui
                    .settle(UI_WAIT.min(timeout.saturating_sub(start.elapsed())));
            // A busy UI is named in the error
            if !ui_idle {
                // Name the windows that keep repainting, so a stuck dialog is visible in the error
                let windows = self.ui.busy_viewports();
                // No named window: the root UI itself
                busy.push(if windows.is_empty() {
                    "ui".to_owned()
                } else {
                    format!("ui ({})", windows.join(" "))
                });
            }
            // Idle on both sides is done
            if busy.is_empty() {
                return Ok(json!("ok"));
            }
            // Out of time: name what is left
            if start.elapsed() >= timeout {
                return Err(format!("settle timed out; still busy: {}", busy.join(", ")));
            }
        }
    }
}

impl Handler for Router {
    fn call(&self, method: &str, params: &Value) -> Result<Value, String> {
        // `ui.state` always answers: it is how a test learns where the stack is
        if method == "ui.state" {
            return Ok(json!({ "state": self.ui_state.get().name() }));
        }
        // The rest of `ui.*` needs a window, and a stack that is Down has none
        if method.starts_with("ui.") && self.ui_state.get() == crate::ui_state::UiState::Down {
            return Err(UI_DOWN.to_owned());
        }
        // The `ui.*` group has its own implementation
        if let Some(answer) = self.ui.call(method, params) {
            return answer;
        }
        // One arm per method
        match method {
            "engine.commands" => self.engine.commands(),
            "engine.execute" => {
                let id = params["id"].as_str().ok_or("`id` must be a string")?;
                let answer = self.engine.execute(id, params["params"].clone());
                // The windows the command opened or closed are drawn before the caller looks at them
                self.ui.wait_command_effects();
                answer
            }
            "state.inspect" => self
                .engine
                .inspect(params["feature"].as_str(), params["since"].as_u64()),
            "app.settle" => self.settle(params),
            // The counters the app registered and bumped, by name
            "app.counters" => Ok(json!({ "counters": counters::snapshot() })),
            "app.quit" => {
                (self.quit)(params["force"].as_bool().unwrap_or(false));
                Ok(json!({}))
            }
            // The fakes behind these are built with the cards that own them (E2E env table, App. D §2)
            m if m.starts_with("platform.fake.") || m == "app.reset" => {
                // The app answers the fakes it has built; the rest say so
                if let Some(answer) = self.extension.as_ref().and_then(|ext| ext(m, params)) {
                    return answer;
                }
                Err(format!(
                    "unsupported: `{m}` needs the E2E fakes, which are not built yet"
                ))
            }
            other => {
                // The app's own groups answer next; anything left is unknown
                if let Some(answer) = self.extension.as_ref().and_then(|ext| ext(other, params)) {
                    return answer;
                }
                Err(format!("unknown method {other}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A router with the app extension answers its method and still rejects the others.
    #[test]
    fn the_extension_answers_its_methods_only() {
        // A router whose extension knows only `tray.menu`
        let queue = EngineQueue::new(Arc::new(|| {}));
        let router =
            Router::new(UiBridge::new(), queue, Arc::new(|_| {})).with_extension(Arc::new(|method, _| {
                (method == "tray.menu").then(|| Ok(json!({"items": []})))
            }));
        assert_eq!(router.call("tray.menu", &json!({})), Ok(json!({"items": []})));
        assert_eq!(
            router.call("tray.other", &json!({})),
            Err("unknown method tray.other".to_owned())
        );
    }

    /// The app's fakes answer `platform.fake.*` and `app.reset`; the ones it does not build stay `unsupported`.
    #[test]
    fn the_extension_answers_fake_methods_before_they_are_unsupported() {
        // An extension that builds the clipboard fake and the reset only
        let queue = EngineQueue::new(Arc::new(|| {}));
        let router =
            Router::new(UiBridge::new(), queue, Arc::new(|_| {})).with_extension(Arc::new(|method, _| {
                // Only the two fake methods are answered
                match method {
                    "platform.fake.clipboard.read" => Some(Ok(json!({"text": null}))),
                    "app.reset" => Some(Ok(json!("ok"))),
                    _ => None,
                }
            }));
        assert_eq!(
            router.call("platform.fake.clipboard.read", &json!({})),
            Ok(json!({"text": null}))
        );
        assert_eq!(router.call("app.reset", &json!({})), Ok(json!("ok")));
        let error = router
            .call("platform.fake.clock.advance", &json!({}))
            .unwrap_err();
        assert!(error.starts_with("unsupported"), "{error}");
    }
}
