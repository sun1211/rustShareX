//! The commands of the destination settings window (S-DEST-01): the logins, lists, picks and links of the service cards, and the
//! request to open the window on a page. The steps that call the network run on the IO pool and report through
//! `upload.dest.done`; the outcome in the inspected state holds fixed texts and counts, never credentials or names (convention §13).
//!
//! Original: `DestinationSettingsAccounts` and the `NavigateTo` of the destination settings window. Ported from: `$TS`
//! `destination-actions.ts` and `requestDestinationSettings`.

use crate::account_commands::{deps, meta_job, spawn};
use crate::accounts::{FAILED_MESSAGE, NO_KEY_MESSAGE};
use crate::destination_actions::HostActions;
use crate::engine::Setup;
use crate::mega::Folder;
use crate::state::{DestNav, DestOutcome, UploadDeps, UploadState};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;
use sx_kernel::message::message;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_uploaders::registry::uploader_meta;

/// The destination actions, or the refusal of a build without the platform pieces.
fn hosts(d: &UploadDeps) -> Result<Arc<HostActions>, CommandError> {
    d.hosts
        .clone()
        .ok_or_else(|| CommandError::Disabled(message("upload.no_accounts")))
}

/// A page login: which page, and the credentials of the pages that do not store them.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct LoginParams {
    /// `mega`, `imageshack`, `pastebin`, `puush` or `lobfile`.
    pub page: String,
    /// The e-mail or user name of puush and LobFile (not stored).
    pub email: String,
    /// The password of puush and LobFile (not stored).
    pub password: String,
    /// The MEGA two-factor code of the retry.
    pub code: Option<String>,
}

/// A page listing.
#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListParams {
    /// `imgur`, `pushbullet`, `onedrive`, `box` or `mega`.
    pub page: String,
    /// The folder whose children to list (empty for the root).
    pub parent_id: String,
}

/// A pick from a loaded list.
#[derive(Default, Deserialize, Serialize)]
pub struct SelectParams {
    /// `imgur` or `pushbullet`.
    pub page: String,
    /// The album id or the device key.
    pub id: String,
}

/// A fixed link of the pages.
#[derive(Default, Deserialize, Serialize)]
pub struct LinkParams {
    /// One of [`crate::destination_actions::LINKS`].
    pub link: String,
}

/// The window to open and the page to show.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct OpenParams {
    /// The page id of the deep link, empty to keep the page on screen.
    pub page: String,
}

/// The JSON body `upload.dest.done` receives for a finished step.
fn outcome_json(action: &str, page: &str, o: &crate::mega::ActionOutcome) -> Value {
    json!({
        "action": action,
        "page": page,
        "ok": o.ok,
        "needsCode": o.needs_code,
        "message": o.message,
        "items": o.items.iter().map(|f| json!({"id": f.id, "name": f.name})).collect::<Vec<_>>(),
    })
}

/// What `upload.dest.done` receives when the step's job panicked.
fn failure_json(action: &str, page: &str) -> Value {
    json!({ "action": action, "page": page, "ok": false, "needsCode": false, "message": FAILED_MESSAGE, "items": [] })
}

/// Logs in on a page with its credentials; the answer comes through `upload.dest.done`.
pub struct Login;

impl Command for Login {
    const ID: &'static str = "upload.dest.login";
    type Params = LoginParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.upload.dest.login")
    }

    fn run(ctx: &mut Ctx, p: LoginParams) -> Result<(), CommandError> {
        let d = deps(ctx)?;
        let actions = hosts(&d)?;
        // The settings feature's newer document comes first
        crate::bridge::pull(ctx, &d);
        let page = p.page.clone();
        spawn(
            ctx,
            Self::ID,
            Done::ID,
            move || {
                outcome_json(
                    "login",
                    &p.page,
                    &actions.login(&p.page, &p.email, &p.password, p.code.as_deref()),
                )
            },
            // A panicking login ends as a failed step
            failure_json("login", &page),
        );
        Ok(())
    }
}

/// Lists the remote items of a page; the answer comes through `upload.dest.done`.
pub struct List;

impl Command for List {
    const ID: &'static str = "upload.dest.list";
    type Params = ListParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.upload.dest.list")
    }

    fn run(ctx: &mut Ctx, p: ListParams) -> Result<(), CommandError> {
        let d = deps(ctx)?;
        let actions = hosts(&d)?;
        // The settings feature's newer document comes first
        crate::bridge::pull(ctx, &d);
        let page = p.page.clone();
        spawn(
            ctx,
            Self::ID,
            Done::ID,
            move || outcome_json("list", &p.page, &actions.list(&p.page, &p.parent_id)),
            // A panicking listing ends as a failed step
            failure_json("list", &page),
        );
        Ok(())
    }
}

/// Picks a loaded Imgur album or Pushbullet device.
pub struct Select;

impl Command for Select {
    const ID: &'static str = "upload.dest.select";
    type Params = SelectParams;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.upload.dest.select")
    }

    fn run(ctx: &mut Ctx, p: SelectParams) -> Result<bool, CommandError> {
        let d = deps(ctx)?;
        let actions = hosts(&d)?;
        crate::bridge::pull(ctx, &d);
        let picked = actions.select(&p.page, &p.id);
        // The pick edited the document: hand it over like any other edit
        crate::bridge::push(ctx, &d)?;
        Ok(picked)
    }
}

