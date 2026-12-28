//! The upload commands: the settings window's upload pages and the custom uploader library (S-CU-01).
//!
//! Params and outputs are JSON; the services work on the settings document's own value type, so each command converts at
//! the edge. The commands hold no rules: `UploaderConfig` and `CustomUploaderService` do.

use crate::account_commands::{deps, meta_job, spawn};
use crate::custom::{
    Answer, ExportedFile, ImportReport, Library, OPEN_UNREADABLE, OpenedImport, SxcuFile, TestInput,
    TestStatus,
};
use crate::state::{CustomOutcome, UploadDeps, UploadEnv, UploadState};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_sxcu::DestinationFlag;

/// The kernel value as the document value.
fn doc(value: &Value) -> Result<sx_sharex_json::Value, CommandError> {
    sx_sharex_json::to_value(value).map_err(|e| CommandError::InvalidParams(e.to_string()))
}

/// The document value as the kernel value.
fn out(value: &sx_sharex_json::Value) -> Value {
    sx_sharex_json::from_value(value).unwrap_or(Value::Null)
}

/// A refusal of the service as a failed command (the text is fixed, never user content).
fn refused(key: &str, detail: impl std::fmt::Debug) -> CommandError {
    CommandError::Failed {
        key: key.to_owned(),
        detail: format!("{detail:?}"),
    }
}

/// Copies the library counts into the inspected slice.
fn sync(ctx: &mut Ctx) -> Result<(), CommandError> {
    let lib = ctx.read::<UploadEnv>()?.0.custom.library();
    ctx.write::<UploadState, _>(|s| {
        s.custom_count = lib.items.len();
        // One stored index per destination type
        for (slot, flag) in s.selected.iter_mut().zip(DestinationFlag::ALL) {
            *slot = lib.selected(flag);
        }
    })?;
    Ok(())
}

/// The library as JSON.
fn library_json(lib: &Library) -> Value {
    json!({
        "items": lib.items.iter().map(|i| json!({
            "index": i.index, "title": i.title, "host": i.host, "requestUrl": i.request_url,
            "destinations": i.destinations.iter().map(|f| f.name()).collect::<Vec<_>>(),
            "hasSecrets": i.has_secrets,
        })).collect::<Vec<_>>(),
        "selected": DestinationFlag::ALL.iter().map(|f| lib.selected(*f)).collect::<Vec<_>>(),
    })
}

/// An exported file as JSON.
fn file_json(f: &ExportedFile) -> Value {
    json!({"fileName": f.file_name, "text": f.text})
}

/// Declares a command that takes `$params`, runs `$body` over the services and then refreshes the inspected slice.
macro_rules! command {
    ($ty:ident, $id:literal, $label:literal, $params:ty, $out:ty, |$deps:ident, $p:ident| $body:expr) => {
        #[doc = concat!("`", $id, "`.")]
        pub struct $ty;

        impl Command for $ty {
            const ID: &'static str = $id;
            type Params = $params;
            type Output = $out;

            fn metadata() -> CommandMeta {
                CommandMeta::new($label)
            }

            fn run(ctx: &mut Ctx, $p: $params) -> Result<$out, CommandError> {
                let $deps = ctx.read::<UploadEnv>()?.0.clone();
                // The settings feature's newer document comes first, an edit goes back after the body
                crate::bridge::pull(ctx, &$deps);
                let result = $body;
                crate::bridge::push(ctx, &$deps)?;
                sync(ctx)?;
                result
            }
        }
    };
}

/// An index.
#[derive(Deserialize, Serialize)]
pub struct IndexParams {
    /// The position in the list.
    pub index: usize,
}

/// A page field write.
#[derive(Deserialize, Serialize)]
pub struct SetParams {
    /// The field path.
    pub path: String,
    /// The new value.
    pub value: Value,
}

/// A path.
#[derive(Deserialize, Serialize)]
pub struct PathParams {
    /// The field path.
    pub path: String,
}

/// An update.
#[derive(Deserialize, Serialize)]
pub struct UpdateParams {
    /// The position in the list.
    pub index: usize,
    /// The members to write.
    pub patch: Value,
}

/// A selection.
#[derive(Deserialize, Serialize)]
pub struct SelectParams {
    /// The destination type name (`ImageUploader`, …).
    pub kind: String,
    /// The position in the list.
    pub index: usize,
}

/// Files to import.
#[derive(Deserialize, Serialize)]
pub struct ImportParams {
    /// The files.
    pub files: Vec<FileParam>,
}

/// One file.
#[derive(Deserialize, Serialize)]
pub struct FileParam {
    /// The name.
    pub name: String,
    /// The text.
    pub text: String,
}

