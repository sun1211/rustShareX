//! The commands of the notification feature (architect §7.1).

use crate::rules::ToastContext;
use crate::rules::{
    FailedHotkeysMessage, NotificationSound, TIP_CLICK, action_command, available_buttons, can_execute,
    failed_hotkeys_message, hotkeys_toggled_text, sound_plan,
};
use crate::settings::NotificationSettings;
use crate::state::{ClickCommand, NotificationsEnv, NotificationsState, TOAST_SIZE, Toast};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::time::Duration;
use sx_contracts::flags::ToastClickAction;
use sx_contracts::origin::Origin;
use sx_kernel::effects::Effect;
use sx_kernel::scheduler::TimerKey;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_platform::sound::Sound;

/// Origins of the timer command: only the scheduler.
const TIMER_ONLY: &[Origin] = &[Origin::Timer];
/// Longest a toast may stay (an hour), so a bad setting cannot pin a window forever.
const MAX_SECONDS: f64 = 3600.0;
/// Id of the single auto-hide timer (one toast at a time).
const HIDE_TIMER: &str = "notifications.hide";

/// A toast duration as a `Duration`: a negative or non-finite value is clamped, never a panic.
fn seconds(value: f64) -> Duration {
    // NaN and negatives become zero; huge values are capped.
    let clamped = if value.is_finite() {
        value.clamp(0.0, MAX_SECONDS)
    } else {
        0.0
    };
    Duration::from_secs_f64(clamped)
}

/// Schedules the auto-hide of `toast` (visible time plus fade).
fn schedule_hide(ctx: &mut Ctx, toast: &Toast) {
    // The window fades during the last `fade` seconds, so the toast closes after both.
    let after = seconds(toast.duration_seconds) + seconds(toast.fade_seconds);
    ctx.schedule(
        TimerKey(HIDE_TIMER.to_owned()),
        after,
        CommandRequest {
            id: "notifications.expire".into(),
            params: json!({ "id": toast.id }),
        },
    );
}

/// Builds the toast of one request from the context and the settings.
fn build_toast(id: u64, c: &ToastContext, g: &NotificationSettings, duration: f64) -> Toast {
    Toast {
        id,
        title: c.title.clone(),
        text: c.text.clone(),
        duration_seconds: duration,
        fade_seconds: g.toast_window_fade_duration,
        placement: g.toast_window_placement,
        size: TOAST_SIZE,
        // Set when the toast opens
        work_area: None,
        image_path: c.image_path.clone(),
        file_path: c.file_path.clone(),
        url: c.url.clone(),
        // Buttons whose action has nothing to act on are hidden.
        buttons: available_buttons(&g.toast_window_buttons, c),
        left_click: format!("{:?}", g.toast_window_left_click_action),
        right_click: g.toast_window_right_click_action,
        middle_click: g.toast_window_middle_click_action,
        hovered: false,
        is_image_file: c.is_image_file,
        on_click: None,
    }
}

/// Makes `toast` the one on screen: a new toast replaces the current one (single window) and restarts the timer.
fn open(ctx: &mut Ctx, mut toast: Toast, on_click: Option<ClickCommand>) -> Result<u64, CommandError> {
    // The id comes from the state so every toast is distinct.
    let id = ctx.read::<NotificationsState>()?.next_id + 1;
    toast.id = id;
    // A tip with its own command reports it as the left click.
    if on_click.is_some() {
        TIP_CLICK.clone_into(&mut toast.left_click);
    }
    toast.on_click = on_click;
    // The toast is placed on the display the cursor is on right now, as the original does when it shows the window
    toast.work_area = ctx.read::<NotificationsEnv>()?.work_area();
    // The timer key is shared, so scheduling replaces the timer of the toast that is going away.
    schedule_hide(ctx, &toast);
    ctx.write::<NotificationsState, _>(|s| {
        s.next_id = id;
        s.shown += 1;
        s.revision += 1;
        s.current_id = Some(id);
        s.current = Some(toast);
    })?;
    Ok(id)
}

