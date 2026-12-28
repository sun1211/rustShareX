//! The account and MEGA commands: the flows that call the network run on the IO pool and report through `upload.account.done`
//! (the dispatcher never waits for a provider). The outcome in the inspected state holds fixed messages, never tokens, codes,
//! credentials or folder names (convention §13).
//!
//! Original: `AccountService` and the destination actions of `$TS`. The MEGA calls report that MEGA is unavailable until R7-10.

use crate::accounts::{AccountService, FAILED_MESSAGE};
use crate::state::{AccountOutcome, MegaOutcome, UploadDeps, UploadEnv, UploadState};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;
use sx_contracts::origin::Origin;
use sx_kernel::jobs::{JobSpec, Pool};
use sx_kernel::message::message;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};

/// The shared deps.
pub(crate) fn deps(ctx: &Ctx) -> Result<Arc<UploadDeps>, CommandError> {
    Ok(Arc::clone(&ctx.read::<UploadEnv>()?.0))
}

/// The account service, or the refusal of a build without the platform pieces.
fn accounts(d: &UploadDeps) -> Result<Arc<AccountService>, CommandError> {
    d.accounts
        .clone()
        .ok_or_else(|| CommandError::Disabled(message("upload.no_accounts")))
}

/// A request for `upload.account.done` or `upload.mega.done`.
fn request(id: &'static str, params: Value) -> CommandRequest {
    CommandRequest {
        id: id.into(),
        params,
    }
}

/// Metadata of a command only the job that ended may send.
pub(crate) fn meta_job(label: &'static str) -> CommandMeta {
    CommandMeta {
        origins: &[Origin::Job],
        ..CommandMeta::new(label)
    }
}

/// Runs `work` on the IO pool and posts its answer to `done`; a panic posts `failure`.
pub(crate) fn spawn(
    ctx: &mut Ctx,
    name: &'static str,
    done: &'static str,
    work: impl FnOnce() -> Value + Send + 'static,
    failure: Value,
) -> Result<(), CommandError> {
    ctx.request_job(JobSpec {
        pool: Pool::Io,
        key: None,
        group: None,
        name,
        run: Box::new(move |_env| request(done, work())),
        failure: request(done, failure),
    });
    // The windows show that the server is being asked
    ctx.write::<UploadState, _>(|s| s.running += 1)
}

/// An account member.
#[derive(Deserialize, Serialize)]
pub struct MemberParams {
    /// The account member (`ImgurOAuth2Info`, …).
    pub member: String,
}

/// A code pasted from the provider's page.
#[derive(Deserialize, Serialize)]
pub struct CompleteParams {
    /// The account member.
    pub member: String,
    /// The code, PIN or verifier.
    pub code: String,
}

/// The two-factor code of a MEGA retry.
#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct MegaLoginParams {
    /// The code, when MEGA asked for it.
    pub code: Option<String>,
}

/// A MEGA folder to list.
#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MegaListParams {
    /// The node id (empty for the root).
    pub parent_id: String,
}

/// Marks a browser sign-in as running, so the S-DEST-02 window opens; the other steps have no wait.
fn begin(ctx: &mut Ctx, action: &str, member: &str) -> Result<(), CommandError> {
    // Only the loopback flow waits for the browser
    if action == "connect" {
        ctx.write::<UploadState, _>(|s| s.authorizing = Some(member.to_owned()))?;
    }
    Ok(())
}

/// Declares an account step that runs on a job.
macro_rules! account_step {
    ($ty:ident, $id:literal, $label:literal, $action:literal, $params:ty, |$svc:ident, $p:ident| $call:expr) => {
        #[doc = concat!("`", $id, "`.")]
        pub struct $ty;

        impl Command for $ty {
            const ID: &'static str = $id;
            type Params = $params;
            type Output = ();

            fn metadata() -> CommandMeta {
                CommandMeta::new($label)
            }

            fn run(ctx: &mut Ctx, $p: $params) -> Result<(), CommandError> {
                let d = deps(ctx)?;
                let $svc = accounts(&d)?;
                let member = $p.member.clone();
                let failed_member = member.clone();
                // A browser sign-in opens the waiting window until its step ends
                begin(ctx, $action, &member)?;
                spawn(
                    ctx,
                    $id,
                    AccountDone::ID,
                    move || {
                        // The service answers Ok or the fixed message to show
                        let result: Result<(), String> = $call;
                        json!({ "action": $action, "member": member, "ok": result.is_ok(), "message": result.err() })
                    },
                    // A panicking flow ends as a failed step
                    json!({ "action": $action, "member": failed_member, "ok": false, "message": FAILED_MESSAGE }),
                )
            }
        }
    };
}

