//! The commands of the hotkeys feature (architect §7.1).
//!
//! Original: `HotkeyManager` (registration, the press handler, `ToggleHotkeys`). Ported from:
//! `$TS packages/core/src/services/hotkey-service.ts`.

use crate::notices::{failed_message, toggled_text};
use crate::state::{
    DISABLE_JOB, Entry, HotkeysDeps, HotkeysEnv, HotkeysState, Pressed, RegistrationFailed, Status, Toggled,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::ids::WorkflowId;
use sx_contracts::jobs::JobKind;
use sx_contracts::origin::Origin;
use sx_contracts::shared::hotkey_status::{HotkeyOutcome, HotkeyStatus};
use sx_hotkeys_model::{
    HotkeyBinding, HotkeyModifiers, HotkeyPlatform, display_binding, is_valid_binding, to_accelerator,
};
use sx_kernel::effects::Effect;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_platform::error::PlatformError;

/// The registration id of the workflow at `index`.
pub fn hotkey_id(index: usize) -> String {
    format!("workflow:{index}")
}

/// The platform handles.
fn deps(ctx: &Ctx) -> Result<Arc<HotkeysDeps>, CommandError> {
    Ok(Arc::clone(&ctx.read::<HotkeysEnv>()?.0))
}

/// The binding of an entry.
fn binding_of(entry: &Entry) -> HotkeyBinding {
    HotkeyBinding::new(
        &entry.key,
        HotkeyModifiers {
            ctrl: entry.ctrl,
            shift: entry.shift,
            alt: entry.alt,
            meta: entry.meta,
        },
    )
}

/// The status a platform refusal means.
fn status_of(error: &PlatformError) -> Status {
    match error {
        // Another id or application holds the combination.
        PlatformError::AlreadyExists(_) => Status::InUse,
        // The combination itself is not acceptable.
        PlatformError::Invalid(_) => Status::Invalid,
        // This OS has no registration.
        PlatformError::Unsupported(_) => Status::Unsupported,
        // Permission and the remaining failures: the OS refused.
        PlatformError::Permission(_)
        | PlatformError::NotFound(_)
        | PlatformError::Io(_)
        | PlatformError::Cancelled
        | PlatformError::TimedOut => Status::Refused,
    }
}

/// Unregisters the previous registrations and registers the entries again; the outcome comes back as
/// `hotkeys.registered`. While hotkeys are disabled only the `DisableHotkeys` workflow is registered.
fn register_all(ctx: &mut Ctx, show_failed: bool) -> Result<(), CommandError> {
    let env = deps(ctx)?;
    let state = ctx.read::<HotkeysState>()?;
    let disabled = state.disabled;
    let previous = state.statuses.len();
    let generation = state.generation + 1;
    // What to register: one accelerator per usable entry, nothing for the others.
    let plan: Vec<(usize, Option<String>)> = state
        .entries
        .iter()
        .map(|entry| {
            // Disabled hotkeys keep only the toggle workflow.
            if disabled && entry.job != DISABLE_JOB {
                return (entry.index, None);
            }
            let binding = binding_of(entry);
            // A key-less or modifier-only binding is "not configured".
            if !is_valid_binding(&binding) {
                return (entry.index, None);
            }
            // A valid key without an accelerator spelling is registered as empty, which the OS layer refuses as Invalid.
            (entry.index, Some(to_accelerator(&binding).unwrap_or_default()))
        })
        .collect();
    let count = plan.len();
    ctx.write::<HotkeysState, _>(|s| {
        s.generation = generation;
        // Until the OS answers nothing counts as registered.
        s.statuses = vec![Status::NotConfigured; count];
    })?;
    ctx.effect(Effect {
        name: "hotkeys.register",
        run: Box::new(move |_env| {
            // Start clean: the OS keeps only the current list.
            for index in 0..previous.max(count) {
                // A failing unregister of an unknown id is fine.
                let _ = env.hotkeys.unregister(&hotkey_id(index));
            }
            let mut results = Vec::new();
            // Register one workflow at a time and keep each outcome.
            for (index, accelerator) in plan {
                // Entries without an accelerator stay unregistered.
                let status = match accelerator {
                    // Nothing to register.
                    None => Status::NotConfigured,
                    // The OS answers: registered, or why not.
                    Some(accelerator) => match env.hotkeys.register(&hotkey_id(index), &accelerator) {
                        Ok(()) => Status::Registered,
                        Err(error) => status_of(&error),
                    },
                };
                results.push((index, status));
            }
            Some(CommandRequest {
                id: "hotkeys.registered".into(),
                params: json!({ "generation": generation, "results": results, "showFailed": show_failed }),
            })
        }),
        failure: None,
    });
    Ok(())
}

/// Params of `hotkeys.update`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateParams {
    /// Every workflow, in order.
    pub entries: Vec<Entry>,
    /// Warn about failures (not after the toggle).
    #[serde(default)]
    pub show_failed: bool,
}

