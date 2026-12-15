//! The commands of the workflows feature (architect §7.1). `install` registers them all.

use crate::rules::{self, MenuEntry};
use crate::state::{TaskTarget, WorkflowsState};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sx_config::workflows::{
    Binding, add_workflow, cleanup_workflows, create_workflow, default_workflows, duplicate_workflow,
    find_workflow_by_description, move_workflow, remove_workflow,
};
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_sharex_json::Value;

/// A refusal of params the type cannot rule out.
fn invalid(reason: &str) -> CommandError {
    CommandError::InvalidParams(reason.to_owned())
}

/// The workflows as they are now.
fn list(ctx: &Ctx) -> Result<Vec<Value>, CommandError> {
    Ok(ctx.read::<WorkflowsState>()?.workflows.clone())
}

/// Stores a new list and asks the hotkeys feature to register it (by command id: features never call each other).
fn apply(ctx: &mut Ctx, next: Vec<Value>) -> Result<(), CommandError> {
    store(ctx, next, true)
}

/// Stores a list; `persist` also writes it to the `HotkeysConfig` (a list just loaded from it is not written back).
fn store(ctx: &mut Ctx, next: Vec<Value>, persist: bool) -> Result<(), CommandError> {
    let entries = rules::hotkey_entries(&next);
    // The watch-folders feature learns the owners with every change (it registers again only when it matters)
    let watch = rules::watch_owners(&next, &ctx.read::<WorkflowsState>()?.defaults);
    // The document form: sections that use the defaults are written as null
    let document = cleanup_workflows(&next);
    // The list, its size and the revision change together.
    ctx.write::<WorkflowsState, _>(|s| {
        s.count = next.len();
        s.workflows = next;
        s.revision += 1;
    })?;
    // Every change registers the hotkeys again, and warns once about the ones that failed.
    ctx.enqueue(CommandRequest {
        id: "hotkeys.update".into(),
        params: json!({ "entries": entries, "showFailed": true }),
    });
    ctx.enqueue(CommandRequest {
        id: "watch_folders.sync".into(),
        params: json!({ "owners": watch }),
    });
    // The settings feature owns the file: the edit goes through its command, which saves after a pause
    if persist {
        ctx.enqueue(CommandRequest {
            id: "settings.set".into(),
            params: json!({ "section": "hotkeys", "path": "Hotkeys", "value": document }),
        });
    }
    Ok(())
}

/// Changes the workflow at `index`; an index that no longer exists (the list changed under the UI) is ignored.
fn edit(ctx: &mut Ctx, index: usize, change: impl FnOnce(&Value) -> Value) -> Result<(), CommandError> {
    let mut all = list(ctx)?;
    // Out of range: nothing to change, nothing to announce.
    let Some(slot) = all.get_mut(index) else {
        return Ok(());
    };
    *slot = change(slot);
    apply(ctx, all)
}

/// Rejects a job name that is not an original `HotkeyType` member.
fn check_job(job: &str) -> Result<(), CommandError> {
    // Unknown names would be saved and then never run.
    if !rules::is_known_job(job) {
        return Err(invalid("unknown job"));
    }
    Ok(())
}

/// Params of `workflows.load`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadParams {
    /// The `Hotkeys` array of the `HotkeysConfig`.
    pub workflows: Vec<Value>,
    /// The application's default `TaskSettings`; kept as they are when absent.
    pub default_task_settings: Option<Value>,
    /// `WorkflowsOnlyShowEdited`; kept as it is when absent.
    pub only_edited: Option<bool>,
}

/// Replaces the list (and optionally the defaults) after the settings were loaded or changed.
pub struct Load;

impl Command for Load {
    const ID: &'static str = "workflows.load";
    type Params = LoadParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.load")
    }

    fn run(ctx: &mut Ctx, p: LoadParams) -> Result<(), CommandError> {
        // The defaults and the menu switch first, so the list is resolved against them.
        ctx.write::<WorkflowsState, _>(|s| {
            // Absent defaults keep the previous ones.
            if let Some(defaults) = p.default_task_settings {
                s.defaults = defaults;
            }
            // Same for the menu switch.
            if let Some(only_edited) = p.only_edited {
                s.only_edited = only_edited;
            }
        })?;
        // The list came from the document, so it is not written back
        store(ctx, p.workflows, false)
    }
}

/// Params of `workflows.add`.
#[derive(Deserialize, Serialize)]
pub struct AddParams {
    /// The job of the new workflow; `None` when absent (original: a new workflow has no job).
    pub job: Option<String>,
}

/// Appends a workflow that uses every default.
pub struct Add;

