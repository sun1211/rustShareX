//! Shared test kit of the shell tests: a small feature with three commands and helpers to run the shell in a kittest
//! harness with embedded viewports.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used)]

use eframe::egui::{self, Context};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, Node};
use serde::Serialize;
use std::sync::Arc;
use sx_contracts::contrib::viewport::ViewportDecl;
use sx_contracts::message::Message;
use sx_contracts::origin::Origin;
use sx_kernel::dispatcher::SystemPolicy;
use sx_kernel::scheduler::FakeClock;
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
    ReadView,
};
use sx_shell::Shell;

/// Counters the test commands bump.
#[derive(Clone, Default, Serialize)]
pub struct Counters {
    /// `test.ping` runs.
    pub pings: u32,
    /// `test.wipe` runs.
    pub wipes: u32,
}

/// A harmless command with the shortcut `Ctrl+P`.
pub struct Ping;

impl Command for Ping {
    const ID: &'static str = "test.ping";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        let mut meta = CommandMeta::new("cmd.test.ping");
        meta.default_shortcut = Some("Ctrl+P");
        meta
    }

    fn run(ctx: &mut Ctx, _: ()) -> Result<(), CommandError> {
        // One more ping
        ctx.write::<Counters, _>(|s| s.pings += 1)?;
        Ok(())
    }
}

/// A destructive command: it needs `force` while a task runs.
pub struct Wipe;

impl Command for Wipe {
    const ID: &'static str = "test.wipe";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        let mut meta = CommandMeta::new("cmd.test.wipe");
        meta.destructive = true;
        meta
    }

    fn run(ctx: &mut Ctx, _: ()) -> Result<(), CommandError> {
        // One more wipe
        ctx.write::<Counters, _>(|s| s.wipes += 1)?;
        Ok(())
    }
}

/// A command that is always disabled, with a reason.
pub struct Locked;

impl Command for Locked {
    const ID: &'static str = "other.locked";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.other.locked")
    }

    fn enabled(_: &ReadView, _: &()) -> Result<(), Message> {
        // The reason is a translation key
        Err(Message {
            key: "reason.locked".into(),
            args: vec![],
        })
    }

    fn run(_: &mut Ctx, _: ()) -> Result<(), CommandError> {
        // Never reached through the UI; a direct dispatch fails like any disabled command
        Err(CommandError::Failed {
            key: "error.capture".into(),
            detail: String::new(),
        })
    }
}

/// A command that always fails with a user-facing key.
pub struct Broken;

impl Command for Broken {
    const ID: &'static str = "other.broken";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.other.broken")
    }

    fn run(_: &mut Ctx, _: ()) -> Result<(), CommandError> {
        // A failure whose detail must never reach the screen
        Err(CommandError::Failed {
            key: "error.capture".into(),
            detail: "secret-detail".into(),
        })
    }
}

/// The feature that installs the counters and the commands.
pub struct TestFeature;

impl Feature for TestFeature {
    fn id(&self) -> &'static str {
        "test"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Core
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The slice, then its commands
        ins.slice(true, Counters::default())?;
        ins.command::<Ping>()?;
        ins.command::<Wipe>()?;
        ins.command::<Locked>()?;
        ins.command::<Broken>()?;
        // One window the shell knows and one it does not
        ins.contribute(
            "viewer",
            ViewportDecl {
                id: "viewer",
                title_key: "window.viewer",
                default_size: (900, 700),
            },
        )?;
        ins.contribute(
            "nope",
            ViewportDecl {
                id: "nope",
                title_key: "window.nope",
                default_size: (10, 10),
            },
        )
    }
}

/// A policy that says one task is running, so destructive commands need `force`.
pub struct Busy;

impl SystemPolicy for Busy {
    fn check(&self, _: &str, _: Origin, _: &ReadView) -> Result<(), Message> {
        Ok(())
    }

    fn running_tasks(&self, _: &ReadView) -> usize {
        1
    }
}

/// A shell on `ctx` with the test feature, a fake clock and the busy policy.
pub fn shell_with(ctx: &Context, clock: &FakeClock) -> Shell {
    let kernel = KernelBuilder::new().add(TestFeature).build().expect("build");
    let mut dispatcher = sx_kernel::Dispatcher::new(kernel.registry, kernel.store);
    dispatcher.set_policy(Box::new(Busy));
    Shell::new(ctx, dispatcher, Arc::new(clock.clone())).expect("shell")
}

/// The harness state: the shell is built on the harness' own context in the first frame.
pub type State = Option<Shell>;

/// A harness that runs whole shell frames with embedded viewports, so prompts draw as windows in one tree.
pub fn harness(clock: &FakeClock) -> Harness<'static, State> {
    let clock = clock.clone();
    Harness::builder()
        .with_size(egui::vec2(900.0, 700.0))
        .build_ui_state(
            move |ui, state: &mut State| {
                // Embedded viewports keep every window in the one tree the tests query
                ui.ctx().set_embed_viewports(true);
                let shell = state.get_or_insert_with(|| shell_with(ui.ctx(), &clock));
                shell.ui_frame(ui);
            },
            None,
        )
}

/// The shell inside the harness (after the first frame).
pub fn shell<'a>(harness: &'a mut Harness<'static, State>) -> &'a mut Shell {
    harness.state_mut().as_mut().expect("first frame built the shell")
}

/// The node with a stable id.
pub fn by_id<'h>(harness: &'h Harness<'_, State>, id: &'h str) -> Node<'h> {
    harness.get_by(move |n| n.author_id() == Some(id))
}

/// Whether a node with the stable id exists.
pub fn has_id(harness: &Harness<'_, State>, id: &str) -> bool {
    harness.query_by(move |n| n.author_id() == Some(id)).is_some()
}
