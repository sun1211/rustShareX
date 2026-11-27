//! Starts the control channel inside the app (architect §9.1 step 12; compiled only with the feature `e2e`).
//!
//! Original: none. Ported from: `$TS` `apps/desktop/src/main/e2e-hooks.ts`. Both `SHAREX_CONTROL_PORT` and
//! `SHAREX_CONTROL_TOKEN` must be set, otherwise nothing listens.

use crate::logging::Logger;
use eframe::egui::Context;
use std::sync::Arc;
use sx_control::{ControlConfig, EngineQueue, Router, UiBridge};
use sx_kernel::Dispatcher;
use sx_shell::{QuitIntent, ViewportKind};

/// Starts the listener when both variables are set. The returned hook belongs in the frame loop: it answers the
/// engine calls on the UI thread and keeps the server alive for as long as the app lives.
pub fn start(
    ctx: &Context,
    quit: QuitIntent,
    log: &Logger,
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<crate::app::FrameHook> {
    // No variables, no listener
    let config = ControlConfig::from_env(env)?;
    let ui = UiBridge::new();
    ui.install(ctx);
    ui.name_viewport(ViewportKind::Main.id());
    let wake_ctx = ctx.clone();
    let queue = EngineQueue::new(Arc::new(move || wake_ctx.request_repaint()));
    let quit_ctx = ctx.clone();
    // `app.quit` asks the shell to close on its next frame; `force` has no extra effect yet
    let quit_fn: Arc<dyn Fn(bool) + Send + Sync> = Arc::new(move |_force| {
        quit.request();
        quit_ctx.request_repaint();
    });
    let router = Router::new(ui, Arc::clone(&queue), quit_fn);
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