account_step!(
    Start,
    "upload.account.start",
    "cmd.upload.account.start",
    "start",
    MemberParams,
    |svc, p| svc.start(&p.member)
);
account_step!(
    Complete,
    "upload.account.complete",
    "cmd.upload.account.complete",
    "complete",
    CompleteParams,
    |svc, p| svc.complete(&p.member, &p.code)
);
account_step!(
    Refresh,
    "upload.account.refresh",
    "cmd.upload.account.refresh",
    "refresh",
    MemberParams,
    |svc, p| svc.refresh(&p.member)
);
account_step!(
    Connect,
    "upload.account.connect",
    "cmd.upload.account.connect",
    "connect",
    MemberParams,
    |svc, p| svc.connect(&p.member)
);

/// Stops the loopback wait of a Google flow.
pub struct Cancel;

impl Command for Cancel {
    const ID: &'static str = "upload.account.cancel";
    type Params = Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.upload.account.cancel")
    }

    fn run(ctx: &mut Ctx, _p: Value) -> Result<(), CommandError> {
        accounts(&*deps(ctx)?)?.cancel();
        // The waiting window closes with the press; the step itself ends a poll later with its "cancelled" outcome
        ctx.write::<UploadState, _>(|s| s.authorizing = None)?;
        Ok(())
    }
}

/// How an account step ended; only its job sends it.
#[derive(Deserialize, Serialize)]
pub struct AccountDoneParams {
    /// The step.
    pub action: String,
    /// The account member.
    pub member: String,
    /// Whether it worked.
    pub ok: bool,
    /// The failure message.
    #[serde(default)]
    pub message: Option<String>,
}

/// An account step ended: its outcome goes into the state and any stored token is handed to the settings feature.
pub struct AccountDone;

impl Command for AccountDone {
    const ID: &'static str = "upload.account.done";
    type Params = AccountDoneParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.upload.account.done")
    }

    fn run(ctx: &mut Ctx, p: AccountDoneParams) -> Result<(), CommandError> {
        let d = deps(ctx)?;
        // The job edited the document: hand it over like any other edit
        crate::bridge::push(ctx, &d)?;
        ctx.write::<UploadState, _>(|s| {
            // A sign-in that ended (success, failure or cancel) closes its waiting window, never another account's
            if p.action == "connect" && s.authorizing.as_deref() == Some(p.member.as_str()) {
                s.authorizing = None;
            }
            s.step_ended();
            s.done_seq += 1;
            s.account = Some(AccountOutcome {
                seq: s.done_seq,
                action: p.action,
                member: p.member,
                ok: p.ok,
                message: p.message,
            });
        })?;
        Ok(())
    }
}

/// Hands the settings a destination saved during a run (a refreshed token) to the settings feature. Only the reaction to a
/// finished task sends it: the upload job has no command context of its own to do it with.
pub struct HandOver;

impl Command for HandOver {
    const ID: &'static str = "upload.sync";
    type Params = Value;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: &[],
            reaction_safe: true,
            ..CommandMeta::new("cmd.upload.sync")
        }
    }

    fn run(ctx: &mut Ctx, _p: Value) -> Result<(), CommandError> {
        let d = deps(ctx)?;
        // Nothing waits when the run saved nothing: `push` leaves a clean document alone
        crate::bridge::push(ctx, &d)
    }
}

/// Declares a MEGA step that runs on a job.
macro_rules! mega_step {
    ($ty:ident, $id:literal, $label:literal, $action:literal, $params:ty, |$d:ident, $p:ident| $call:expr) => {
        #[doc = concat!("`", $id, "`.")]
        pub struct $ty;

        impl Command for $ty {
            const ID: &'static str = $id;
            type Params = $params;
            type Output = ();

            fn metadata() -> CommandMeta {
                CommandMeta::new($label)
            }

            fn run(ctx: &mut Ctx, $p: $params) -> Result<(), CommandError> {
                let $d = deps(ctx)?;
                spawn(
                    ctx,
                    $id,
                    MegaDone::ID,
                    move || {
                        let outcome = $call;
                        json!({
                            "action": $action,
                            "ok": outcome.ok,
                            "needsCode": outcome.needs_code,
                            "message": outcome.message,
                            "folders": outcome.items.len(),
                            "items": outcome.items.iter().map(|f| json!({"id": f.id, "name": f.name})).collect::<Vec<_>>(),
                        })
                    },
                    json!({ "action": $action, "ok": false, "needsCode": false, "message": FAILED_MESSAGE, "folders": 0, "items": [] }),
                )
            }
        }
    };
}

