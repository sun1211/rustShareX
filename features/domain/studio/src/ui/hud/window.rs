//! The window of the pill: where it stands, how it grows for a popover, and what its buttons run.

use super::super::Look;
use super::super::webcam_preview::{Berth, GAP, SIDE, WebcamPreview};
use super::{HudAction, render_hud};
use crate::StudioState;
use crate::camera::Camera;
use crate::hud_model::{Hud, HudInput, Row};
use egui::{Context, Pos2, Rect, Ui, Vec2, ViewportBuilder, ViewportCommand, pos2, vec2};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_kernel::{ReadView, Request};
use sx_recording_model::setup_bar::SetupCapture;
use sx_shell::intents::{Intent, Intents};
use sx_shell::windows::{WindowContent, WindowCx, is_close_requested};

/// The window before a recording and during one; the pill lies in the middle of it.
const IDLE: Vec2 = vec2(760.0, 56.0);
const RECORDING: Vec2 = vec2(430.0, 56.0);
/// What an open popover adds to the height.
const POPOVER: f32 = 300.0;
/// Room below the pill when it was never moved.
const BOTTOM: f32 = 40.0;
/// How long the pill holds still before its place is stored, in ms.
const STILL: f64 = 300.0;
/// Time between two frames of the clock.
const CLOCK: Duration = Duration::from_millis(250);

/// What the app around the Studio answers.
pub trait HudHost: Send + Sync {
    /// The recorder, the source and the devices.
    fn input(&self, view: &ReadView) -> HudInput;
    /// The recorder's part of a job's task settings.
    fn draft(&self, settings: &Value) -> SetupCapture;
    /// The stored place: the middle of the upper edge of the pill, in points.
    fn saved(&self, view: &ReadView) -> Option<Pos2>;
    /// Whether a point is on a display.
    fn is_on_display(&self, point: Pos2) -> bool;
    /// The part of the main display that windows may cover.
    fn work_area(&self) -> Option<Rect>;
    /// The answer to the question whether to throw the recording away.
    fn answer_cancel(&self, yes: bool);
    /// The system hides the clicks from the app.
    fn misses_clicks(&self) -> bool;
    /// The FFmpeg the user chose in the settings.
    fn ffmpeg(&self, view: &ReadView) -> Option<String>;
}

/// The rectangle of the window whose pill has the middle of its upper edge at `anchor`; `popover`: `Some(true)` opens
/// upwards, `Some(false)` downwards.
pub fn get_window(anchor: Pos2, size: Vec2, popover: Option<bool>) -> Rect {
    let extra = popover.map_or(0.0, |_| POPOVER);
    // Only a popover above the pill moves the upper edge of the window
    let above = popover.filter(|up| *up).map_or(0.0, |_| POPOVER);
    Rect::from_min_size(
        pos2(anchor.x - size.x / 2.0, anchor.y - above),
        vec2(size.x, size.y + extra),
    )
}

/// Tells when a place has not changed for a while.
#[derive(Debug, Default)]
pub struct Settle {
    /// The place and since when, in ms.
    last: Option<(Pos2, f64)>,
    stored: Option<Pos2>,
}

impl Settle {
    /// The place the pill was put at by the app itself, which is not worth storing.
    pub fn set(&mut self, at: Pos2) {
        self.stored = Some(at);
        self.last = None;
    }

    /// Follows the place at `now`; `Some` once per new place, when it held still.
    pub fn observe(&mut self, at: Pos2, now: f64) -> Option<Pos2> {
        // A place in whole points: a fraction is rounding, not a move
        let near = |other: Pos2| other.distance(at) < 1.0;
        // The known place needs nothing
        if self.stored.is_some_and(near) {
            self.last = None;
            return None;
        }
        // A new or still moving place starts the wait
        let Some((_, since)) = self.last.filter(|(place, _)| near(*place)) else {
            self.last = Some((at, now));
            return None;
        };
        let still = now - since >= STILL;
        // Stored once
        if still {
            self.set(at);
        }
        still.then_some(at)
    }

    /// A place waits to be stored.
    pub fn is_waiting(&self) -> bool {
        self.last.is_some()
    }
}

/// The window content.
pub struct HudWindow {
    host: Arc<dyn HudHost>,
    hud: Hud,
    /// The opening the choices belong to.
    opens: u64,
    /// The last pass drawn; one that did not grow belongs to a new window.
    pass: u64,
    anchor: Pos2,
    /// The size and the popover the window was given.
    placed: Option<(Vec2, Option<bool>)>,
    settle: Settle,
    /// The devices were asked for since the popover opened or the camera was switched on.
    asked: bool,
    /// The picture of the camera, which has a window of its own.
    preview: Arc<WebcamPreview>,
}