/// Registers the workflows' hotkeys again (after load and after every workflow change).
pub struct Update;

impl Command for Update {
    const ID: &'static str = "hotkeys.update";
    type Params = UpdateParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.hotkeys.update")
    }

    fn run(ctx: &mut Ctx, p: UpdateParams) -> Result<(), CommandError> {
        ctx.write::<HotkeysState, _>(|s| s.entries = p.entries)?;
        register_all(ctx, p.show_failed)
    }
}

/// Copies the registration outcome to the shared view the settings window reads.
fn publish(ctx: &mut Ctx) -> Result<(), CommandError> {
    let state = ctx.read::<HotkeysState>()?;
    let enabled = !state.disabled;
    // One outcome per workflow: only a real registration or a missing key is not a failure
    let outcomes: Vec<HotkeyOutcome> = state
        .statuses
        .iter()
        // Each status maps to one outcome
        .map(|status| match status {
            Status::Registered => HotkeyOutcome::Registered,
            Status::NotConfigured => HotkeyOutcome::NotConfigured,
            Status::InUse | Status::Invalid | Status::Unsupported | Status::Refused => HotkeyOutcome::Failed,
        })
        .collect();
    // The failed ones are named by position
    let failed = outcomes
        .iter()
        .enumerate()
        .filter(|(_, outcome)| **outcome == HotkeyOutcome::Failed)
        .map(|(index, _)| WorkflowId(index.to_string()))
        .collect();
    ctx.write::<HotkeyStatus, _>(|view| {
        view.enabled = enabled;
        view.failed = failed;
        view.outcomes = outcomes;
    })?;
    Ok(())
}

/// Params of `hotkeys.registered`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredParams {
    /// Which registration this answers.
    pub generation: u64,
    /// Status per workflow index.
    pub results: Vec<(usize, Status)>,
    /// Warn about failures.
    pub show_failed: bool,
}

/// Completion of the registration: stores the statuses and warns once about the failed ones.
pub struct Registered;

impl Command for Registered {
    const ID: &'static str = "hotkeys.registered";
    type Params = RegisteredParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Job],
            ..CommandMeta::new("cmd.hotkeys.registered")
        }
    }

    fn run(ctx: &mut Ctx, p: RegisteredParams) -> Result<(), CommandError> {
        let env = deps(ctx)?;
        let state = ctx.read::<HotkeysState>()?;
        // A newer registration is under way; this answer is outdated.
        if p.generation != state.generation {
            return Ok(());
        }
        let ignore_warning = state.ignore_warning;
        // Labels and the PrtSc cause of the failures, in workflow order.
        let mut labels = Vec::new();
        let mut prtsc_failed = false;
        // Walk the outcomes in workflow order to build the labels.
        for (index, status) in &p.results {
            // Only failures are listed (not-configured is not a failure).
            if !status.failed() {
                continue;
            }
            // A result for a workflow that left the list has no label.
            let Some(entry) = state.entries.iter().find(|e| e.index == *index) else {
                continue;
            };
            let binding = binding_of(entry);
            let shown = display_binding(&binding, env.os);
            // The description names the workflow; an empty one falls back to the job.
            let name = if entry.description.is_empty() {
                &entry.job
            } else {
                &entry.description
            };
            labels.push(format!("[{shown}] {name}"));
            prtsc_failed |= entry.key == "PrintScreen";
        }
        let statuses: Vec<Status> = p.results.iter().map(|(_, s)| *s).collect();
        ctx.write::<HotkeysState, _>(|s| s.statuses = statuses)?;
        publish(ctx)?;
        // One warning for all failures, unless `-NoHotkeys` or the caller opted out.
        if p.show_failed && !labels.is_empty() && !ignore_warning {
            let notice = failed_message(
                &labels,
                env.os == HotkeyPlatform::Windows && prtsc_failed,
                env.os == HotkeyPlatform::Macos,
            );
            ctx.emit(RegistrationFailed {
                title: notice.title,
                text: notice.text,
            });
        }
        Ok(())
    }
}

