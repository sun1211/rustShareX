//! Shell tests (plan B-3): the `main` viewport, cross-thread posts and idle behaviour.
//!
//! Covers: [F-APP-01] [I13]

#![allow(clippy::expect_used, clippy::unwrap_used)]

use eframe::egui::{self, Context};
use serde::Serialize;
use std::borrow::Cow;
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_kernel::command::CommandRequest;
use sx_kernel::inbox::InboxItem;
use sx_kernel::scheduler::SystemClock;
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_shell::{Shell, ViewportKind};

/// A counter the test command bumps.
#[derive(Clone, Default, Serialize)]
struct Pings {
    count: u32,
}

/// Adds one to [`Pings`].
struct Ping;

impl Command for Ping {
    const ID: &'static str = "test.ping";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.test.ping")
    }

    fn run(ctx: &mut Ctx, _: ()) -> Result<(), CommandError> {
        // One more ping
        ctx.write::<Pings, _>(|s| s.count += 1)?;
        Ok(())
    }
}

/// A feature holding just the counter.
struct PingFeature;

impl Feature for PingFeature {
    fn id(&self) -> &'static str {
        "ping"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Core
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The slice, then its command
        ins.slice(true, Pings::default())?;
        ins.command::<Ping>()
    }
}

/// A shell on a fresh context with the ping feature.
fn shell(ctx: &Context) -> Shell {
    let kernel = KernelBuilder::new().add(PingFeature).build().expect("build");
    let dispatcher = sx_kernel::Dispatcher::new(kernel.registry, kernel.store);
    Shell::new(ctx, dispatcher, Arc::new(SystemClock::new())).expect("shell")
}

/// Runs one frame; the texture uploads are dropped on purpose (nothing renders them).
fn run_output(ctx: &Context, shell: &mut Shell) -> egui::FullOutput {
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| shell.ui_frame(ui));
    // Nothing paints here, so the deltas have no consumer
    output.textures_delta.clear();
    output
}

/// Runs one frame and returns how long egui wants to wait before the next one.
fn run_frame(ctx: &Context, shell: &mut Shell) -> Duration {
    // The root viewport's repaint delay
    run_output(ctx, shell).viewport_output[&egui::ViewportId::ROOT].repaint_delay
}

#[test]
fn main_viewport_is_open_with_its_root_id() {
    // A shell has exactly the main window
    let ctx = Context::default();
    let mut shell = shell(&ctx);
    assert_eq!(shell.viewports().open(), &[ViewportKind::Main]);
    assert_eq!(ViewportKind::Main.id(), "main");
    // Its root node carries the stable id in the accessibility tree
    ctx.enable_accesskit();
    let output = run_output(&ctx, &mut shell);
    let update = output.platform_output.accesskit_update.expect("accesskit update");
    let found = update
        .nodes
        .iter()
        .any(|(_, node)| node.author_id() == Some(ViewportKind::Main.root_a11y_id()));
    assert!(found, "no node with {}", ViewportKind::Main.root_a11y_id());
}

#[test]
fn command_posted_from_another_thread_changes_the_view() {
    let ctx = Context::default();
    let mut shell = shell(&ctx);
    let sender = shell.sender();
    // Another thread posts a command
    std::thread::spawn(move || {
        sender.post(InboxItem {
            request: CommandRequest {
                id: Cow::Borrowed("test.ping"),
                params: serde_json::Value::Null,
            },
            origin: Origin::Watch,
            stamp: None,
        });
    })
    .join()
    .expect("thread");
    // Nothing changes until the shell runs a frame
    assert!(
        shell
            .dispatcher()
            .view()
            .get::<Pings>()
            .is_some_and(|p| p.count == 0)
    );
    run_frame(&ctx, &mut shell);
    // The frame pumped the inbox
    assert!(
        shell
            .dispatcher()
            .view()
            .get::<Pings>()
            .is_some_and(|p| p.count == 1)
    );
}

#[test]
fn idle_shell_does_not_ask_for_more_frames() {
    let ctx = Context::default();
    let mut shell = shell(&ctx);
    // Settle: the first frames lay out and may repaint once
    for _ in 0..3 {
        run_frame(&ctx, &mut shell);
    }
    // Idle: nothing posted, so the next frame asks for no repaint within 2 s (I13)
    let delay = run_frame(&ctx, &mut shell);
    assert!(delay >= Duration::from_secs(2), "repaint wanted after {delay:?}");
}
