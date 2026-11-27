//! The upload commands: the settings window's upload pages and the custom uploader library (S-CU-01).
//!
//! Params and outputs are JSON; the services work on the settings document's own value type, so each command converts at
//! the edge. The commands hold no rules: `UploaderConfig` and `CustomUploaderService` do.

use crate::custom::{ExportedFile, Library, SxcuFile, TestInput};
use crate::state::{UploadEnv, UploadState};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, InstallError, Installer};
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
command!(
    Import,
    "upload.custom.import",
    "cmd.upload.custom.import",
    ImportParams,
    Value,
    |d, p| {
        let files: Vec<SxcuFile> = p
            .files
            .into_iter()
            .map(|f| SxcuFile {
                name: f.name,
                text: f.text,
            })
            .collect();
        let report = d.custom.import_files(&files);
        Ok(json!({"imported": report.imported, "errors": report.errors}))
    }
);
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
    ins.command::<Export>()?;
    ins.command::<Test>()?;
    ins.command::<TestSyntax>()?;
    crate::account_commands::install(ins)
}
