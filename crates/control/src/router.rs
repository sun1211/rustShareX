//! Method routing of the control channel (App. D §2 method table).
//!
//! Original: none. Ported from: `$TS` `__sharexTest`. Each method group goes to one owner: `engine.*` and
//! `state.inspect` to the UI-thread queue, `ui.*` to the accessibility bridge, `app.*` here. Methods whose fakes do not
//! exist yet answer an explicit `unsupported` error naming the missing piece, never a silent success.

use crate::bridge::UiBridge;
use crate::engine::EngineQueue;
use crate::wire::Handler;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Default wait of `app.settle`.
const SETTLE_DEFAULT_MS: u64 = 5_000;

/// Routes authenticated requests.
pub struct Router {
    ui: UiBridge,
    engine: Arc<EngineQueue>,
    quit: Arc<dyn Fn(bool) + Send + Sync>,
}

impl Router {
    /// `quit(force)` asks the app to end.
    pub fn new(ui: UiBridge, engine: Arc<EngineQueue>, quit: Arc<dyn Fn(bool) + Send + Sync>) -> Self {
        Self { ui, engine, quit }
    }

    /// `app.settle`: waits until the engine and the UI are idle, or fails listing what is still busy.
    fn settle(&self, params: &Value) -> Result<Value, String> {
        let timeout = Duration::from_millis(params["timeout_ms"].as_u64().unwrap_or(SETTLE_DEFAULT_MS));
        let start = Instant::now();
        // Retry until idle or out of time
        loop {
            let mut busy = self.engine.busy()?;
            // The UI counts as busy until its repaint delays are long and no input is queued
            if !self.ui.settle(Duration::from_millis(50)) {
                busy.push("ui".to_owned());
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
        // The `ui.*` group has its own implementation
        if let Some(answer) = self.ui.call(method, params) {
            return answer;
        }
        // One arm per method
        match method {
            "engine.commands" => self.engine.commands(),
            "engine.execute" => {
                let id = params["id"].as_str().ok_or("`id` must be a string")?;
                self.engine.execute(id, params["params"].clone())
            }
            "state.inspect" => self
                .engine
                .inspect(params["feature"].as_str(), params["since"].as_u64()),
            "app.settle" => self.settle(params),
            "app.quit" => {
                (self.quit)(params["force"].as_bool().unwrap_or(false));
                Ok(json!({}))
            }
            // The fakes behind these are built with the cards that own them (E2E env table, App. D §2)
            m if m.starts_with("platform.fake.") || m == "app.reset" => Err(format!(
                "unsupported: `{m}` needs the E2E fakes, which are not built yet"
            )),
            other => Err(format!("unknown method {other}")),
        }
    }
}