impl HudWindow {
    /// The window over the app.
    pub fn new(host: Arc<dyn HudHost>, preview: Arc<WebcamPreview>) -> Self {
        Self {
            host,
            hud: Hud::default(),
            opens: 0,
            pass: 0,
            anchor: Pos2::ZERO,
            placed: None,
            settle: Settle::default(),
            asked: false,
            preview,
        }
    }

    /// Starts over with the settings of the job when the pill was asked for again.
    fn follow_opens(&mut self, state: &StudioState) {
        // The same opening keeps what the user chose
        if state.hud.opens == self.opens {
            return;
        }
        self.opens = state.hud.opens;
        self.hud = Hud::new(self.host.draft(&state.hud.settings));
    }

    /// The place of a new window: the stored one, or the lower edge of the main display.
    fn follow_window(&mut self, ctx: &Context, view: &ReadView) {
        let pass = ctx.cumulative_pass_nr();
        let known = pass > self.pass && self.placed.is_some();
        self.pass = pass;
        // The same window stays where the user put it
        if known {
            return;
        }
        self.placed = None;
        let saved = self.host.saved(view).filter(|at| self.host.is_on_display(*at));
        let start = || {
            let area = self.host.work_area()?;
            Some(pos2(area.center().x, area.bottom() - BOTTOM - IDLE.y))
        };
        self.anchor = saved.or_else(start).unwrap_or(self.anchor);
        self.settle.set(self.anchor);
    }

    /// Learns where the user moved the pill, and stores it when it holds still.
    fn follow_move(&mut self, ctx: &Context, intents: &mut Intents) {
        // Before the first placing the window is where the system made it
        let Some((size, popover)) = self.placed else {
            return;
        };
        // A window system that does not tell leaves the place as it is
        let Some(outer) = ctx.input(|i| i.viewport().outer_rect) else {
            return;
        };
        let expected = get_window(Pos2::ZERO, size, popover);
        // While a new size is on its way the place is not to be trusted
        if (outer.size() - expected.size()).length() > 1.0 {
            return;
        }
        let at = pos2(outer.center().x, outer.top() - expected.top());
        self.anchor = at;
        let now = ctx.input(|i| i.time) * 1000.0;
        // Once per move
        if let Some(at) = self.settle.observe(at, now) {
            store_place("StudioHudPosition", at, intents, ctx);
        }
        // The frame that finds it still
        if self.settle.is_waiting() {
            ctx.request_repaint_after(Duration::from_millis(STILL as u64));
        }
    }

    /// Sizes the window for the row and the popover, around the pill.
    fn place(&mut self, ctx: &Context, input: &HudInput) {
        let row = self.hud.row(input);
        // The recording pill has fewer controls
        let size = if row == Row::Idle { IDLE } else { RECORDING };
        // Upwards unless the display ends there
        let popover = self
            .hud
            .popover
            .map(|_| self.host.is_on_display(self.anchor - vec2(0.0, POPOVER)));
        // Only a change needs commands
        if self.placed == Some((size, popover)) {
            return;
        }
        self.placed = Some((size, popover));
        let window = get_window(self.anchor, size, popover);
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(window.size()));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(window.min));
    }

    /// The command of Record: the recording, or first the question whether it may go without clicks.
    fn get_record(&self, state: &StudioState, view: &ReadView) -> (&'static str, Value) {
        // The recording opens the camera; one that is not shared must be free by then
        if !self.host.input(view).shares_camera {
            self.preview.camera.choose(None);
        }
        let settings = json!({ "settings": self.hud.apply(state.hud.settings.clone()) });
        // The answer starts the recording
        let id = if self.host.misses_clicks() {
            "studio.ask_clicks"
        } else {
            "recording.studio_record"
        };
        (id, settings)
    }

    /// The command of Restart; the time starts again.
    fn get_restart(&mut self) -> (&'static str, Value) {
        self.hud.restart();
        ("recording.restart", json!({}))
    }

    /// Turns a button into its command.
    fn run(&mut self, action: HudAction, state: &StudioState, cx: &mut WindowCx<'_>, ctx: &Context) {
        // One command per button; a drag and an answer do not go through the kernel
        let (id, params) = match action {
            HudAction::Pick => ("recording.studio_pick", json!({})),
            HudAction::Record => self.get_record(state, cx.view),
            HudAction::Pause => ("recording.pause", json!({})),
            HudAction::Stop => ("recording.stop", json!({})),
            HudAction::Restart => self.get_restart(),
            HudAction::Cancel => ("recording.abort", json!({})),
            HudAction::Home => ("studio.open", json!({})),
            HudAction::Hide => ("studio.hud_close", json!({})),
            HudAction::Devices(fresh) => ("recording.devices", json!({ "fresh": fresh })),
            // These three end here
            HudAction::Answer(yes) => return self.host.answer_cancel(yes),
            // A setting
            HudAction::Preview(key, value) => return ask_setting(key, value, cx.intents, ctx),
            // The window system moves the window
            HudAction::Drag => return ctx.send_viewport_cmd(ViewportCommand::StartDrag),
        };
        cx.intents.push(command(id, params));
        sx_ui_kit::repaint::for_intent(ctx);
    }

    /// Tells the preview which camera to show and where the pill is.
    fn follow_camera(&self, input: &HudInput, view: &ReadView) {
        // An open popover above the pill pushes the preview up
        let popover = self.placed.and_then(|(_, popover)| popover);
        let above = popover.filter(|up| *up).map_or(0.0, |_| POPOVER);
        self.preview.set_berth(Berth {
            look: input.preview,
            dock: self.anchor - vec2(SIDE / 2.0, above + GAP + SIDE),
        });
        self.preview
            .camera
            .choose(self.hud.camera(input).map(|input| Camera {
                input,
                ffmpeg: self.host.ffmpeg(view),
            }));
    }

    /// Whether the devices were not asked for yet since the popover opened.
    fn is_first_ask(&mut self, action: &HudAction) -> bool {
        // Only the automatic question is limited; the button always asks
        let automatic = *action == HudAction::Devices(false);
        let first = !(automatic && self.asked);
        self.asked |= automatic;
        first
    }
}