/// Closes the toast on screen, if any, and drops its timer.
fn close_current(ctx: &mut Ctx) -> Result<bool, CommandError> {
    // Nothing on screen: nothing to do.
    if ctx.read::<NotificationsState>()?.current.is_none() {
        return Ok(false);
    }
    ctx.cancel_timer(TimerKey(HIDE_TIMER.to_owned()));
    ctx.write::<NotificationsState, _>(|s| {
        s.current = None;
        s.current_id = None;
        s.revision += 1;
    })?;
    Ok(true)
}

/// Starts the sound of `sound` as an effect when the settings allow it.
fn play(ctx: &mut Ctx, sound: NotificationSound, g: &NotificationSettings) -> Result<bool, CommandError> {
    let plan = sound_plan(sound, g);
    // The setting for this event is off: silent.
    if !plan.enabled {
        return Ok(false);
    }
    let player = ctx.read::<NotificationsEnv>()?.sound.clone();
    // A configured custom file replaces the built-in sound.
    let what = match plan.custom {
        Some(path) => Sound::File(path.into()),
        None => Sound::Builtin(plan.builtin.to_owned()),
    };
    ctx.effect(Effect {
        name: "notifications.play_sound",
        // A sound that cannot play (missing file) is not an error worth a completion command.
        run: Box::new(move |_env| {
            let _ = player.play(&what);
            None
        }),
        failure: None,
    });
    Ok(true)
}

/// Origins of the commands a task or tool may send.
fn meta(label: &'static str) -> CommandMeta {
    CommandMeta::new(label)
}

/// Answer of a show command.
#[derive(Serialize)]
pub struct ShowOutput {
    /// The toast was made.
    pub shown: bool,
    /// Its id.
    pub id: Option<u64>,
}

/// `notifications.show` params.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShowParams {
    /// What the toast is about.
    pub context: ToastContext,
    /// The task's notification settings.
    #[serde(default)]
    pub settings: NotificationSettings,
    /// A full-screen app is active.
    #[serde(default)]
    pub fullscreen_active: bool,
    /// Forces a duration (tips, explicit notifications) and ignores the "toasts off" setting.
    #[serde(default)]
    pub duration_override: Option<f64>,
}

/// Shows a task toast, unless a setting or a full-screen app suppresses it.
pub struct Show;

impl Command for Show {
    const ID: &'static str = "notifications.show";
    type Params = ShowParams;
    type Output = ShowOutput;

    fn metadata() -> CommandMeta {
        // The tasks feature enqueues it from its completion event.
        CommandMeta {
            reaction_safe: true,
            ..meta("cmd.notifications.show")
        }
    }

    fn run(ctx: &mut Ctx, p: ShowParams) -> Result<ShowOutput, CommandError> {
        let g = &p.settings;
        // DisableNotificationsOnFullscreen suppresses while a full-screen app is active; toasts off in the settings
        // suppress too, unless the caller forces a duration.
        let suppressed = (g.disable_notifications_on_fullscreen && p.fullscreen_active)
            || (!g.show_toast_notification_after_task_completed && p.duration_override.is_none());
        // Suppression is decided above.
        if suppressed {
            // Counted, never shown.
            ctx.write::<NotificationsState, _>(|s| s.suppressed += 1)?;
            // Nothing was shown.
            return Ok(ShowOutput {
                shown: false,
                id: None,
            });
        }
        let duration = p.duration_override.unwrap_or(g.toast_window_duration);
        let toast = build_toast(0, &p.context, g, duration);
        let id = open(ctx, toast, None)?;
        Ok(ShowOutput {
            shown: true,
            id: Some(id),
        })
    }
}

/// `notifications.show_tip` params.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TipParams {
    /// Body text.
    pub text: String,
    /// Title; "ShareX" when absent.
    #[serde(default)]
    pub title: Option<String>,
    /// URL the tip links to.
    #[serde(default)]
    pub url: Option<String>,
    /// File the tip links to.
    #[serde(default)]
    pub file_path: Option<String>,
    /// Command the left click runs.
    #[serde(default)]
    pub on_click: Option<ClickCommand>,
    /// The default task settings (placement, duration, buttons).
    #[serde(default)]
    pub settings: NotificationSettings,
}