/// Params of `hotkeys.press`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PressParams {
    /// The registration id (`workflow:N`).
    pub id: String,
    /// When the press happened (ms, monotonic); the sink stamps it because commands have no clock.
    pub at_ms: u64,
}

/// A global hotkey was pressed (posted by the OS sink with origin `Hotkey`).
pub struct Press;

impl Command for Press {
    const ID: &'static str = "hotkeys.press";
    type Params = PressParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Hotkey],
            ..CommandMeta::new("cmd.hotkeys.press")
        }
    }

    fn run(ctx: &mut Ctx, p: PressParams) -> Result<(), CommandError> {
        let env = deps(ctx)?;
        let state = ctx.read::<HotkeysState>()?;
        // Only ids of this feature mean something.
        let Some(index) =
            p.id.strip_prefix("workflow:")
                .and_then(|n| n.parse::<usize>().ok())
        else {
            // Not ours: nothing to do.
            return Ok(());
        };
        // A press of a workflow that was removed meanwhile is stale; recording a new hotkey ignores all presses.
        if state.recording || !state.entries.iter().any(|e| e.index == index) {
            return Ok(());
        }
        // Holding a key fires at most once per repeat limit.
        let limit = state.repeat_limit_ms;
        // A press inside the limit is a held key and is dropped.
        if let Some(last) = state.last_fired.get(&index)
            && p.at_ms.saturating_sub(*last) < limit
        {
            // Dropped.
            return Ok(());
        }
        let suppress_on_fullscreen = state.disable_on_fullscreen;
        // The press is accepted: remember when.
        ctx.write::<HotkeysState, _>(|s| {
            s.last_fired.insert(index, p.at_ms);
        })?;
        // Without the fullscreen rule the workflow runs right away.
        // The rule is off: run now.
        if !suppress_on_fullscreen {
            return fire_now(ctx, index);
        }
        // The fullscreen check asks the OS, so it runs as a job that answers with `hotkeys.fire`.
        let windows = Arc::clone(&env.windows);
        ctx.request_job(JobSpec {
            pool: Pool::Io,
            key: None,
            group: None,
            name: "hotkeys.fullscreen",
            run: Box::new(move |_env| {
                // An OS that cannot tell is treated as "not fullscreen" (never suppress).
                let fullscreen = windows.is_fullscreen_active().unwrap_or(false);
                CommandRequest {
                    id: "hotkeys.fire".into(),
                    params: json!({ "index": index, "fullscreen": fullscreen }),
                }
            }),
            failure: CommandRequest {
                id: "hotkeys.fire".into(),
                params: json!({ "index": index, "fullscreen": false }),
            },
        });
        Ok(())
    }
}

/// Announces the press and asks the workflows feature (by id) to run the job.
fn fire_now(ctx: &mut Ctx, index: usize) -> Result<(), CommandError> {
    ctx.emit(Pressed { index });
    ctx.enqueue(CommandRequest {
        id: "workflows.trigger".into(),
        params: json!({ "index": index }),
    });
    Ok(())
}

