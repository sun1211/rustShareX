//! The shell's window contents of the system tools (borderless, inspect, clipboard viewer, monitor test, network
//! monitor): they read their service through a state, draw, and ask for changes through commands. Shared by the
//! windows and the tests through the `run_*_frame` functions.

use super::borderless_model::BorderlessState;
use super::borderless_render::{Draw as BorderlessDraw, show_borderless};
use super::clipboard_model::{Body, ClipboardState};
use super::clipboard_render::{Draw as ClipboardDraw, show_clipboard};
use super::inspect_model::InspectState;
use super::inspect_render::{Draw as InspectDraw, show_inspect};
use super::monitor_test_model::{IDLE, MonitorTestAction, MonitorTestModel};
use super::monitor_test_render::{Draw as MonitorDraw, show_monitor_test};
use super::network_model::NetworkState;
use super::network_render::{Draw as NetworkDraw, show_network};
use super::widgets::{Call, Look};
use super::window::push_run;
use crate::host::ScreenToolsHost;
use egui::{Context, TextureHandle, Ui, ViewportBuilder, ViewportCommand};
use serde_json::json;
use std::time::{Duration, Instant};
use sx_kernel::ReadView;
use sx_shell::windows::{WindowContent, WindowCx};

/// How often a running pick or a running check is looked at.
const POLL: Duration = Duration::from_millis(100);

/// Queues a command call for the shell.
fn push_call(ctx: &Context, cx: &mut WindowCx<'_>, call: Call) {
    push_run(ctx, cx, call.id, call.params);
}

/// Queues every call.
fn push_calls(ctx: &Context, cx: &mut WindowCx<'_>, calls: Vec<Call>) {
    // One command per call, in order
    for call in calls {
        push_call(ctx, cx, call);
    }
}

/// One frame of the borderless window: takes over a new session, draws and applies the actions.
pub fn run_borderless_frame(ui: &mut Ui, state: &mut BorderlessState, look: &Look<'_>) -> Vec<Call> {
    // Take over a session the tool was opened with since the last frame
    state.sync();
    let view = state.view();
    let draw = BorderlessDraw {
        look: Look {
            theme: look.theme,
            i18n: look.i18n,
        },
        view: &view,
    };
    let actions = show_borderless(ui, &draw);
    actions.into_iter().filter_map(|a| state.apply(a)).collect()
}

/// The borderless window tool (S-TOOL-22).
pub struct BorderlessWindow {
    state: BorderlessState,
}

impl BorderlessWindow {
    /// A window over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            state: BorderlessState::new(host),
        }
    }
}

impl WindowContent for BorderlessWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("bw-window-title"));
        // The OS close button closes the tool
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_screen.borderless.close", json!({}));
        }
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let calls = run_borderless_frame(ui, &mut self.state, &look);
        push_calls(&ctx, cx, calls);
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.is_open())
    }
}

/// One frame of the inspect window: reads again when the hub moved, draws and applies the actions.
pub fn run_inspect_frame(ui: &mut Ui, state: &mut InspectState, look: &Look<'_>) -> Vec<Call> {
    state.sync();
    let view = state.view();
    let draw = InspectDraw {
        look: Look {
            theme: look.theme,
            i18n: look.i18n,
        },
        view: &view,
    };
    let actions = show_inspect(ui, &draw);
    // A waiting pick keeps the window polling
    if state.is_picking() {
        ui.ctx().request_repaint_after(POLL);
    }
    actions.into_iter().filter_map(|a| state.apply(a)).collect()
}

/// The inspect window tool (S-TOOL-23).
pub struct InspectWindow {
    state: InspectState,
}

impl InspectWindow {
    /// A window over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            state: InspectState::new(host),
        }
    }
}

impl WindowContent for InspectWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("iw-window-title"));
        // The OS close button closes the tool
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_screen.inspect.close", json!({}));
        }
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let calls = run_inspect_frame(ui, &mut self.state, &look);
        push_calls(&ctx, cx, calls);
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.is_open())
    }
}

/// The picture of the clipboard as a texture, kept while the read stays the same.
#[derive(Default)]
pub struct Preview {
    cached: Option<(u64, Option<TextureHandle>)>,
}

impl Preview {
    /// The texture of the body's picture; `None` for any other body or an undecodable picture.
    pub fn texture(&mut self, ctx: &Context, body: &Body) -> Option<&TextureHandle> {
        // Only a picture has a texture
        let Body::Image { bytes, generation } = body else {
            self.cached = None;
            return None;
        };
        // A new read decodes again
        if self.cached.as_ref().map(|c| c.0) != Some(*generation) {
            self.cached = Some((*generation, get_preview_texture(ctx, bytes)));
        }
        self.cached.as_ref().and_then(|c| c.1.as_ref())
    }
}

/// Decodes the clipboard picture into a texture; `None` when the bytes are not a readable image.
fn get_preview_texture(ctx: &Context, bytes: &[u8]) -> Option<TextureHandle> {
    // Straight alpha in, so the preview shows the picture the way it was copied
    let image = sx_codecs::decode_image(bytes, true).ok()?;
    let size = [image.width() as usize, image.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, image.data());
    Some(ctx.load_texture("clipboard-preview", color, egui::TextureOptions::LINEAR))
}