/// A command of the user.
fn command(id: &'static str, params: Value) -> Intent {
    Intent::Run(Request::new(id, Origin::Ui).params(params))
}

/// The write of one application setting.
pub(crate) fn set(path: &str, value: Value) -> Intent {
    command(
        "settings.set",
        json!({ "section": "application", "path": path, "value": value }),
    )
}

/// Asks for a setting and for the frame that shows it.
pub(crate) fn ask_setting(path: &str, value: Value, intents: &mut Intents, ctx: &Context) {
    intents.push(set(path, value));
    sx_ui_kit::repaint::for_intent(ctx);
}

/// Stores the place of a window in whole points.
pub(crate) fn store_place(path: &str, at: Pos2, intents: &mut Intents, ctx: &Context) {
    ask_setting(
        path,
        json!({ "X": at.x.round(), "Y": at.y.round() }),
        intents,
        ctx,
    );
}

/// Whether a recording of the Studio is under way.
fn is_recording(hud: &Hud, input: &HudInput) -> bool {
    hud.row(input) != Row::Idle
}

impl WindowContent for HudWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        let state = cx.view.get::<StudioState>().cloned().unwrap_or_default();
        let input = self.host.input(cx.view);
        let now = ctx.input(|i| i.time) * 1000.0;
        self.follow_opens(&state);
        self.follow_window(&ctx, cx.view);
        self.follow_move(&ctx, cx.intents);
        self.hud.observe(&input, now);
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let before = self.hud.draft.clone();
        let up = self.placed.is_none_or(|(_, popover)| popover != Some(false));
        let mut actions = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| render_hud(ui, &look, &mut self.hud, (&input, now), up))
            .inner;
        // A choice is kept for the next recording, as the recorder's own bar does
        for (key, value) in self.hud.changes(&before) {
            cx.intents
                .push(set(&format!("DefaultTaskSettings.CaptureSettings.{key}"), value));
            sx_ui_kit::repaint::for_intent(&ctx);
        }
        // The camera is shown without opening its popover
        if self.hud.draft.camera && input.devices.is_none() && !input.listing {
            actions.push(HudAction::Devices(false));
        }
        // The buttons of this frame
        for action in actions {
            // The devices are not asked for in every frame
            if self.is_first_ask(&action) {
                self.run(action, &state, cx, &ctx);
            }
        }
        self.asked &= self.hud.popover.is_some() || self.hud.draft.camera;
        self.place(&ctx, &input);
        self.follow_camera(&input, cx.view);
        // Closing the window hides the pill
        if is_close_requested(ui) {
            self.run(HudAction::Hide, &state, cx, &ctx);
        }
        // The time needs a frame four times a second
        if self.hud.row(&input) == Row::Recording {
            ctx.request_repaint_after(CLOCK);
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let open = view.get::<StudioState>().is_some_and(|state| state.hud.open);
        let shown = open || is_recording(&self.hud, &self.host.input(view));
        // The camera goes off with the pill
        if !shown {
            self.preview.camera.choose(None);
        }
        Some(shown)
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        // As the recorder's own bar: frameless and see-through around the pill
        builder
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_maximize_button(false)
            .with_minimize_button(false)
    }
}