/// Shows an informational tip (flow 07 §7): a toast without a task.
pub struct ShowTip;

impl Command for ShowTip {
    const ID: &'static str = "notifications.show_tip";
    type Params = TipParams;
    type Output = ShowOutput;

    fn metadata() -> CommandMeta {
        meta("cmd.notifications.show_tip")
    }

    fn run(ctx: &mut Ctx, p: TipParams) -> Result<ShowOutput, CommandError> {
        // A tip has no image and no task; its buttons are limited to what the url/file allows.
        let context = ToastContext {
            title: p.title.unwrap_or_else(|| "ShareX".to_owned()),
            text: p.text,
            url: p.url,
            file_path: p.file_path,
            is_image_file: false,
            image_path: None,
        };
        let toast = build_toast(0, &context, &p.settings, p.settings.toast_window_duration);
        let id = open(ctx, toast, p.on_click)?;
        Ok(ShowOutput {
            shown: true,
            id: Some(id),
        })
    }
}

/// `notifications.click` params.
#[derive(Serialize, Deserialize)]
pub struct ClickParams {
    /// The toast the click happened on.
    pub id: u64,
    /// The action name: a `ToastClickAction` or `ShareX.TipClick`.
    pub action: String,
}

/// Answer of a click.
#[derive(Serialize)]
pub struct ClickOutput {
    /// An action ran.
    pub executed: bool,
}

/// Runs the action of a click or button press on the toast (flow 16 §1).
pub struct Click;

impl Command for Click {
    const ID: &'static str = "notifications.click";
    type Params = ClickParams;
    type Output = ClickOutput;

    fn metadata() -> CommandMeta {
        meta("cmd.notifications.click")
    }

    fn run(ctx: &mut Ctx, p: ClickParams) -> Result<ClickOutput, CommandError> {
        let none = Ok(ClickOutput { executed: false });
        // A click on a toast that is gone (replaced or expired) does nothing.
        let Some(toast) = ctx
            .read::<NotificationsState>()?
            .current
            .clone()
            .filter(|t| t.id == p.id)
        else {
            // A stale or unknown toast does nothing.
            return none;
        };
        // A tip's own click closes it, then runs the command the caller attached.
        if p.action == TIP_CLICK {
            // Only a tip that carries a command can report it.
            let Some(command) = toast.on_click else {
                return none;
            };
            close_current(ctx)?;
            ctx.enqueue(CommandRequest {
                id: command.id.into(),
                params: command.params,
            });
            ctx.write::<NotificationsState, _>(|s| {
                s.executed += 1;
                s.last_action = Some(TIP_CLICK.to_owned());
            })?;
            // A tip click is always handled.
            return Ok(ClickOutput { executed: true });
        }
        // Any other name must be one of the twelve actions.
        let Ok(action) = serde_json::from_value::<ToastClickAction>(json!(p.action)) else {
            return none;
        };
        let context = ToastContext {
            url: toast.url.clone(),
            file_path: toast.file_path.clone(),
            is_image_file: toast.is_image_file,
            ..ToastContext::default()
        };
        // An unavailable action does nothing.
        if !can_execute(action, &context) {
            return none;
        }
        // Closing is this feature's own job; every other action is a command of the feature that owns it.
        match action_command(action) {
            None => {
                close_current(ctx)?;
            }
            Some(command) => ctx.enqueue(CommandRequest {
                id: command.into(),
                params: json!({ "filePath": toast.file_path, "url": toast.url }),
            }),
        }
        ctx.write::<NotificationsState, _>(|s| {
            s.executed += 1;
            s.last_action = Some(p.action);
        })?;
        Ok(ClickOutput { executed: true })
    }
}

/// `notifications.close` params.
#[derive(Serialize, Deserialize, Default)]
pub struct CloseParams {
    /// Close only this toast (a window closing itself); absent closes whatever is on screen.
    #[serde(default)]
    pub id: Option<u64>,
}