/// Opens one of the fixed links of the pages in the browser.
pub struct Link;

impl Command for Link {
    const ID: &'static str = "upload.dest.link";
    type Params = LinkParams;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.upload.dest.link")
    }

    fn run(ctx: &mut Ctx, p: LinkParams) -> Result<bool, CommandError> {
        let d = deps(ctx)?;
        let actions = hosts(&d)?;
        crate::bridge::pull(ctx, &d);
        Ok(actions.open_link(&p.link))
    }
}

/// How a page step ended; only its job sends it.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DoneParams {
    /// `login` or `list`.
    pub action: String,
    /// The destination page.
    pub page: String,
    /// Whether it worked.
    pub ok: bool,
    /// MEGA asked for the two-factor code.
    #[serde(default)]
    pub needs_code: bool,
    /// The failure text.
    #[serde(default)]
    pub message: Option<String>,
    /// The listed items (kept out of the inspected state).
    #[serde(default)]
    pub items: Vec<Value>,
}

/// A page step ended: the counts go into the state, a folder listing into the deps, and the edit to the settings feature.
pub struct Done;

impl Command for Done {
    const ID: &'static str = "upload.dest.done";
    type Params = DoneParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.upload.dest.done")
    }

    fn run(ctx: &mut Ctx, p: DoneParams) -> Result<(), CommandError> {
        let d = deps(ctx)?;
        // A folder listing replaces the remembered folders; the album and device lists live in the document
        if p.action == "list" && matches!(p.page.as_str(), "onedrive" | "box" | "mega") {
            let folders = p
                .items
                .iter()
                .map(|i| Folder {
                    id: i["id"].as_str().unwrap_or_default().to_owned(),
                    name: i["name"].as_str().unwrap_or_default().to_owned(),
                })
                .collect();
            // A poisoned lock drops the list; the next listing replaces it
            if let Ok(mut slot) = d.folders.lock() {
                *slot = folders;
            }
        }
        // A login or a listing stored its result in the document
        crate::bridge::push(ctx, &d)?;
        ctx.write::<UploadState, _>(|s| {
            s.done_seq += 1;
            s.dest = Some(DestOutcome {
                seq: s.done_seq,
                action: p.action,
                page: p.page,
                ok: p.ok,
                needs_code: p.needs_code,
                // A host's own error text may quote what was sent: it is redacted before it reaches the inspected state
                message: p.message.map(|m| sx_kernel::redact::redact(&m)),
                items: p.items.len(),
            });
        })?;
        Ok(())
    }
}

/// Asks for the destination settings window, on a page when the request names one (`NavigateTo(pageId)`).
pub struct Open;

impl Command for Open {
    const ID: &'static str = "upload.dest.open";
    type Params = OpenParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.upload.dest.open")
    }

    fn run(ctx: &mut Ctx, p: OpenParams) -> Result<(), CommandError> {
        // An unknown page id is a bad request, not a window on the wrong page
        if !p.page.is_empty() && crate::pages::page_by_id(&p.page).is_none() {
            return Err(CommandError::InvalidParams(format!(
                "no destination page `{}`",
                p.page
            )));
        }
        let seq = ctx.read::<UploadState>()?.dest_nav.as_ref().map_or(0, |n| n.seq) + 1;
        ctx.write::<UploadState, _>(|s| s.dest_nav = Some(DestNav { seq, page: p.page }))?;
        Ok(())
    }
}

/// The destination to check.
#[derive(Deserialize, Serialize)]
pub struct CheckParams {
    /// The destination (`kind:Name`).
    pub id: String,
}

/// Tells the user when a chosen destination is not set up, or cannot work in this build: the check of an upload, before there is one.
pub struct Check;

impl Command for Check {
    const ID: &'static str = "upload.dest.check";
    type Params = CheckParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.upload.dest.check")
    }

    fn run(ctx: &mut Ctx, p: CheckParams) -> Result<(), CommandError> {
        // An unknown id is a bad request, not a destination without settings
        let Some(meta) = uploader_meta(&p.id) else {
            return Err(CommandError::InvalidParams(format!("no destination `{}`", p.id)));
        };
        let d = deps(ctx)?;
        // The settings feature's newer document comes first
        crate::bridge::pull(ctx, &d);
        // Two short texts: what is wrong, and what to do
        let (title, text) = match d.config.setup_of(&p.id, d.services.as_deref()) {
            // A destination that is ready needs no word
            Setup::Ready => return Ok(()),
            Setup::Missing => (
                format!("{} is not set up", meta.label),
                "Open Destination settings to set it up.".to_owned(),
            ),
            Setup::NoAppKey => (
                format!("{} cannot be used yet", meta.label),
                format!("{NO_KEY_MESSAGE} Choose another one."),
            ),
        };
        ctx.enqueue(CommandRequest {
            id: "notifications.show_tip".into(),
            params: json!({ "title": title, "text": text }),
        });
        Ok(())
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // One registration per command; any refusal stops the install
    ins.command::<Login>()?;
    ins.command::<List>()?;
    ins.command::<Select>()?;
    ins.command::<Link>()?;
    ins.command::<Done>()?;
    ins.command::<Open>()?;
    ins.command::<Check>()
}