impl Command for Add {
    const ID: &'static str = "workflows.add";
    type Params = AddParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.add")
    }

    fn run(ctx: &mut Ctx, p: AddParams) -> Result<(), CommandError> {
        let job = p.job.unwrap_or_else(|| "None".to_owned());
        check_job(&job)?;
        // A fresh workflow has no binding.
        let workflow = create_workflow(&job, None).map_err(|_| invalid("schema"))?;
        let next = add_workflow(&list(ctx)?, workflow);
        apply(ctx, next)
    }
}

/// Params of the commands that name one workflow.
#[derive(Deserialize, Serialize)]
pub struct IndexParams {
    /// Position in the list.
    pub index: usize,
}

/// Removes a workflow.
pub struct Remove;

impl Command for Remove {
    const ID: &'static str = "workflows.remove";
    type Params = IndexParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.remove")
    }

    fn run(ctx: &mut Ctx, p: IndexParams) -> Result<(), CommandError> {
        let next = remove_workflow(&list(ctx)?, p.index);
        apply(ctx, next)
    }
}

/// Copies a workflow right after itself, without its hotkey.
pub struct Duplicate;

impl Command for Duplicate {
    const ID: &'static str = "workflows.duplicate";
    type Params = IndexParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.duplicate")
    }

    fn run(ctx: &mut Ctx, p: IndexParams) -> Result<(), CommandError> {
        let next = duplicate_workflow(&list(ctx)?, p.index);
        apply(ctx, next)
    }
}

/// Params of `workflows.move`.
#[derive(Deserialize, Serialize)]
pub struct MoveParams {
    /// Where the workflow is.
    pub from: usize,
    /// Where it goes.
    pub to: usize,
}

/// Moves a workflow to another position.
pub struct Move;

impl Command for Move {
    const ID: &'static str = "workflows.move";
    type Params = MoveParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.move")
    }

    fn run(ctx: &mut Ctx, p: MoveParams) -> Result<(), CommandError> {
        let next = move_workflow(&list(ctx)?, p.from, p.to);
        apply(ctx, next)
    }
}

/// Params of `workflows.set_job`.
#[derive(Deserialize, Serialize)]
pub struct SetJobParams {
    /// Position in the list.
    pub index: usize,
    /// The new job.
    pub job: String,
}

/// Changes the job of a workflow.
pub struct SetJob;

impl Command for SetJob {
    const ID: &'static str = "workflows.set_job";
    type Params = SetJobParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.set_job")
    }

    fn run(ctx: &mut Ctx, p: SetJobParams) -> Result<(), CommandError> {
        check_job(&p.job)?;
        edit(ctx, p.index, |w| rules::set_job(w, &p.job))
    }
}

/// Params of `workflows.set_binding`.
#[derive(Deserialize, Serialize)]
pub struct SetBindingParams {
    /// Position in the list.
    pub index: usize,
    /// `InputKey` member name of the main key.
    pub key: String,
    /// Control is held.
    #[serde(default)]
    pub ctrl: bool,
    /// Shift is held.
    #[serde(default)]
    pub shift: bool,
    /// Alt is held.
    #[serde(default)]
    pub alt: bool,
    /// The Windows/Command key is held.
    #[serde(default)]
    pub meta: bool,
}

/// Gives a workflow a hotkey.
pub struct SetBinding;

impl Command for SetBinding {
    const ID: &'static str = "workflows.set_binding";
    type Params = SetBindingParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.set_binding")
    }

    fn run(ctx: &mut Ctx, p: SetBindingParams) -> Result<(), CommandError> {
        let binding = Binding {
            key: p.key,
            ctrl: p.ctrl,
            shift: p.shift,
            alt: p.alt,
            meta: p.meta,
        };
        edit(ctx, p.index, |w| rules::set_binding(w, &binding))
    }
}

/// Removes the hotkey of a workflow.
pub struct ClearBinding;

impl Command for ClearBinding {
    const ID: &'static str = "workflows.clear_binding";
    type Params = IndexParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.clear_binding")
    }

    fn run(ctx: &mut Ctx, p: IndexParams) -> Result<(), CommandError> {
        // An empty binding is the original's "None".
        let none = Binding {
            key: String::new(),
            ctrl: false,
            shift: false,
            alt: false,
            meta: false,
        };
        edit(ctx, p.index, |w| rules::set_binding(w, &none))
    }
}

/// Params of `workflows.set_task_settings`.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetTaskParams {
    /// Position in the list.
    pub index: usize,
    /// The workflow's own `TaskSettings`.
    pub task_settings: Value,
}

/// Replaces the task settings of a workflow.
pub struct SetTaskSettings;