/// The params of a custom uploader test.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestParams {
    /// The destination type name (`ImageUploader`, …).
    pub kind: String,
    /// The uploader's position in the list.
    pub index: usize,
    /// The text of a text test.
    #[serde(default)]
    pub text: Option<String>,
    /// A file to send instead of the sample picture.
    #[serde(default)]
    pub file: Option<FileParam>,
    /// A link for shortener and sharing tests.
    #[serde(default)]
    pub url: Option<String>,
    /// The default task settings the test starts from.
    #[serde(default = "empty_object")]
    pub settings: Value,
}

/// `{}`.
fn empty_object() -> Value {
    json!({})
}

/// The syntax test input.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyntaxParams {
    /// The response text.
    pub response_text: String,
    /// The expression.
    pub expression: String,
}

command!(
    ConfigView,
    "upload.config.view",
    "cmd.upload.config.view",
    Value,
    Value,
    |d, _p| Ok(out(&d.config.view()))
);
command!(
    ConfigSet,
    "upload.config.set",
    "cmd.upload.config.set",
    SetParams,
    bool,
    |d, p| {
        d.config
            .set(&p.path, &doc(&p.value)?)
            .map(|()| true)
            .map_err(|e| refused("upload.refused", e))
    }
);
command!(
    ConfigDisconnect,
    "upload.config.disconnect",
    "cmd.upload.config.disconnect",
    PathParams,
    bool,
    |d, p| {
        d.config
            .disconnect(&p.path)
            .map(|()| true)
            .map_err(|e| refused("upload.refused", e))
    }
);
command!(
    Library_,
    "upload.custom.library",
    "cmd.upload.custom.library",
    Value,
    Value,
    |d, _p| Ok(library_json(&d.custom.library()))
);
command!(
    Create,
    "upload.custom.create",
    "cmd.upload.custom.create",
    Value,
    usize,
    |d, _p| Ok(d.custom.create())
);
command!(
    Update,
    "upload.custom.update",
    "cmd.upload.custom.update",
    UpdateParams,
    bool,
    |d, p| { Ok(d.custom.update(p.index, &doc(&p.patch)?)) }
);
command!(
    Duplicate,
    "upload.custom.duplicate",
    "cmd.upload.custom.duplicate",
    IndexParams,
    Option<usize>,
    |d, p| { Ok(d.custom.duplicate(p.index)) }
);
command!(
    Remove,
    "upload.custom.remove",
    "cmd.upload.custom.remove",
    IndexParams,
    bool,
    |d, p| Ok(d.custom.remove(p.index))
);
command!(
    Clear,
    "upload.custom.clear",
    "cmd.upload.custom.clear",
    Value,
    bool,
    |d, _p| {
        d.custom.clear();
        Ok(true)
    }
);
command!(
    Select,
    "upload.custom.select",
    "cmd.upload.custom.select",
    SelectParams,
    bool,
    |d, p| {
        // The kind is one of the five flag names
        let flag = DestinationFlag::ALL
            .iter()
            .copied()
            .find(|f| f.name() == p.kind)
            .ok_or_else(|| CommandError::InvalidParams("unknown destination type".to_owned()))?;
        Ok(d.custom.set_selected(flag, p.index))
    }
);
/// `upload.custom.import`: adds the `.sxcu` files, and leaves how it went in the state for the window (S-CU-01).
pub struct Import;

impl Command for Import {
    const ID: &'static str = "upload.custom.import";
    type Params = ImportParams;
    type Output = Value;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.upload.custom.import")
    }

    fn run(ctx: &mut Ctx, p: ImportParams) -> Result<Value, CommandError> {
        let d = ctx.read::<UploadEnv>()?.0.clone();
        // The settings feature's newer document comes first, the edit goes back after the import
        crate::bridge::pull(ctx, &d);
        let files: Vec<SxcuFile> = p
            .files
            .into_iter()
            .map(|f| SxcuFile {
                name: f.name,
                text: f.text,
            })
            .collect();
        let report = d.custom.import_files(&files);
        crate::bridge::push(ctx, &d)?;
        sync(ctx)?;
        record_import(ctx, &d, &report)?;
        Ok(json!({"imported": report.imported, "errors": report.errors}))
    }
}

/// Params of `upload.custom.open`.
#[derive(Deserialize, Serialize)]
pub struct OpenParams {
    /// The `.sxcu` file a launch names (`-CustomUploader <file>`).
    pub file: String,
    /// The button the user pressed (`yes`, `no` or `cancel`); without one the command only reads the file and asks.
    #[serde(default)]
    pub answer: Option<String>,
}

