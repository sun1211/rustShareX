//! The shell's window contents of the image tools: they read the hub through their state, draw, and close through
//! intents. Shared by the windows and the tests through the `run_*_frame` functions.

use super::analyze_model::{AnalyzeState, Followup as AnalyzeFollowup};
use super::analyze_render::{Draw as AnalyzeDraw, show_analyze};
use super::options_model::{Followup as OptionsFollowup, OptionsState};
use super::options_render::{Draw as OptionsDraw, show_options};
use super::remover_model::{RemoverState, NOTICE_LIFE};
use super::remover_render::{Draw as RemoverDraw, show_remover};
use super::widgets::{Look, upload};
use crate::host::ImageToolsHost;
use egui::{Context, TextureHandle, Ui, ViewportCommand};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_contracts::origin::Origin;
use sx_kernel::i18n::I18n;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::theme::Theme;

/// How often a busy window looks for a finished background job.
const BUSY_POLL: Duration = Duration::from_millis(50);

/// Queues a command for the shell and asks for a frame, which is where the shell runs its intents.
fn push_run(ctx: &Context, cx: &mut WindowCx<'_>, id: &str, params: serde_json::Value) {
    cx.intents.push(Intent::Run(Request::new(id, Origin::Ui).params(params)));
    ctx.request_repaint();
}

/// A picture kept as a texture while its bytes stay the same.
#[derive(Default)]
struct Shown {
    bytes: Option<Arc<Vec<u8>>>,
    texture: Option<TextureHandle>,
}

impl Shown {
    /// Keeps the texture in step with `current`.
    fn sync(&mut self, ctx: &Context, name: &str, current: Option<&Arc<Vec<u8>>>) {
        // The same picture keeps its texture; a changed one is uploaded again
        let same = match (&self.bytes, current) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        // The same picture is already uploaded
        if same {
            return;
        }
        self.bytes = current.cloned();
        self.texture = current.and_then(|bytes| upload(ctx, name, bytes));
    }

    /// The texture.
    fn texture(&self) -> Option<&TextureHandle> {
        self.texture.as_ref()
    }
}

/// One frame of the Analyze window: takes over the session, polls the jobs, draws and applies what the user asked.
pub fn run_analyze_frame(
    ui: &mut Ui,
    state: &mut AnalyzeState,
    theme: &Theme,
    i18n: &I18n,
    texture: Option<&TextureHandle>,
) -> AnalyzeFollowup {
    state.sync();
    state.poll();
    let view = state.view(i18n);
    let draw = AnalyzeDraw {
        look: Look { theme, i18n },
        view: &view,
        texture,
    };
    let (mut prompt, mut result) = (state.prompt.clone(), state.result.clone());
    let actions = show_analyze(ui, &draw, &mut prompt, &mut result);
    // The prompt box is remembered as typed
    state.prompt = prompt;
    let mut followup = AnalyzeFollowup::Stay;
    // The last action that asks for more than staying decides the follow-up
    for action in actions {
        let next = state.apply(action);
        // Only a non-trivial follow-up replaces the previous one
        if next != AnalyzeFollowup::Stay {
            followup = next;
        }
    }
    // A running job keeps the window polling
    if state.is_busy() {
        ui.ctx().request_repaint_after(BUSY_POLL);
    }
    followup
}

/// One frame of the options window.
pub fn run_options_frame(ui: &mut Ui, state: &mut OptionsState, theme: &Theme, i18n: &I18n) -> OptionsFollowup {
    state.poll();
    let view = state.view(i18n);
    let draw = OptionsDraw {
        look: Look { theme, i18n },
        view: &view,
    };
    let mut followup = OptionsFollowup::Stay;
    // Each asked action is applied in order
    for action in show_options(ui, &draw) {
        let next = state.apply(action);
        // Only a close replaces the default
        if next != OptionsFollowup::Stay {
            followup = next;
        }
    }
    // A running job keeps the window polling
    if state.is_busy() {
        ui.ctx().request_repaint_after(BUSY_POLL);
    }
    followup
}

