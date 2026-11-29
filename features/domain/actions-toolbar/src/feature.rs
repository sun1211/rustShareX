//! The toolbar feature: commands that open, close and refresh the strip and open the two editors; the windows are
//! shell contents that read the hub.

use crate::controller::ActionsToolbar;
use crate::services::{HubHost, ToolbarHub};
use serde::{Serialize, Serializer};
use serde_json::json;
use std::sync::{Arc, Mutex};
use sx_contracts::events::app::ShellJob;
use sx_contracts::events::settings::SettingsChanged;
use sx_contracts::jobs::JobKind;
use sx_kernel::{
    Command, CommandError, CommandMeta, CommandRequest, Ctx, Feature, FeatureKind, InstallError, Installer,
};

/// The hub and the strip controller behind a slice nothing writes.
#[derive(Clone)]
pub struct ToolbarEnv {
    /// What the windows read.
    pub hub: Arc<ToolbarHub>,
    controller: Arc<Mutex<ActionsToolbar<HubHost>>>,
}

impl ToolbarEnv {
    /// Runs `f` on the strip controller.
    fn with<R>(&self, f: impl FnOnce(&mut ActionsToolbar<HubHost>) -> R) -> R {
        // A poisoned lock still holds a usable controller
        let mut guard = self.controller.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }
}

impl Serialize for ToolbarEnv {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // The lists are user settings: nothing to inspect
        serializer.serialize_unit()
    }
}

/// The metadata of a command an event reaction sends: a window or a reaction may run it.
fn reaction(label_key: &'static str) -> CommandMeta {
    CommandMeta {
        reaction_safe: true,
        ..CommandMeta::new(label_key)
    }
}

/// Declares a command with no params that runs `$body` on the environment.
macro_rules! toolbar_command {
    ($(#[$doc:meta])* $name:ident, $id:literal, $meta:expr, |$env:ident| $body:expr) => {
        $(#[$doc])*
        pub struct $name;

        impl Command for $name {
            const ID: &'static str = $id;
            type Params = serde_json::Value;
            type Output = ();

            fn metadata() -> CommandMeta {
                $meta
            }

            fn run(ctx: &mut Ctx, _p: serde_json::Value) -> Result<(), CommandError> {
                let $env = ctx.read::<ToolbarEnv>()?.clone();
                $body;
                Ok(())
            }
        }
    };
}

toolbar_command!(
    /// `actions_toolbar.toggle`: the `ToggleActionsToolbar` job.
    Toggle,
    "actions_toolbar.toggle",
    reaction("cmd.actions_toolbar.toggle"),
    |env| env.with(|c| c.toggle())
);
toolbar_command!(
    /// `actions_toolbar.open_at_startup`: opens the strip when the setting is on.
    OpenAtStartup,
    "actions_toolbar.open_at_startup",
    CommandMeta::new("cmd.actions_toolbar.open_at_startup"),
    |env| env.with(|c| c.open_at_startup())
);
toolbar_command!(
    /// `actions_toolbar.close`: closes the strip.
    Close,
    "actions_toolbar.close",
    CommandMeta::new("cmd.actions_toolbar.close"),
    |env| env.with(|c| c.close())
);
toolbar_command!(
    /// `actions_toolbar.refresh`: applies a changed list or flag to the open strip.
    Refresh,
    "actions_toolbar.refresh",
    reaction("cmd.actions_toolbar.refresh"),
    |env| env.with(|c| c.refresh())
);
toolbar_command!(
    /// `actions_toolbar.open_editor`: opens the toolbar editor.
    OpenEditor,
    "actions_toolbar.open_editor",
    CommandMeta::new("cmd.actions_toolbar.open_editor"),
    |env| env.hub.set_editor(true)
);
toolbar_command!(
    /// `quick_tasks.open_editor`: opens the quick task menu editor.
    OpenQuickEditor,
    "quick_tasks.open_editor",
    CommandMeta::new("cmd.quick_tasks.open_editor"),
    |env| env.hub.set_quick_editor(true)
);

/// The feature.
pub struct ActionsToolbarFeature {
    env: ToolbarEnv,
}

impl ActionsToolbarFeature {
    /// The feature over the hub the windows share.
    pub fn new(hub: Arc<ToolbarHub>) -> Self {
        let controller = Arc::new(Mutex::new(HubHost::controller(Arc::clone(&hub))));
        Self {
            env: ToolbarEnv { hub, controller },
        }
    }
}

impl Feature for ActionsToolbarFeature {
    fn id(&self) -> &'static str {
        "actions-toolbar"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The environment first: commands read it from this slice
        ins.slice(false, self.env.clone())?;
        ins.command::<Toggle>()?;
        ins.command::<OpenAtStartup>()?;
        ins.command::<Close>()?;
        ins.command::<Refresh>()?;
        ins.command::<OpenEditor>()?;
        ins.command::<OpenQuickEditor>()?;
        // The jobs feature raises `ShellJob` for the app-shell jobs; this one owns the toolbar toggle
        ins.subscribe::<ShellJob>(|event, _view, reactions| {
            // Only the toolbar job is ours
            if event.job == JobKind::ToggleActionsToolbar {
                reactions.enqueue(CommandRequest {
                    id: Toggle::ID.into(),
                    params: json!({}),
                });
            }
        });
        // A changed list or flag redraws the open strip
        ins.subscribe::<SettingsChanged>(|_event, _view, reactions| {
            reactions.enqueue(CommandRequest {
                id: Refresh::ID.into(),
                params: json!({}),
            });
        });
        Ok(())
    }
}