/// The answer a button name stands for; any other name counts as closing the box.
fn answer_of(name: &str) -> Option<Answer> {
    // The names are the message box's button slugs
    match name {
        "yes" => Some(Answer::Yes),
        "no" => Some(Answer::No),
        "cancel" => Some(Answer::Cancel),
        _ => None,
    }
}

/// What importing an opened file did, as the caller reads it.
fn opened_json(opened: &OpenedImport) -> Value {
    json!({ "status": opened.status, "message": opened.message })
}

/// `upload.custom.open`: a `.sxcu` opened from the OS (S-COM-01). Without an answer it returns the question to show
/// (`status` `ask`, with `caption`, `message` and `buttons`) or the reason the file is refused; with the button the user
/// pressed it imports the file as the answer says (Original: `TaskHelpers.ImportCustomUploader`).
pub struct Open;

impl Command for Open {
    const ID: &'static str = "upload.custom.open";
    type Params = OpenParams;
    type Output = Value;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.upload.custom.open")
    }

    fn run(ctx: &mut Ctx, p: OpenParams) -> Result<Value, CommandError> {
        let d = ctx.read::<UploadEnv>()?.0.clone();
        // 1. An unreadable file (or a build without the platform pieces) imports nothing and says so
        let Some(file) = d
            .desktop
            .as_ref()
            .and_then(|host| host.read_opened(Path::new(&p.file)))
        else {
            // Stop here: the caller shows the reason
            return Ok(json!({ "status": "refused", "message": OPEN_UNREADABLE }));
        };
        // 2. The settings feature's newer document comes first, so the import adds to the saved library
        crate::bridge::pull(ctx, &d);
        // 3. Without an answer: let the import ask its question and answer it with nothing, which adds nothing
        let Some(answer) = p.answer else {
            let mut asked = None;
            let opened = d.custom.import_opened(&file, &mut |question| {
                asked = Some(question.clone());
                None
            });
            // The question when there is one; otherwise the file was refused
            return Ok(match asked {
                Some(q) => {
                    json!({ "status": "ask", "caption": q.caption, "message": q.message, "buttons": q.buttons })
                }
                None => opened_json(&opened),
            });
        };
        // 4. With the answer: the import adds (and activates) or imports nothing, and the edit goes back to settings
        let opened = d.custom.import_opened(&file, &mut |_| answer_of(&answer));
        crate::bridge::push(ctx, &d)?;
        sync(ctx)?;
        // 5. An activation also makes the custom uploader the default destination of its types
        // Ported: $TS custom-uploader-service.ts `importOpened` (`defaultTaskSettings` update, saved soon)
        for (member, uploader) in &opened.task_settings {
            ctx.enqueue(CommandRequest {
                id: "settings.set".into(),
                params: json!({
                    "section": "application",
                    "path": format!("DefaultTaskSettings.{member}"),
                    "value": uploader,
                }),
            });
        }
        Ok(opened_json(&opened))
    }
}

/// Leaves the outcome of an import where the window finds it: the count in the state, the reason of the last refusal beside it.
fn record_import(ctx: &mut Ctx, d: &UploadDeps, report: &ImportReport) -> Result<(), CommandError> {
    // The reason may quote the file, so it stays out of the inspected state; a poisoned lock drops it
    if let Ok(mut last) = d.custom_last.lock() {
        last.import_error = report.errors.last().cloned();
    }
    // Files added win; otherwise a refusal says why; no `.sxcu` among the files is a plain nothing
    let status = if report.imported > 0 {
        "imported"
    } else if report.errors.is_empty() {
        "nothing"
    } else {
        "refused"
    };
    record_outcome(ctx, "import", status, report.imported)
}

/// Writes the next outcome of the custom uploader window into the state.
fn record_outcome(ctx: &mut Ctx, action: &str, status: &str, count: usize) -> Result<(), CommandError> {
    let seq = ctx.read::<UploadState>()?.custom.as_ref().map_or(0, |c| c.seq) + 1;
    ctx.write::<UploadState, _>(|s| {
        s.custom = Some(CustomOutcome {
            seq,
            action: action.to_owned(),
            status: status.to_owned(),
            count,
        });
    })?;
    Ok(())
}

