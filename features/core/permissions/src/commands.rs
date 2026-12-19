//! The commands of the permissions feature (architect §7.1).
//! Ported from: `$TS packages/core/src/services/permission-service.ts` (`refresh`, `openSettings`, `requestMissing`,
//! `openMissingSettings`, `shouldShowOnboarding`).

use crate::rules::{
    ChecklistStatus, FfmpegInfo, Inputs, PermissionName, Reading, applicable, build_checklist,
    should_show_onboarding,
};
use crate::state::{PermissionsEnv, PermissionsState, STARTUP_PERMISSIONS};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sx_contracts::os::Os;
use sx_kernel::effects::Effect;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};

/// Reads every applicable permission; an inspector error is "unknown".
fn read_all(env: &PermissionsEnv, os: Os) -> Vec<(PermissionName, Reading)> {
    let mut readings = Vec::new();
    // One reading per permission that exists on this OS.
    for name in applicable(os) {
        // The inspector's answer decides; an error becomes unknown.
        let reading = match env.inspector.status(name.kind()) {
            Ok(status) => Reading::of(status),
            // The OS could not tell: shown as a warning, never as granted.
            Err(_) => Reading::Unknown,
        };
        readings.push((*name, reading));
    }
    readings
}

/// The completion that carries fresh readings, and the FFmpeg lookup when the composition has one and `lookup_ffmpeg` is set,
/// back to the state.
fn refreshed(env: &PermissionsEnv, os: Os, lookup_ffmpeg: bool) -> CommandRequest {
    // The lookup is asked at every read, so an FFmpeg installed meanwhile shows on the next refresh; the start-up read leaves it
    // out, because looking FFmpeg up runs `ffmpeg -version` (plan v6 card S1)
    let ffmpeg = env
        .ffmpeg
        .as_ref()
        .filter(|_| lookup_ffmpeg)
        .map(|lookup| lookup());
    CommandRequest {
        id: Refreshed::ID.into(),
        params: json!({ "readings": read_all(env, os), "ffmpeg": ffmpeg }),
    }
}

/// True while the user must still decide about a permission.
fn undecided(reading: Reading) -> bool {
    matches!(reading, Reading::Denied | Reading::NotDetermined)
}

/// Asks for `name` and opens its pane; a failure of either never stops the other (best effort, like the `$TS` service).
fn request_then_open(env: &PermissionsEnv, name: PermissionName) {
    // The request comes first so the OS lists the app in the pane.
    let _ = env.inspector.request(name.kind());
    // The pane opens even when the request failed.
    let _ = env.launcher.open_url(name.pane_url());
}

/// Plain `Os`-only params.
#[derive(Serialize, Deserialize)]
pub struct OsParams {
    /// The OS the app runs on.
    pub os: Os,
}

/// `permissions.refresh` params.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshParams {
    /// The OS the app runs on.
    pub os: Os,
    /// What the checklist needs besides the OS readings.
    #[serde(default)]
    pub inputs: Inputs,
    /// The onboarding marker from the settings, when known.
    #[serde(default)]
    pub onboarding_done: Option<bool>,
    /// Whether to look FFmpeg up too. The start-up read says no, so no child process runs before the tray is ready; the first
    /// refresh of a window (it re-reads when it gains the focus) asks, and the FFmpeg row appears then.
    #[serde(default = "lookup_by_default")]
    pub lookup_ffmpeg: bool,
}

/// A refresh looks FFmpeg up unless it says otherwise.
fn lookup_by_default() -> bool {
    true
}

/// Reads the permissions and rebuilds the checklist.
pub struct Refresh;

impl Command for Refresh {
    const ID: &'static str = "permissions.refresh";
    type Params = RefreshParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.permissions.refresh")
    }

    fn run(ctx: &mut Ctx, p: RefreshParams) -> Result<(), CommandError> {
        let env = ctx.read::<PermissionsEnv>()?.clone();
        let os = p.os;
        let lookup_ffmpeg = p.lookup_ffmpeg;
        // The inputs and the marker are kept so a later re-read rebuilds the same checklist.
        ctx.write::<PermissionsState, _>(|s| {
            s.os = os;
            s.inputs = p.inputs;
            // An absent marker keeps the stored one.
            if let Some(done) = p.onboarding_done {
                s.onboarding_done = done;
            }
        })?;
        // The OS call runs off the command; its answer comes back as `permissions.refreshed`.
        ctx.effect(Effect {
            name: "permissions.read",
            run: Box::new(move |_env| Some(refreshed(&env, os, lookup_ffmpeg))),
            failure: None,
        });
        Ok(())
    }
}

/// `permissions.refreshed` params.
#[derive(Serialize, Deserialize)]
pub struct RefreshedParams {
    /// What the inspector said.
    pub readings: Vec<(PermissionName, Reading)>,
    /// What the FFmpeg lookup said; absent when the composition has none.
    #[serde(default)]
    pub ffmpeg: Option<FfmpegInfo>,
}

/// Builds the checklist from the readings (completion of the OS reads).
pub struct Refreshed;

