//! The shell's window contents of the image tools: they read the hub through their state, draw, and close through
//! intents. Shared by the windows and the tests through the `run_*_frame` functions.

use super::analyze_model::{AnalyzeState, Followup as AnalyzeFollowup};
use super::analyze_render::{Draw as AnalyzeDraw, show_analyze};
use super::options_model::{Followup as OptionsFollowup, OptionsState};
use super::options_render::{Draw as OptionsDraw, show_options};
use super::remover_model::{NOTICE_LIFE, RemoverState};
use super::remover_render::{Draw as RemoverDraw, show_remover};
use super::tool_model::{COMBINER_OPTIONS_PATH, ToolAction, ToolState};
use super::tool_render::{Draw as ToolDraw, Values as ToolValues, show_tool};
use super::widgets::{Look, upload};
use crate::host::ImageToolsHost;
use crate::tools::Tool;
use egui::{Context, TextureHandle, Ui, ViewportCommand};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sx_beautify::WatermarkType;
use sx_contracts::origin::Origin;
use sx_kernel::i18n::I18n;
use sx_kernel::{ReadView, Request};
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_image::ConverterFormat;
use sx_ui_kit::theme::Theme;

/// How often a busy window looks for a finished background job.
const BUSY_POLL: Duration = Duration::from_millis(50);

/// Queues a command for the shell and asks for a frame, which is where the shell runs its intents.
fn push_run(ctx: &Context, cx: &mut WindowCx<'_>, id: &str, params: serde_json::Value) {
    cx.intents
        .push(Intent::Run(Request::new(id, Origin::Ui).params(params)));
    sx_ui_kit::repaint::for_intent(ctx);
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
pub fn run_options_frame(
    ui: &mut Ui,
    state: &mut OptionsState,
    theme: &Theme,
    i18n: &I18n,
) -> OptionsFollowup {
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
    /// The picture's texture goes; `sync` uploads it again from the state's PNG.
    fn on_release(&mut self, _ctx: &Context) {
        self.shown = Shown::default();
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("analyze-title"));
        // The OS close button closes the window and its options
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_image.analyze.close", json!({}));
        }
        self.state.sync();
        self.shown.sync(&ctx, "analyze-picture", self.state.picture());
        let followup = run_analyze_frame(ui, &mut self.state, cx.theme, cx.i18n, self.shown.texture());
        // The options button opens the options window
        if followup == AnalyzeFollowup::OpenOptions {
            push_run(
                &ctx,
                cx,
                "tools_image.analyze.options_window",
                json!({ "open": true }),
            );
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
        send_title(&ctx, cx.i18n.tr("analyze-options-title"));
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
    /// The two textures go; `sync` uploads them again from the state's PNGs.
    fn on_release(&mut self, _ctx: &Context) {
        self.source = Shown::default();
        self.result = Shown::default();
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("remover-title"));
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

/// The option values of a tool state, as the controls show them.
fn tool_values(state: &ToolState) -> ToolValues {
    let (orientation, alignment) = state.combiner_indices();
    // The converter's format and GIF quantizer as list positions
    let format = [
        ConverterFormat::Png,
        ConverterFormat::Jpeg,
        ConverterFormat::Webp,
        ConverterFormat::Gif,
        ConverterFormat::Bmp,
    ]
    .iter()
    .position(|f| *f == state.cv.format)
    .unwrap_or(0);
    let gif = ["Default", "Bit8", "Octree", "Adaptive"]
        .iter()
        .position(|g| *g == state.cv.gif_quality)
        .unwrap_or(0);
    ToolValues {
        rs: (
            state.rs_width,
            state.rs_height,
            state.rs_mode,
            state.rs_format,
            state.rs_quality,
        ),
        th: (state.th_width, state.th_height, state.th_quality),
        cv: (
            format,
            f64::from(state.cv.quality),
            f64::from(state.cv.png_compression_level),
            state.cv.png_bit_depth_index,
            state.cv.png_filter_index,
            state.cv.bmp_bit_depth_index,
            gif,
            state.cv.jpeg_subsampling_index,
        ),
        cv_lossless: state.cv.webp_lossless,
        cb: (
            orientation,
            alignment,
            state.cb.space as f64,
            state.cb.wrap_after as f64,
        ),
        cb_fill: state.cb.auto_fill_background,
        wm: (
            usize::from(state.wm.kind == WatermarkType::Image),
            state.wm.text.clone(),
            state.wm.text_size,
            state.wm.margin,
            state.wm.opacity,
            state.wm.image_scale,
            state.wm.rotation,
        ),
        wm_image: state.wm_image.clone(),
        output: (state.folder.clone(), state.template.clone()),
        sp: (state.sp_rows, state.sp_columns),
        cp: (state.cp_slider, state.cp_mode),
        ic_sizes: state.ic_sizes.clone(),
        ic_depth: state.ic_depth,
    }
}

/// One frame of an image tool window.
pub fn run_tool_frame(
    ui: &mut Ui,
    state: &mut ToolState,
    theme: &Theme,
    i18n: &I18n,
    texture: Option<&TextureHandle>,
) {
    state.sync();
    state.poll();
    // Files dropped on the window are added to the list
    let dropped: Vec<String> = ui.ctx().input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_string_lossy().into_owned())
            .collect()
    });
    // Only act when something was dropped
    if !dropped.is_empty() {
        state.apply(ToolAction::Dropped(dropped));
    }
    let view = state.view(i18n);
    let values = tool_values(state);
    let draw = ToolDraw {
        look: Look { theme, i18n },
        view: &view,
        texture,
        values: &values,
    };
    // Each asked action is applied in order
    for action in show_tool(ui, &draw) {
        state.apply(action);
    }
    // A running job keeps the window polling
    if state.is_busy() {
        ui.ctx().request_repaint_after(BUSY_POLL);
    }
}