impl Command for SetTaskSettings {
    const ID: &'static str = "workflows.set_task_settings";
    type Params = SetTaskParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.set_task_settings")
    }

    fn run(ctx: &mut Ctx, p: SetTaskParams) -> Result<(), CommandError> {
        // Task settings are an object; anything else would break every later read.
        if p.task_settings.as_object().is_none() {
            return Err(invalid("task settings must be an object"));
        }
        edit(ctx, p.index, |w| rules::set_task(w, p.task_settings.clone()))
    }
}

/// Params of `workflows.edit_task`.
#[derive(Deserialize, Serialize)]
pub struct EditTaskParams {
    /// The workflow whose task settings the window edits; `None` edits the application defaults.
    pub index: Option<usize>,
}

/// Chooses the task settings the task window shows.
pub struct EditTask;

impl Command for EditTask {
    const ID: &'static str = "workflows.edit_task";
    type Params = EditTaskParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.edit_task")
    }

    fn run(ctx: &mut Ctx, p: EditTaskParams) -> Result<(), CommandError> {
        let count = ctx.read::<WorkflowsState>()?.count;
        // An index that is not in the list shows the defaults
        let index = p.index.filter(|i| *i < count);
        ctx.write::<TaskTarget, _>(|t| t.index = index)?;
        Ok(())
    }
}

/// Replaces the list with the default workflows of this OS.
pub struct ResetDefaults;

impl Command for ResetDefaults {
    const ID: &'static str = "workflows.reset_defaults";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            destructive: true,
            ..CommandMeta::new("cmd.workflows.reset_defaults")
        }
    }

    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        let platform = ctx.read::<WorkflowsState>()?.platform;
        let defaults = default_workflows(platform).map_err(|_| invalid("schema"))?;
        apply(ctx, defaults)
    }
}

/// Params of `workflows.find`.
#[derive(Deserialize, Serialize)]
pub struct FindParams {
    /// Exact, case-sensitive description (CLI `-workflow` / `-task`).
    pub description: String,
}

/// Answer of `workflows.find`.
#[derive(Serialize)]
pub struct Found {
    /// Position of the first match.
    pub index: Option<usize>,
}

/// Looks a workflow up by its description.
pub struct Find;

impl Command for Find {
    const ID: &'static str = "workflows.find";
    type Params = FindParams;
    type Output = Found;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.find")
    }

    fn run(ctx: &mut Ctx, p: FindParams) -> Result<Found, CommandError> {
        let all = list(ctx)?;
        // The library returns the workflow; its position is what the callers need.
        let index = find_workflow_by_description(&all, &p.description)
            .and_then(|found| all.iter().position(|w| w == found));
        Ok(Found { index })
    }
}

/// Answer of `workflows.effective`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Effective {
    /// The settings the workflow runs with.
    pub task_settings: Value,
}

/// The settings a workflow runs with: its own sections, the rest from the defaults.
pub struct EffectiveCmd;

impl Command for EffectiveCmd {
    const ID: &'static str = "workflows.effective";
    type Params = IndexParams;
    type Output = Effective;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.effective")
    }

    fn run(ctx: &mut Ctx, p: IndexParams) -> Result<Effective, CommandError> {
        let state = ctx.read::<WorkflowsState>()?;
        // A workflow that left the list has nothing to resolve.
        let Some(workflow) = state.workflows.get(p.index) else {
            return Err(invalid("no such workflow"));
        };
        Ok(Effective {
            task_settings: rules::effective(workflow, &state.defaults),
        })
    }
}

/// Answer of `workflows.menu`.
#[derive(Serialize)]
pub struct Menu {
    /// The rows of the workflows menu.
    pub entries: Vec<MenuEntry>,
}

/// The workflows for the main window and the tray menu.
pub struct MenuCmd;

impl Command for MenuCmd {
    const ID: &'static str = "workflows.menu";
    type Params = ();
    type Output = Menu;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.menu")
    }

    fn run(ctx: &mut Ctx, _p: ()) -> Result<Menu, CommandError> {
        let state = ctx.read::<WorkflowsState>()?;
        Ok(Menu {
            entries: rules::menu(&state.workflows, state.only_edited),
        })
    }
}

/// Answer of `workflows.export`.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Exported {
    /// The `Hotkeys` array as it is saved (sections that use the defaults are written as null).
    pub hotkeys: Vec<Value>,
}

/// The list as the `HotkeysConfig` stores it; the settings feature saves it.
pub struct Export;

impl Command for Export {
    const ID: &'static str = "workflows.export";
    type Params = ();
    type Output = Exported;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.export")
    }

    fn run(ctx: &mut Ctx, _p: ()) -> Result<Exported, CommandError> {
        Ok(Exported {
            hotkeys: cleanup_workflows(&ctx.read::<WorkflowsState>()?.workflows),
        })
    }
}

/// Runs the job of a workflow: resolves its settings and asks the jobs feature (by id) to dispatch it.
pub struct Trigger;