/// How long to wait for the next frame: quick while a job runs, slower while only a notice fades.
fn poll_delay(busy: bool) -> Duration {
    // A running job is polled quickly
    if busy { BUSY_POLL } else { NOTICE_LIFE / 8 }
}

/// One frame of the background remover window.
pub fn run_remover_frame(
    ui: &mut Ui,
    state: &mut RemoverState,
    theme: &Theme,
    i18n: &I18n,
    textures: (Option<&TextureHandle>, Option<&TextureHandle>),
) {
    state.sync();
    state.poll();
    state.expire(Instant::now());
    let view = state.view(i18n);
    let draw = RemoverDraw {
        look: Look { theme, i18n },
        view: &view,
        source: textures.0,
        result: textures.1,
    };
    // Each asked action is applied in order
    for action in show_remover(ui, &draw) {
        state.apply(action);
    }
    // A running job or a fading notice keeps the window polling
    if state.is_busy() || state.has_notice() {
        ui.ctx().request_repaint_after(poll_delay(state.is_busy()));
    }
}

/// The Analyze image window (S-TOOL-13).
pub struct AnalyzeWindow {
    state: AnalyzeState,
    shown: Shown,
}

impl AnalyzeWindow {
    /// A window over `host`.
    pub fn new(host: ImageToolsHost) -> Self {
        Self {
            state: AnalyzeState::new(host),
            shown: Shown::default(),
        }
    }
}

impl WindowContent for AnalyzeWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        ctx.send_viewport_cmd(ViewportCommand::Title(cx.i18n.tr("analyze-title")));
        // The OS close button closes the window and its options
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_image.analyze.close", json!({}));
        }
        self.state.sync();
        self.shown.sync(&ctx, "analyze-picture", self.state.picture());
        let followup = run_analyze_frame(ui, &mut self.state, cx.theme, cx.i18n, self.shown.texture());
        // The options button opens the options window
        if followup == AnalyzeFollowup::OpenOptions {
            push_run(&ctx, cx, "tools_image.analyze.options_window", json!({ "open": true }));
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.has_session())
    }
}

/// The options window of Analyze image (S-TOOL-13a).
pub struct AnalyzeOptionsWindow {
    host: ImageToolsHost,
    state: OptionsState,
}

impl AnalyzeOptionsWindow {
    /// A window over `host`.
    pub fn new(host: ImageToolsHost) -> Self {
        Self {
            state: OptionsState::new(host.clone()),
            host,
        }
    }
}

impl WindowContent for AnalyzeOptionsWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        ctx.send_viewport_cmd(ViewportCommand::Title(cx.i18n.tr("analyze-options-title")));
        let close = || json!({ "open": false });
        // The OS close button closes the options
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_image.analyze.options_window", close());
        }
        self.state.sync(true);
        // Save and Cancel close the window
        if run_options_frame(ui, &mut self.state, cx.theme, cx.i18n) == OptionsFollowup::Close {
            push_run(&ctx, cx, "tools_image.analyze.options_window", close());
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.host.hub().options_open())
    }
}

/// The background remover window (S-TOOL-09).
pub struct RemoverWindow {
    state: RemoverState,
    source: Shown,
    result: Shown,
}

impl RemoverWindow {
    /// A window over `host`.
    pub fn new(host: ImageToolsHost) -> Self {
        Self {
            state: RemoverState::new(host),
            source: Shown::default(),
            result: Shown::default(),
        }
    }
}

impl WindowContent for RemoverWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        ctx.send_viewport_cmd(ViewportCommand::Title(cx.i18n.tr("remover-title")));
        // The OS close button closes the window
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_image.remover.close", json!({}));
        }
        self.state.sync();
        self.source.sync(&ctx, "remover-source", self.state.source());
        self.result.sync(&ctx, "remover-result", self.state.result());
        let textures = (self.source.texture(), self.result.texture());
        run_remover_frame(ui, &mut self.state, cx.theme, cx.i18n, textures);
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.has_session())
    }
}