impl Command for Refreshed {
    const ID: &'static str = "permissions.refreshed";
    type Params = RefreshedParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.permissions.refreshed")
    }

    fn run(ctx: &mut Ctx, p: RefreshedParams) -> Result<(), CommandError> {
        ctx.write::<PermissionsState, _>(|s| {
            // A lookup answer replaces the FFmpeg input; without one the input of the refresh request stays
            if p.ffmpeg.is_some() {
                s.inputs.ffmpeg = p.ffmpeg;
            }
            s.items = build_checklist(s.os, &p.readings, &s.inputs);
            s.show_onboarding = should_show_onboarding(&s.items, s.onboarding_done);
            s.revision += 1;
        })
    }
}

/// `permissions.open_settings` params.
#[derive(Serialize, Deserialize)]
pub struct OpenSettingsParams {
    /// Which permission's page.
    pub permission: PermissionName,
}

/// Asks for the permission, opens its OS page and re-reads.
pub struct OpenSettings;

impl Command for OpenSettings {
    const ID: &'static str = "permissions.open_settings";
    type Params = OpenSettingsParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.permissions.open_settings")
    }

    fn run(ctx: &mut Ctx, p: OpenSettingsParams) -> Result<(), CommandError> {
        let env = ctx.read::<PermissionsEnv>()?.clone();
        let os = ctx.read::<PermissionsState>()?.os;
        // Only macOS has the pages; elsewhere the button does nothing.
        if !applicable(os).contains(&p.permission) {
            return Ok(());
        }
        ctx.effect(Effect {
            name: "permissions.open_settings",
            run: Box::new(move |_env| {
                request_then_open(&env, p.permission);
                // The user may have answered the prompt: show the new state.
                Some(refreshed(&env, os, true))
            }),
            failure: None,
        });
        Ok(())
    }
}

/// Asks for the permissions capture needs when they are not decided yet (start-up, macOS only).
pub struct RequestMissing;

impl Command for RequestMissing {
    const ID: &'static str = "permissions.request_missing";
    type Params = OsParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.permissions.request_missing")
    }

    fn run(ctx: &mut Ctx, p: OsParams) -> Result<(), CommandError> {
        let env = ctx.read::<PermissionsEnv>()?.clone();
        // Other OSes have nothing to request.
        if p.os != Os::Macos {
            return Ok(());
        }
        let os = p.os;
        ctx.effect(Effect {
            name: "permissions.request_missing",
            run: Box::new(move |_env| {
                // Only the two start-up permissions, and only while undecided (a granted one never prompts).
                for name in STARTUP_PERMISSIONS {
                    // An unreadable status is not asked about.
                    if let Ok(status) = env.inspector.status(name.kind())
                        && undecided(Reading::of(status))
                    {
                        let _ = env.inspector.request(name.kind());
                    }
                }
                Some(refreshed(&env, os, true))
            }),
            failure: None,
        });
        Ok(())
    }
}

/// `permissions.open_missing_settings` params.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenMissingParams {
    /// The OS the app runs on.
    pub os: Os,
    /// The setting `openSettingsAtStart`.
    #[serde(default)]
    pub open_settings_at_start: bool,
}

/// Opens the screen-recording page at start-up when the setting asks for it and the permission is missing.
pub struct OpenMissingSettings;

impl Command for OpenMissingSettings {
    const ID: &'static str = "permissions.open_missing_settings";
    type Params = OpenMissingParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.permissions.open_missing_settings")
    }

    fn run(ctx: &mut Ctx, p: OpenMissingParams) -> Result<(), CommandError> {
        let env = ctx.read::<PermissionsEnv>()?.clone();
        // Off by default, and only macOS has the page.
        if !p.open_settings_at_start || p.os != Os::Macos {
            return Ok(());
        }
        ctx.effect(Effect {
            name: "permissions.open_missing_settings",
            run: Box::new(move |_env| {
                // Granted or unreadable means nothing to open; a failure never fails the start.
                let missing = env
                    .inspector
                    .status(PermissionName::ScreenRecording.kind())
                    .is_ok_and(|s| undecided(Reading::of(s)));
                // Open only when the user still has to decide.
                if missing {
                    request_then_open(&env, PermissionName::ScreenRecording);
                }
                None
            }),
            failure: None,
        });
        Ok(())
    }
}

/// `permissions.mark_onboarding_done` params.
#[derive(Serialize, Deserialize, Default)]
pub struct NoParams {}

/// The user continued or skipped onboarding: it will not reopen for warnings (a missing permission still reopens it).
pub struct MarkOnboardingDone;

impl Command for MarkOnboardingDone {
    const ID: &'static str = "permissions.mark_onboarding_done";
    type Params = NoParams;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.permissions.mark_onboarding_done")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<bool, CommandError> {
        ctx.write::<PermissionsState, _>(|s| {
            s.onboarding_done = true;
            s.show_onboarding = should_show_onboarding(&s.items, true);
            s.revision += 1;
            // The caller persists the marker in the settings; this says whether the window still stays open.
            s.show_onboarding
        })
    }
}

/// Registers the commands.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // The checklist reads and the actions the onboarding window offers.
    ins.command::<Refresh>()?;
    ins.command::<Refreshed>()?;
    ins.command::<OpenSettings>()?;
    ins.command::<RequestMissing>()?;
    ins.command::<OpenMissingSettings>()?;
    ins.command::<MarkOnboardingDone>()?;
    Ok(())
}

/// A row with a missing status exists.
pub fn any_missing(state: &PermissionsState) -> bool {
    state.items.iter().any(|i| i.status == ChecklistStatus::Missing)
}
