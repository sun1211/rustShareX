//! The egui windows of the data tools (QR, hash checker, metadata viewer, directory indexer) and what they share.

pub mod kit;

use egui::Context;
use serde_json::json;
use sx_contracts::origin::Origin;
use sx_kernel::Request;
use sx_shell::intents::Intent;
use sx_shell::windows::WindowCx;

/// Queues a command for the shell and asks for a frame, which is where the shell runs its intents.
pub fn push_run(ctx: &Context, cx: &mut WindowCx<'_>, request: Request) {
    cx.intents.push(Intent::Run(request));
    sx_ui_kit::repaint::for_intent(ctx);
}

/// Starts every file the tools queued for upload as a task (the files already exist on disk, §11.4).
pub fn push_uploads(ctx: &Context, cx: &mut WindowCx<'_>, queued: Vec<String>) {
    // One file task per queued file
    for path in queued {
        push_run(
            ctx,
            cx,
            Request::new("tasks.start_file", Origin::Ui).params(json!({ "path": path })),
        );
    }
}