command!(
    Export,
    "upload.custom.export",
    "cmd.upload.custom.export",
    IndexParams,
    Value,
    |d, p| {
        d.custom
            .export_item(p.index)
            .map(|f| file_json(&f))
            .map_err(|m| refused("upload.export-refused", m))
    }
);
command!(
    Test,
    "upload.custom.test",
    "cmd.upload.custom.test",
    TestParams,
    Value,
    |d, p| {
        let flag = DestinationFlag::ALL
            .iter()
            .copied()
            .find(|f| f.name() == p.kind)
            .ok_or_else(|| CommandError::InvalidParams("unknown destination type".to_owned()))?;
        let base = doc(&p.settings)?;
        // A file or link replaces the samples
        let input = TestInput {
            file: p.file.map(|f| (f.text.into_bytes(), f.name)),
            url: p.url.clone(),
        };
        let outcome = d
            .custom
            .test(flag, p.index, p.text.as_deref(), Some(&input), &base);
        Ok(json!({
            "status": format!("{:?}", outcome.status),
            "url": outcome.url,
            "errors": outcome.errors,
            "responseText": outcome.response_text,
        }))
    }
);
command!(
    TestSyntax,
    "upload.custom.testSyntax",
    "cmd.upload.custom.testSyntax",
    SyntaxParams,
    String,
    |d, p| { Ok(d.custom.test_syntax(&p.response_text, &p.expression)) }
);

/// The destination type a command names.
fn flag_named(kind: &str) -> Result<DestinationFlag, CommandError> {
    DestinationFlag::ALL
        .iter()
        .copied()
        .find(|f| f.name() == kind)
        .ok_or_else(|| CommandError::InvalidParams("unknown destination type".to_owned()))
}

/// The word of a test status in the state (`completed`, `failed`, `cancelled`).
fn status_word(status: TestStatus) -> &'static str {
    // One word per status
    match status {
        TestStatus::Completed => "completed",
        TestStatus::Failed => "failed",
        TestStatus::Cancelled => "cancelled",
    }
}

/// `upload.custom.runTest`: the test of `upload.custom.test` on the IO pool, so the window stays alive while the host answers
/// ("Testing {0}..."); the answer comes through `upload.custom.tested`.
pub struct RunTest;

impl Command for RunTest {
    const ID: &'static str = "upload.custom.runTest";
    type Params = TestParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.upload.custom.runTest")
    }

    fn run(ctx: &mut Ctx, p: TestParams) -> Result<(), CommandError> {
        let d = deps(ctx)?;
        let flag = flag_named(&p.kind)?;
        let base = doc(&p.settings)?;
        // The settings feature's newer document comes first: the test runs over what the window shows
        crate::bridge::pull(ctx, &d);
        // The answer of an earlier test must not be taken for this one's if its job fails
        if let Ok(mut last) = d.custom_last.lock() {
            last.test = None;
        }
        let worker = Arc::clone(&d);
        spawn(
            ctx,
            Self::ID,
            Tested::ID,
            move || {
                // A file or link replaces the samples, as in `upload.custom.test`
                let input = TestInput {
                    file: p.file.map(|f| (f.text.into_bytes(), f.name)),
                    url: p.url,
                };
                let outcome = worker
                    .custom
                    .test(flag, p.index, p.text.as_deref(), Some(&input), &base);
                let status = status_word(outcome.status);
                // The answer stays beside the state (it holds the host's text); the job reports only its status word
                if let Ok(mut last) = worker.custom_last.lock() {
                    last.test = Some(outcome);
                }
                json!({ "status": status })
            },
            // A panicking test ends as a failed one
            json!({ "status": "failed" }),
        )
    }
}

/// How a test ended; only its job sends it.
#[derive(Deserialize, Serialize)]
pub struct TestedParams {
    /// `completed`, `failed` or `cancelled`.
    pub status: String,
}

/// `upload.custom.tested`: the test of the window ended; the state says how, the answer waits beside it.
pub struct Tested;

impl Command for Tested {
    const ID: &'static str = "upload.custom.tested";
    type Params = TestedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.upload.custom.tested")
    }

    fn run(ctx: &mut Ctx, p: TestedParams) -> Result<(), CommandError> {
        ctx.write::<UploadState, _>(UploadState::step_ended)?;
        record_outcome(ctx, "test", &p.status, 0)
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // The settings pages
    ins.command::<ConfigView>()?;
    ins.command::<ConfigSet>()?;
    ins.command::<ConfigDisconnect>()?;
    // The custom uploader library
    ins.command::<Library_>()?;
    ins.command::<Create>()?;
    ins.command::<Update>()?;
    ins.command::<Duplicate>()?;
    ins.command::<Remove>()?;
    ins.command::<Clear>()?;
    ins.command::<Select>()?;
    ins.command::<Import>()?;
    ins.command::<Open>()?;
    ins.command::<Export>()?;
    ins.command::<Test>()?;
    ins.command::<RunTest>()?;
    ins.command::<Tested>()?;
    ins.command::<TestSyntax>()?;
    crate::account_commands::install(ins)?;
    // The destination settings window's buttons
    crate::destination_commands::install(ins)
}