impl Command for Trigger {
    const ID: &'static str = "workflows.trigger";
    type Params = IndexParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.trigger")
    }

    fn run(ctx: &mut Ctx, p: IndexParams) -> Result<(), CommandError> {
        let state = ctx.read::<WorkflowsState>()?;
        // A press of a workflow that was removed meanwhile is stale and ignored.
        let Some(workflow) = state.workflows.get(p.index) else {
            return Ok(());
        };
        let job = rules::job_of(workflow).to_owned();
        // Job None is a workflow that only holds settings.
        if job.is_empty() || job == "None" {
            return Ok(());
        }
        let request = CommandRequest {
            id: "jobs.run".into(),
            params: json!({
                "job": job,
                "workflow": { "index": p.index, "description": rules::description_of(workflow) },
                "taskSettings": rules::effective(workflow, &state.defaults),
            }),
        };
        // The follow-up keeps the origin of the press, so `Hotkey` reaches the jobs feature.
        ctx.enqueue(request);
        Ok(())
    }
}

/// Params of `workflows.trigger_by_description`.
#[derive(Deserialize, Serialize)]
pub struct DescriptionParams {
    /// The description to match exactly (the CLI `-workflow` argument).
    pub description: String,
}

/// Runs the first workflow with this description (the command-line `-workflow "<description>"`).
pub struct TriggerByDescription;

impl Command for TriggerByDescription {
    const ID: &'static str = "workflows.trigger_by_description";
    type Params = DescriptionParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.trigger_by_description")
    }

    fn run(ctx: &mut Ctx, p: DescriptionParams) -> Result<(), CommandError> {
        let state = ctx.read::<WorkflowsState>()?;
        // The first exact match wins, as in the original.
        let Some(index) = state
            .workflows
            .iter()
            .position(|w| rules::description_of(w) == p.description)
        else {
            // Nothing runs when no description matches.
            return Err(CommandError::Failed {
                key: "workflow.not-found".to_owned(),
                detail: "no workflow has this description".to_owned(),
            });
        };
        // Reuse the normal trigger so the follow-up and the origin behave the same.
        ctx.enqueue(CommandRequest {
            id: Trigger::ID.into(),
            params: json!({ "index": index }),
        });
        Ok(())
    }
}

/// Params of `workflows.run_with_file`.
#[derive(Deserialize, Serialize)]
pub struct RunWithFileParams {
    /// The `-task` description to match exactly (case-sensitive).
    pub description: String,
    /// The job to run (original member name).
    pub job: String,
    /// The file or URL the job works on.
    pub file: String,
}

/// Runs a job on a bare file or URL with the settings of the workflow named by `-task <description>`; a description that
/// matches no workflow uses the defaults (Original: `ShareXCLIManager` `-task`; `$TS` `intent-handlers.ts` `settingsOf`).
pub struct RunWithFile;

impl Command for RunWithFile {
    const ID: &'static str = "workflows.run_with_file";
    type Params = RunWithFileParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.workflows.run_with_file")
    }

    fn run(ctx: &mut Ctx, p: RunWithFileParams) -> Result<(), CommandError> {
        let state = ctx.read::<WorkflowsState>()?;
        // The first exact match wins, as for `-workflow`; no match leaves the settings out so the jobs feature uses the defaults
        let found = state
            .workflows
            .iter()
            .position(|w| rules::description_of(w) == p.description);
        let task_settings = found.map(|i| rules::effective(&state.workflows[i], &state.defaults));
        // The jobs feature dispatches the job; the follow-up keeps the origin of the launch
        ctx.enqueue(CommandRequest {
            id: "jobs.run".into(),
            params: json!({
                "job": p.job, "file": p.file, "taskSettings": task_settings,
                // A matched workflow is named, so its settings stay with the uploads the job starts
                "workflow": found.map(|index| json!({ "index": index, "description": p.description })),
            }),
        });
        Ok(())
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // The list from the settings, and its edits.
    ins.command::<Load>()?;
    ins.command::<Add>()?;
    ins.command::<Remove>()?;
    ins.command::<Duplicate>()?;
    ins.command::<Move>()?;
    ins.command::<SetJob>()?;
    ins.command::<SetBinding>()?;
    ins.command::<ClearBinding>()?;
    ins.command::<SetTaskSettings>()?;
    ins.command::<EditTask>()?;
    ins.command::<ResetDefaults>()?;
    // The queries.
    ins.command::<Find>()?;
    ins.command::<EffectiveCmd>()?;
    ins.command::<MenuCmd>()?;
    ins.command::<Export>()?;
    // Running a workflow's job.
    ins.command::<Trigger>()?;
    ins.command::<TriggerByDescription>()?;
    ins.command::<RunWithFile>()?;
    Ok(())
}