/// Closes the toast.
pub struct Close;

impl Command for Close {
    const ID: &'static str = "notifications.close";
    type Params = CloseParams;
    type Output = bool;

    fn metadata() -> CommandMeta {
        meta("cmd.notifications.close")
    }

    fn run(ctx: &mut Ctx, p: CloseParams) -> Result<bool, CommandError> {
        // A close for a toast that was already replaced must not close the new one.
        if let Some(id) = p.id
            && ctx.read::<NotificationsState>()?.current_id != Some(id)
        {
            // A different toast is showing now; leave it alone.
            return Ok(false);
        }
        close_current(ctx)
    }
}

/// `notifications.close_active` params.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloseActiveParams {
    /// `ToastWindowAutoHide` of the starting capture or recording.
    pub auto_hide: bool,
}

/// A capture or recording starts: close the toast still on screen when `ToastWindowAutoHide`.
pub struct CloseActive;

impl Command for CloseActive {
    const ID: &'static str = "notifications.close_active";
    type Params = CloseActiveParams;
    type Output = bool;

    fn metadata() -> CommandMeta {
        meta("cmd.notifications.close_active")
    }

    fn run(ctx: &mut Ctx, p: CloseActiveParams) -> Result<bool, CommandError> {
        // The setting is off: the toast stays.
        if !p.auto_hide {
            return Ok(false);
        }
        close_current(ctx)
    }
}

/// `notifications.expire` params.
#[derive(Serialize, Deserialize)]
pub struct ExpireParams {
    /// The toast whose timer fired.
    pub id: u64,
}

/// The auto-hide timer fired (scheduler only).
pub struct Expire;

impl Command for Expire {
    const ID: &'static str = "notifications.expire";
    type Params = ExpireParams;
    type Output = bool;

    fn metadata() -> CommandMeta {
        CommandMeta {
            origins: TIMER_ONLY,
            ..CommandMeta::new("cmd.notifications.expire")
        }
    }

    fn run(ctx: &mut Ctx, p: ExpireParams) -> Result<bool, CommandError> {
        // A timer of a toast that was replaced is stale.
        if ctx.read::<NotificationsState>()?.current_id != Some(p.id) {
            return Ok(false);
        }
        close_current(ctx)
    }
}

/// `notifications.hover` params.
#[derive(Serialize, Deserialize)]
pub struct HoverParams {
    /// The toast.
    pub id: u64,
    /// The pointer entered (true) or left (false).
    pub hovered: bool,
}

/// Hover pauses the countdown; leaving restarts it (`NotificationWindow` mouse enter/leave).
pub struct Hover;

impl Command for Hover {
    const ID: &'static str = "notifications.hover";
    type Params = HoverParams;
    type Output = bool;

    fn metadata() -> CommandMeta {
        meta("cmd.notifications.hover")
    }

    fn run(ctx: &mut Ctx, p: HoverParams) -> Result<bool, CommandError> {
        // Only the toast on screen reacts.
        let Some(toast) = ctx
            .read::<NotificationsState>()?
            .current
            .clone()
            .filter(|t| t.id == p.id)
        else {
            // A stale or unknown toast: nothing to pause.
            return Ok(false);
        };
        // Entering cancels the countdown; leaving starts it again from the full duration.
        if p.hovered {
            ctx.cancel_timer(TimerKey(HIDE_TIMER.to_owned()));
        } else {
            schedule_hide(ctx, &toast);
        }
        ctx.write::<NotificationsState, _>(|s| {
            // The window shows buttons while hovered.
            if let Some(t) = s.current.as_mut() {
                t.hovered = p.hovered;
            }
            s.revision += 1;
        })?;
        Ok(true)
    }
}

/// `notifications.play_sound` params.
#[derive(Serialize, Deserialize)]
pub struct SoundParams {
    /// Which sound.
    pub sound: NotificationSound,
    /// The task's notification settings.
    #[serde(default)]
    pub settings: NotificationSettings,
}

/// Plays one of the four sounds when its setting is on.
pub struct PlaySound;