mega_step!(
    MegaLogin,
    "upload.mega.login",
    "cmd.upload.mega.login",
    "login",
    MegaLoginParams,
    |d, p| d.actions.login_mega(p.code.as_deref())
);
mega_step!(
    MegaList,
    "upload.mega.list",
    "cmd.upload.mega.list",
    "list",
    MegaListParams,
    |d, p| d.actions.list_mega(&p.parent_id)
);

/// How a MEGA step ended; only its job sends it.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MegaDoneParams {
    /// The step.
    pub action: String,
    /// Whether it worked.
    pub ok: bool,
    /// MEGA asked for the two-factor code.
    #[serde(default)]
    pub needs_code: bool,
    /// The failure text.
    #[serde(default)]
    pub message: Option<String>,
    /// How many folders came back.
    #[serde(default)]
    pub folders: usize,
    /// The folders (kept out of the inspected state).
    #[serde(default)]
    pub items: Vec<Value>,
}

/// A MEGA step ended: the counts go into the state, the folder list into the deps.
pub struct MegaDone;

impl Command for MegaDone {
    const ID: &'static str = "upload.mega.done";
    type Params = MegaDoneParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        meta_job("cmd.upload.mega.done")
    }

    fn run(ctx: &mut Ctx, p: MegaDoneParams) -> Result<(), CommandError> {
        let d = deps(ctx)?;
        // A listing replaces the remembered folders; a login leaves them
        if p.action == "list" {
            let folders = p
                .items
                .iter()
                .map(|i| crate::mega::Folder {
                    id: i["id"].as_str().unwrap_or_default().to_owned(),
                    name: i["name"].as_str().unwrap_or_default().to_owned(),
                })
                .collect();
            // A poisoned lock drops the list; the next listing replaces it
            if let Ok(mut slot) = d.folders.lock() {
                *slot = folders;
            }
        }
        // A login stored the session in the document
        crate::bridge::push(ctx, &d)?;
        ctx.write::<UploadState, _>(|s| {
            s.step_ended();
            s.mega = Some(MegaOutcome {
                action: p.action,
                ok: p.ok,
                needs_code: p.needs_code,
                message: p.message,
                folders: p.folders,
            });
        })?;
        Ok(())
    }
}

/// The folders of the last listing.
pub struct MegaFolders;

impl Command for MegaFolders {
    const ID: &'static str = "upload.mega.folders";
    type Params = Value;
    type Output = Value;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.upload.mega.folders")
    }

    fn run(ctx: &mut Ctx, _p: Value) -> Result<Value, CommandError> {
        let d = deps(ctx)?;
        let folders = d
            .folders
            .lock()
            .map(|f| {
                f.iter()
                    .map(|f| json!({"id": f.id, "name": f.name}))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Ok(Value::Array(folders))
    }
}

/// Forgets the MEGA session.
pub struct MegaLogout;

impl Command for MegaLogout {
    const ID: &'static str = "upload.mega.logout";
    type Params = Value;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.upload.mega.logout")
    }

    fn run(ctx: &mut Ctx, _p: Value) -> Result<bool, CommandError> {
        let d = deps(ctx)?;
        d.actions.mega_logout();
        crate::bridge::push(ctx, &d)?;
        // The remembered folders belong to the session
        if let Ok(mut slot) = d.folders.lock() {
            slot.clear();
        }
        Ok(true)
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // One registration per command; any refusal stops the install
    ins.command::<Start>()?;
    ins.command::<Complete>()?;
    ins.command::<Refresh>()?;
    ins.command::<Connect>()?;
    ins.command::<Cancel>()?;
    ins.command::<AccountDone>()?;
    ins.command::<HandOver>()?;
    ins.command::<MegaLogin>()?;
    ins.command::<MegaList>()?;
    ins.command::<MegaDone>()?;
    ins.command::<MegaFolders>()?;
    ins.command::<MegaLogout>()
}