/// One of the eight image tool windows (S-TOOL-01..08).
pub struct ToolWindow {
    state: ToolState,
    shown: Shown,
}

impl ToolWindow {
    /// The window of `tool` over `host`.
    pub fn new(host: ImageToolsHost, tool: Tool) -> Self {
        Self {
            state: ToolState::new(host, tool),
            shown: Shown::default(),
        }
    }
}

impl WindowContent for ToolWindow {
    /// The picture's texture goes; `sync` uploads it again from the state's PNG.
    fn on_release(&mut self, _ctx: &Context) {
        self.shown = Shown::default();
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, self.state.title(cx.i18n));
        // The OS close button closes the window
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(
                &ctx,
                cx,
                "tools_image.tool.close",
                json!({ "tool": self.state.tool().id() }),
            );
        }
        // A new combiner session starts from the layout saved in the settings
        self.state.load_options(cx.view);
        self.state.sync();
        self.shown.sync(&ctx, "tool-preview", self.state.preview());
        run_tool_frame(ui, &mut self.state, cx.theme, cx.i18n, self.shown.texture());
        // A changed combiner layout is saved in the settings, where the task menu's combine reads it too
        if let Some(options) = self.state.take_options() {
            push_run(
                &ctx,
                cx,
                "settings.set",
                json!({ "section": "application", "path": COMBINER_OPTIONS_PATH, "value": options }),
            );
        }
        // A combined picture goes on to the after-capture workflow
        if let Some(path) = self.state.take_delivery() {
            push_run(&ctx, cx, "tools_image.combiner.deliver", json!({ "path": path }));
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.has_session())
    }
}

/// Sends the window title only when the OS window does not show it yet: every viewport command asks egui for another
/// frame, so a title sent on every frame would keep the window from ever going idle.
fn send_title(ctx: &egui::Context, title: String) {
    // The title the OS window had when this pass began (also right after a window was reopened)
    let shown = ctx.input(|i| i.viewport().title.clone());
    // A window that already shows the title needs no command
    if shown.as_deref() == Some(title.as_str()) {
        return;
    }
    ctx.send_viewport_cmd(ViewportCommand::Title(title));
}