/// Params of `hotkeys.fire`.
#[derive(Deserialize, Serialize)]
pub struct FireParams {
    /// Position of the workflow.
    pub index: usize,
    /// Whether a fullscreen app owns the display.
    pub fullscreen: bool,
}

/// Completion of the fullscreen check: runs the workflow unless a fullscreen app is active.
pub struct Fire;

impl Command for Fire {
    const ID: &'static str = "hotkeys.fire";
    type Params = FireParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[Origin::Job],
            ..CommandMeta::new("cmd.hotkeys.fire")
        }
    }

    fn run(ctx: &mut Ctx, p: FireParams) -> Result<(), CommandError> {
        // Original: HotkeysOnFullscreen: skip while a fullscreen app is active.
        if p.fullscreen {
            return Ok(());
        }
        fire_now(ctx, p.index)
    }
}

/// Params of `hotkeys.set_ignore`.
#[derive(Deserialize, Serialize)]
pub struct IgnoreParams {
    /// True while the user records a new hotkey.
    pub ignore: bool,
}

/// While the user records a new hotkey, existing workflows must not fire (FS-03-05).
pub struct SetIgnore;

impl Command for SetIgnore {
    const ID: &'static str = "hotkeys.set_ignore";
    type Params = IgnoreParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.hotkeys.set_ignore")
    }

    fn run(ctx: &mut Ctx, p: IgnoreParams) -> Result<(), CommandError> {
        ctx.write::<HotkeysState, _>(|s| s.recording = p.ignore)?;
        Ok(())
    }
}

/// Params of `hotkeys.settings`; absent members keep their value.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SettingsParams {
    /// `DisableHotkeys`.
    pub disable_hotkeys: Option<bool>,
    /// `DisableHotkeysOnFullscreen`.
    pub disable_on_fullscreen: Option<bool>,
    /// `HotkeyRepeatLimit` in ms.
    pub repeat_limit_ms: Option<u64>,
    /// `-NoHotkeys`.
    pub ignore_warning: Option<bool>,
}

/// Takes the hotkey settings (the settings feature pushes them after load and after a change).
pub struct Settings;

impl Command for Settings {
    const ID: &'static str = "hotkeys.settings";
    type Params = SettingsParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        // The `SettingsChanged` reaction sends it, so it must be allowed to run from an event handler.
        CommandMeta {
            reaction_safe: true,
            ..CommandMeta::new("cmd.hotkeys.settings")
        }
    }

    fn run(ctx: &mut Ctx, p: SettingsParams) -> Result<(), CommandError> {
        let was_disabled = ctx.read::<HotkeysState>()?.disabled;
        ctx.write::<HotkeysState, _>(|s| {
            // Present: take it.
            if let Some(v) = p.disable_hotkeys {
                s.disabled = v;
            }
            // Present: take it.
            if let Some(v) = p.disable_on_fullscreen {
                s.disable_on_fullscreen = v;
            }
            // Present: take it.
            if let Some(v) = p.repeat_limit_ms {
                s.repeat_limit_ms = v;
            }
            // Present: take it.
            if let Some(v) = p.ignore_warning {
                s.ignore_warning = v;
            }
        })?;
        publish(ctx)?;
        // A changed DisableHotkeys changes which hotkeys are registered.
        if ctx.read::<HotkeysState>()?.disabled != was_disabled {
            register_all(ctx, false)?;
        }
        Ok(())
    }
}

/// `hotkeys.toggle_disabled` params.
#[derive(Default, Deserialize, Serialize)]
pub struct ToggleParams {
    /// The triggering workflow's notification settings; they travel with the announcement.
    #[serde(default)]
    pub settings: Option<serde_json::Value>,
}

