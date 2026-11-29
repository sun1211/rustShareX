//! The toolbar feature through the kernel: the commands open and close the strip and the editors, and the toolbar job
//! reaches the strip as the `ShellJob` event.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use std::sync::Arc;
use sx_contracts::events::app::ShellJob;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_feature_actions_toolbar::controller::ToolbarState;
use sx_feature_actions_toolbar::{
    ActionsToolbarFeature, OptionsPatch, QuickTaskServices, ToolbarHub, ToolbarServices,
};
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_kernel::{
    Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer, KernelBuilder,
};
use sx_menu_model::QuickTask;

/// Settings with the strip enabled at startup.
struct Settings;

impl ToolbarServices for Settings {
    fn state(&self) -> ToolbarState {
        ToolbarState {
            list: vec!["FileUpload".into()],
            lock_position: false,
            stay_top_most: false,
            run_at_startup: true,
        }
    }
    fn set_options(&self, _patch: OptionsPatch) {}
    fn set_list(&self, _list: Vec<String>) {}
    fn run_job(&self, _job: &str) {}
    fn drop_files(&self, _files: Vec<String>) {}
    fn saved_position(&self) -> Option<(f64, f64)> {
        None
    }
    fn save_position(&self, _x: f64, _y: f64) {}
    fn is_on_screen(&self, _x: f64, _y: f64) -> bool {
        true
    }
}

struct NoTasks;

impl QuickTaskServices for NoTasks {
    fn list(&self) -> Vec<QuickTask> {
        Vec::new()
    }
    fn save(&self, _list: Vec<QuickTask>) {}
    fn reset(&self) -> Vec<QuickTask> {
        Vec::new()
    }
}

/// Stands in for the jobs feature: raises `ShellJob` for the job it is given.
struct RaiseShellJob;

impl Command for RaiseShellJob {
    const ID: &'static str = "test.shell_job";
    type Params = Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.test.shell_job")
    }

    fn run(ctx: &mut Ctx, p: Value) -> Result<(), CommandError> {
        let job: JobKind = serde_json::from_value(p["job"].clone())
            .map_err(|e| CommandError::InvalidParams(e.to_string()))?;
        ctx.emit(ShellJob { job });
        Ok(())
    }
}

struct Raiser;

impl Feature for Raiser {
    fn id(&self) -> &'static str {
        "test-raiser"
    }
    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }
    fn requires(&self) -> &'static [&'static str] {
        &[]
    }
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        ins.command::<RaiseShellJob>()
    }
}

fn start() -> (TestKernel, Arc<ToolbarHub>) {
    let hub = ToolbarHub::new(Arc::new(Settings), Arc::new(NoTasks));
    let k = TestKernel::with(
        KernelBuilder::new()
            .add(ActionsToolbarFeature::new(Arc::clone(&hub)))
            .add(Raiser),
    )
    .platform(fake_platform())
    .start()
    .unwrap();
    (k, hub)
}

/// Covers: [F-APP-13] the toggle command opens a closed strip and closes an open one; close closes it
#[test]
fn toggle_and_close_commands_drive_the_strip() {
    let (mut k, hub) = start();
    k.dispatch_as(Origin::Ui, "actions_toolbar.toggle", json!({}))
        .unwrap();
    // A closed strip opens on the first toggle
    assert!(hub.strip_open());
    k.dispatch_as(Origin::Ui, "actions_toolbar.toggle", json!({}))
        .unwrap();
    // The second toggle closes it
    assert!(!hub.strip_open());
    k.dispatch_as(Origin::Ui, "actions_toolbar.toggle", json!({}))
        .unwrap();
    k.dispatch_as(Origin::Ui, "actions_toolbar.close", json!({}))
        .unwrap();
    // Close closes an open strip
    assert!(!hub.strip_open());
}

/// Covers: [F-APP-13] a run-at-startup strip opens at startup
#[test]
fn open_at_startup_opens_when_the_setting_is_on() {
    let (mut k, hub) = start();
    k.dispatch_as(Origin::Ui, "actions_toolbar.open_at_startup", json!({}))
        .unwrap();
    // The setting is on in `Settings`
    assert!(hub.strip_open());
}

/// Covers: [F-APP-13] the editors open through their commands
#[test]
fn the_editor_commands_open_the_editors() {
    let (mut k, hub) = start();
    k.dispatch_as(Origin::Ui, "actions_toolbar.open_editor", json!({}))
        .unwrap();
    k.dispatch_as(Origin::Ui, "quick_tasks.open_editor", json!({}))
        .unwrap();
    // Both flags are raised, the strip stays closed
    assert!(hub.editor_open());
    assert!(hub.quick_editor_open());
    assert!(!hub.strip_open());
}

/// Covers: [F-APP-13] the ToggleActionsToolbar job opens the strip; other shell jobs leave it alone
#[test]
fn the_toolbar_job_toggles_the_strip() {
    let (mut k, hub) = start();
    k.dispatch_as(Origin::Ui, "test.shell_job", json!({ "job": "OpenHistory" }))
        .unwrap();
    // Another shell job is not ours
    assert!(!hub.strip_open());
    k.dispatch_as(
        Origin::Ui,
        "test.shell_job",
        json!({ "job": "ToggleActionsToolbar" }),
    )
    .unwrap();
    // The toolbar job opens it
    assert!(hub.strip_open());
}