impl Command for PlaySound {
    const ID: &'static str = "notifications.play_sound";
    type Params = SoundParams;
    type Output = bool;

    fn metadata() -> CommandMeta {
        // The tasks feature enqueues it from its completion event.
        CommandMeta {
            reaction_safe: true,
            ..meta("cmd.notifications.play_sound")
        }
    }

    fn run(ctx: &mut Ctx, p: SoundParams) -> Result<bool, CommandError> {
        play(ctx, p.sound, &p.settings)
    }
}

/// `notifications.hotkeys_toggled` params.
#[derive(Serialize, Deserialize)]
pub struct ToggledParams {
    /// Hotkeys are now disabled.
    pub disabled: bool,
    /// The triggering workflow's settings; absent means the default task settings (tray toggle).
    #[serde(default)]
    pub settings: Option<NotificationSettings>,
}

/// The hotkey toggle's sound and tip (`TaskHelpers.ToggleHotkeys`, FS-03-07).
pub struct HotkeysToggled;

impl Command for HotkeysToggled {
    const ID: &'static str = "notifications.hotkeys_toggled";
    type Params = ToggledParams;
    type Output = ShowOutput;

    fn metadata() -> CommandMeta {
        CommandMeta {
            reaction_safe: true,
            ..CommandMeta::new("cmd.notifications.hotkeys_toggled")
        }
    }

    fn run(ctx: &mut Ctx, p: ToggledParams) -> Result<ShowOutput, CommandError> {
        // No workflow settings: the defaults apply, as for the tray toggle.
        let g = p.settings.unwrap_or_default();
        // 1. The sound follows the action-completed sound settings.
        play(ctx, NotificationSound::ActionCompleted, &g)?;
        // 2. The tip only when the task settings show toasts after a task.
        if !g.show_toast_notification_after_task_completed {
            return Ok(ShowOutput {
                shown: false,
                id: None,
            });
        }
        let context = ToastContext {
            title: "ShareX".to_owned(),
            text: hotkeys_toggled_text(p.disabled).to_owned(),
            ..ToastContext::default()
        };
        let toast = build_toast(0, &context, &g, g.toast_window_duration);
        let id = open(ctx, toast, None)?;
        Ok(ShowOutput {
            shown: true,
            id: Some(id),
        })
    }
}

/// `notifications.failed_hotkeys` params.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailedParams {
    /// One "[Ctrl + PrtSc] Region capture" label per failed hotkey.
    pub labels: Vec<String>,
    /// Windows 11 holds Print Screen for the Snipping Tool.
    #[serde(default)]
    pub snipping_tool_hint: bool,
    /// Running on macOS.
    #[serde(default)]
    pub macos_hint: bool,
}

/// Builds the warning the shell shows after start-up registration (`HotkeyManager.ShowFailedHotkeys`).
pub struct FailedHotkeys;

impl Command for FailedHotkeys {
    const ID: &'static str = "notifications.failed_hotkeys";
    type Params = FailedParams;
    type Output = FailedHotkeysMessage;

    fn metadata() -> CommandMeta {
        meta("cmd.notifications.failed_hotkeys")
    }

    fn run(_ctx: &mut Ctx, p: FailedParams) -> Result<FailedHotkeysMessage, CommandError> {
        // Nothing failed: no warning to build.
        if p.labels.is_empty() {
            return Err(CommandError::InvalidParams("labels must not be empty".to_owned()));
        }
        Ok(failed_hotkeys_message(
            &p.labels,
            p.snipping_tool_hint,
            p.macos_hint,
        ))
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Showing and the toast's own interactions, then the sounds and the hotkey notices.
    ins.command::<Show>()?;
    ins.command::<ShowTip>()?;
    ins.command::<Click>()?;
    ins.command::<Close>()?;
    ins.command::<CloseActive>()?;
    ins.command::<Expire>()?;
    ins.command::<Hover>()?;
    ins.command::<PlaySound>()?;
    ins.command::<HotkeysToggled>()?;
    ins.command::<FailedHotkeys>()?;
    Ok(())
}