/// Flips `DisableHotkeys`, registers again and announces it; `settings` are the triggering workflow's notification
/// settings. Returns whether the hotkeys are disabled now.
fn toggle(ctx: &mut Ctx, settings: Option<serde_json::Value>) -> Result<bool, CommandError> {
    let disabled = !ctx.read::<HotkeysState>()?.disabled;
    ctx.write::<HotkeysState, _>(|s| s.disabled = disabled)?;
    publish(ctx)?;
    // Disabled keeps only the toggle hotkey; enabled restores all. No failure warning here.
    register_all(ctx, false)?;
    // The flag is part of the application settings: the settings feature (by command id) puts it into the document and
    // saves it after a pause, so the next start keeps it (Original: `Program.Settings.DisableHotkeys = disableHotkeys`;
    // `$TS` `updateApplication(...)` + `saveSoon("application")`).
    ctx.enqueue(CommandRequest {
        id: "settings.set".into(),
        params: json!({ "section": "application", "path": "DisableHotkeys", "value": disabled }),
    });
    ctx.emit(Toggled {
        disabled,
        text: toggled_text(disabled).to_owned(),
        settings,
    });
    Ok(disabled)
}

/// Flips `DisableHotkeys`, registers again and announces it (Original: `ToggleHotkeys`).
pub struct ToggleDisabled;

impl Command for ToggleDisabled {
    const ID: &'static str = "hotkeys.toggle_disabled";
    // A null parameter (the tray toggle) means "no workflow settings".
    type Params = Option<ToggleParams>;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.hotkeys.toggle_disabled")
    }

    fn run(ctx: &mut Ctx, p: Option<ToggleParams>) -> Result<bool, CommandError> {
        toggle(ctx, p.and_then(|p| p.settings))
    }
}

/// A copy of `value` whose object keys start with a lower-case letter, at every depth: the task settings file spells
/// `PlaySoundAfterAction`, the notification settings read `playSoundAfterAction`.
fn camel_keys(value: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    // Objects get new keys, lists pass through their items, scalars stay.
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(key, item)| {
                    let mut chars = key.chars();
                    // Only the first letter changes; an empty key stays empty.
                    let camel = chars
                        .next()
                        .map_or_else(String::new, |first| first.to_lowercase().chain(chars).collect());
                    (camel, camel_keys(item))
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(camel_keys).collect()),
        scalar @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_)) => scalar.clone(),
    }
}

/// What the jobs feature hands every job handler; only the effective task settings matter here.
#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobParams {
    /// The effective task settings of the run (the workflow's own sections, the rest from the defaults).
    #[serde(default)]
    pub task_settings: Option<serde_json::Value>,
}

/// Handler of the `DisableHotkeys` job: the same toggle as the tray's, announced with the workflow's own sound and tip
/// settings (Original: `HotkeyType.DisableHotkeys` runs `TaskHelpers.ToggleHotkeys(taskSettings)`; `$TS`
/// `services.jobs.register("DisableHotkeys", … toggleDisabled(request.taskSettings.generalSettings))`).
pub struct DisableJob;

impl Command for DisableJob {
    const ID: &'static str = "hotkeys.disable_job";
    type Params = JobParams;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.hotkeys.disable_job")
    }

    fn run(ctx: &mut Ctx, p: JobParams) -> Result<bool, CommandError> {
        // The General section carries the sound and toast switches; anything but an object is "no settings", so the
        // notifications feature falls back to its defaults and the toggle still happens.
        let general = p
            .task_settings
            .as_ref()
            .and_then(|settings| settings.get("GeneralSettings"))
            .filter(|general| general.is_object())
            .map(camel_keys);
        toggle(ctx, general)
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Registration.
    ins.command::<Update>()?;
    ins.command::<Registered>()?;
    // Presses.
    ins.command::<Press>()?;
    ins.command::<Fire>()?;
    // Settings and toggles.
    ins.command::<SetIgnore>()?;
    ins.command::<Settings>()?;
    ins.command::<ToggleDisabled>()?;
    // The `DisableHotkeys` job is the toggle with the workflow's settings.
    ins.command::<DisableJob>()?;
    ins.job_handler(JobHandler {
        job: JobKind::DisableHotkeys,
        command: DisableJob::ID,
    })?;
    Ok(())
}