/// One frame of the clipboard viewer: reads again when needed, draws and applies the actions.
pub fn run_clipboard_frame(
    ui: &mut Ui,
    state: &mut ClipboardState,
    preview: &mut Preview,
    look: &Look<'_>,
) -> Vec<Call> {
    // Read the clipboard again when the service says it changed
    state.sync();
    let view = state.view();
    // Cloned (a cheap handle) so the preview cache is not borrowed while the window draws
    let texture = preview.texture(ui.ctx(), &view.body).cloned();
    let draw = ClipboardDraw {
        look: Look {
            theme: look.theme,
            i18n: look.i18n,
        },
        view: &view,
        texture: texture.as_ref(),
    };
    let actions = show_clipboard(ui, &draw);
    actions.into_iter().filter_map(|a| state.apply(a)).collect()
}

/// The clipboard viewer (S-TOOL-26).
pub struct ClipboardViewerWindow {
    state: ClipboardState,
    preview: Preview,
}

impl ClipboardViewerWindow {
    /// A window over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            state: ClipboardState::new(host),
            preview: Preview::default(),
        }
    }
}

impl WindowContent for ClipboardViewerWindow {
    /// The clipboard picture's texture goes; `texture` decodes the body again.
    fn on_release(&mut self, _ctx: &Context) {
        self.preview = Preview::default();
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("cv-window-title"));
        // The OS close button closes the tool
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_screen.clipboard_viewer.close", json!({}));
        }
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let calls = run_clipboard_frame(ui, &mut self.state, &mut self.preview, &look);
        push_calls(&ctx, cx, calls);
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.is_open())
    }
}

/// One frame of the monitor test: time moves on, the pattern and the panel are drawn, the actions applied.
/// Returns whether the window should close.
pub fn run_monitor_test_frame(
    ui: &mut Ui,
    model: &mut MonitorTestModel,
    look: &Look<'_>,
    now: Instant,
) -> bool {
    let (moved, seconds) = ui.input(|i| (i.pointer.delta() != egui::Vec2::ZERO, f64::from(i.stable_dt)));
    model.tick(now, moved, seconds);
    let draw = MonitorDraw {
        look: Look {
            theme: look.theme,
            i18n: look.i18n,
        },
        state: model.state(),
        offset: model.offset(),
    };
    // Esc is asked about first
    let actions = show_monitor_test(ui, &draw);
    let actions = sx_shell::escape::ask_before_escape(
        ui.ctx(),
        look.theme,
        look.i18n,
        actions,
        MonitorTestAction::Close,
    );
    // Each action changes the test
    for action in actions {
        model.apply(action);
    }
    // Motion animates every frame; the panel's idle timer needs one frame when it is due
    if model.state().mode == sx_tools_data::monitor_test::MonitorTestMode::Motion {
        sx_ui_kit::repaint::animate(ui.ctx(), sx_ui_kit::repaint::MOTION_PERIOD);
    } else if model.state().controls_visible {
        ui.ctx().request_repaint_after(IDLE);
    }
    model.take_close()
}

/// The monitor test (S-TOOL-27).
pub struct MonitorTestWindow {
    host: ScreenToolsHost,
    model: MonitorTestModel,
    session: u64,
}

impl MonitorTestWindow {
    /// A window over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            host,
            model: MonitorTestModel::new(Instant::now()),
            session: 0,
        }
    }

    /// Starts a fresh test when the tool was opened again.
    fn sync(&mut self) {
        let session = self
            .host
            .system()
            .map_or(0, |s| s.hub.session(crate::system::hub::SystemTool::MonitorTest));
        // A new session starts over with the defaults
        if session != self.session {
            self.session = session;
            self.model.reset(Instant::now());
        }
    }
}

impl WindowContent for MonitorTestWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("mt-window-title"));
        // The OS close button closes the tool
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_screen.monitor_test.close", json!({}));
        }
        self.sync();
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        // Esc and the close button close the tool
        if run_monitor_test_frame(ui, &mut self.model, &look, Instant::now()) {
            push_run(&ctx, cx, "tools_screen.monitor_test.close", json!({}));
        }
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(
            self.host
                .system()
                .is_some_and(|s| s.hub.is_open(crate::system::hub::SystemTool::MonitorTest)),
        )
    }

    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        builder
    }
}

/// One frame of the network monitor: draws the service's view and returns the commands to run.
pub fn run_network_frame(ui: &mut Ui, state: &NetworkState, look: &Look<'_>) -> Vec<Call> {
    // Nothing is drawn without the system tools
    let Some(view) = state.view() else {
        return Vec::new();
    };
    let draw = NetworkDraw {
        look: Look {
            theme: look.theme,
            i18n: look.i18n,
        },
        view: &view,
    };
    let actions = show_network(ui, &draw);
    // Checks arrive from a worker and wake the UI themselves; while it monitors, look again every second so the chart and the
    // clock move, and when it does not, ask for nothing (plan v6 card R-01, RC3)
    if view.monitoring {
        ui.ctx().request_repaint_after(Duration::from_secs(1));
    }
    actions.into_iter().filter_map(|a| state.apply(a)).collect()
}

/// The network monitor (S-TOOL-28).
pub struct NetworkMonitorWindow {
    state: NetworkState,
}

impl NetworkMonitorWindow {
    /// A window over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self {
            state: NetworkState::new(host),
        }
    }
}

impl WindowContent for NetworkMonitorWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let ctx = ui.ctx().clone();
        send_title(&ctx, cx.i18n.tr("nm-window-title"));
        // The OS close button closes the tool and stops its checks
        if ctx.input(|i| i.viewport().close_requested()) {
            return push_run(&ctx, cx, "tools_screen.network_monitor.close", json!({}));
        }
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let calls = run_network_frame(ui, &self.state, &look);
        push_calls(&ctx, cx, calls);
    }

    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        Some(self.state.is_open())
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
