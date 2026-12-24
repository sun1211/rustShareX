//! The window (S-STU-10): the header, the icon rail with its inspector, the preview and the transport; or Home.

use super::preview::{PreviewTexture, render_preview};
use super::transport::{Playhead, get_key_command, render_transport};
use super::{Look, StudioCmd};
use crate::hub::StudioHub;
use crate::{StudioState, StudioStatus, Tool};
use egui::{Align, Layout, Rect, RichText, Stroke, Ui, UiBuilder, pos2, vec2};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{SPACE_8, SPACE_10, SPACE_12, SPACE_16};
use sx_ui_kit::widgets::{ButtonVariant, IconButtonSpec, icon_button, panel_head};

/// Height of the header.
const HEADER: f32 = 50.0;
/// Width of the icon rail.
const RAIL: f32 = 50.0;
/// Width of the inspector.
const INSPECTOR: f32 = 300.0;
/// Height of the row under the preview.
const TRANSPORT: f32 = 50.0;
/// When the frame after the first one is drawn.
const NEXT_FRAME: Duration = Duration::from_millis(16);
/// Side of the glyph of a message, and the height of the block with its text.
const MESSAGE_GLYPH: f32 = 32.0;
const MESSAGE: f32 = 72.0;

/// The tools of the rail from the top: id, glyph, text.
const TOOLS: [(Tool, &str, Icon, &str); 5] = [
    (
        Tool::Scene,
        "s-stu-tool-scene",
        Icon::Wallpaper,
        "studio-tool-scene",
    ),
    (
        Tool::Cursor,
        "s-stu-tool-cursor",
        Icon::MousePointer2,
        "studio-tool-cursor",
    ),
    (
        Tool::Webcam,
        "s-stu-tool-webcam",
        Icon::Camera,
        "studio-tool-webcam",
    ),
    (
        Tool::Captions,
        "s-stu-tool-captions",
        Icon::MessageSquare,
        "studio-tool-captions",
    ),
    (
        Tool::Settings,
        "s-stu-tool-settings",
        Icon::Settings2,
        "studio-tool-settings",
    ),
];

/// The places of the parts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Places {
    header: Rect,
    rail: Rect,
    inspector: Rect,
    preview: Rect,
    transport: Rect,
}

/// Divides the window: the header above, then rail, inspector and the stage with the transport under it.
fn get_places(window: Rect) -> Places {
    let top = window.top() + HEADER;
    let stage = window.left() + RAIL + INSPECTOR;
    let foot = window.bottom() - TRANSPORT;
    let area = |left: f32, top: f32, right: f32, bottom: f32| {
        // A window smaller than its parts leaves nothing for the last one, never a negative size
        Rect::from_min_max(pos2(left, top), pos2(right.max(left), bottom.max(top)))
    };
    Places {
        header: area(window.left(), window.top(), window.right(), top),
        rail: area(window.left(), top, window.left() + RAIL, window.bottom()),
        inspector: area(window.left() + RAIL, top, stage, window.bottom()),
        preview: area(stage, top, window.right(), foot).shrink(SPACE_16),
        transport: area(stage, foot, window.right(), window.bottom()).shrink2(vec2(SPACE_16, 0.0)),
    }
}

/// Runs `add` in a child of `place`.
fn show_in<R>(ui: &mut Ui, place: Rect, layout: Layout, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(UiBuilder::new().max_rect(place).layout(layout), add)
        .inner
}

/// Home and the name of the recording.
fn render_header(ui: &mut Ui, look: &Look<'_>, name: &str, out: &mut Vec<StudioCmd>) {
    ui.add_space(SPACE_8);
    let spec = IconButtonSpec {
        id: "s-stu-home",
        icon: Icon::LayoutGrid,
        label: &look.i18n.tr("studio-home"),
        shortcut: None,
        variant: ButtonVariant::Ghost,
        active: false,
        enabled: true,
    };
    // Home is the window without a recording
    if icon_button(ui, look.theme, &spec).clicked() {
        out.push(StudioCmd::new("studio.open", json!({})));
    }
    ui.add_space(SPACE_10);
    let title = RichText::new(name)
        .family(sx_ui_kit::fonts::weight_family(600))
        .color(look.theme.palette().text);
    let title = ui.add(egui::Label::new(title).truncate());
    sx_ui_kit::a11y::annotate(ui.ctx(), &title, "s-stu-name");
    sx_ui_kit::a11y::set_label(ui.ctx(), &title, name);
}

/// The five tools.
fn render_rail(ui: &mut Ui, look: &Look<'_>, picked: Tool, out: &mut Vec<StudioCmd>) {
    ui.add_space(SPACE_8);
    ui.spacing_mut().item_spacing.y = SPACE_8;
    // One button each
    for (tool, id, icon, key) in TOOLS {
        let spec = IconButtonSpec {
            id,
            icon,
            label: &look.i18n.tr(key),
            shortcut: None,
            variant: ButtonVariant::Ghost,
            active: tool == picked,
            enabled: true,
        };
        // A click shows the inspector of the tool
        if icon_button(ui, look.theme, &spec).clicked() {
            out.push(StudioCmd::new("studio.tool", json!({ "tool": tool })));
        }
    }
}

/// The inspector of the picked tool; its controls come with their cards.
fn render_inspector(ui: &mut Ui, look: &Look<'_>, picked: Tool) {
    let title = TOOLS
        .iter()
        .find(|(tool, ..)| *tool == picked)
        .map(|(.., key)| look.i18n.tr(key))
        .unwrap_or_default();
    panel_head(ui, look.theme, "s-stu-inspector", &title, |_| ());
}

/// A glyph over a text in the middle of `place`.
fn render_message(ui: &mut Ui, look: &Look<'_>, icon: Icon, text: &str, place: Rect) {
    let block = Rect::from_center_size(place.center(), vec2(place.width(), MESSAGE));
    show_in(ui, block, Layout::top_down(Align::Center), |ui| {
        let palette = look.theme.palette();
        // The glyph first, the text below it
        ui.add(icon.image(MESSAGE_GLYPH).tint(palette.text_tertiary));
        ui.add_space(SPACE_8);
        let label = ui.label(RichText::new(text).color(palette.text_secondary));
        sx_ui_kit::a11y::annotate(ui.ctx(), &label, "s-stu-message");
    });
}

/// The preview with its transport.
fn render_stage(
    ui: &mut Ui,
    look: &Look<'_>,
    (texture, head): (&PreviewTexture, Playhead),
    places: &Places,
    out: &mut Vec<StudioCmd>,
) {
    // The keys work wherever the pointer is
    out.extend(get_key_command(ui));
    render_preview(ui, look, texture, places.preview);
    let middle = Layout::left_to_right(Align::Center);
    out.extend(show_in(ui, places.transport, middle, |ui| {
        render_transport(ui, look, head)
    }));
}

/// The rail, the inspector and the lines between the parts.
fn render_sides(ui: &mut Ui, look: &Look<'_>, tool: Tool, places: &Places, out: &mut Vec<StudioCmd>) {
    let palette = look.theme.palette();
    let sides = places.rail.union(places.inspector);
    ui.painter().rect_filled(sides, 0.0, palette.bg_panel);
    let line = Stroke::new(1.0, palette.separator);
    // Right of the rail and right of the inspector
    for x in [places.rail.right(), places.inspector.right()] {
        ui.painter().vline(x, sides.y_range(), line);
    }
    show_in(ui, places.rail, Layout::top_down(Align::Center), |ui| {
        render_rail(ui, look, tool, out);
    });
    let inside = places.inspector.shrink(SPACE_12);
    show_in(ui, inside, Layout::top_down(Align::Min), |ui| {
        render_inspector(ui, look, tool);
    });
}

/// Everything an open recording has.
fn render_editor(
    ui: &mut Ui,
    look: &Look<'_>,
    tool: Tool,
    shown: (&PreviewTexture, Playhead),
    places: &Places,
    out: &mut Vec<StudioCmd>,
) {
    render_sides(ui, look, tool, places, out);
    render_stage(ui, look, shown, places, out);
}

/// Draws the window and returns what the user asked for.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &StudioState,
    texture: &PreviewTexture,
    head: Playhead,
) -> Vec<StudioCmd> {
    let mut out = Vec::new();
    let window = ui.available_rect_before_wrap();
    let places = get_places(window);
    let palette = look.theme.palette();
    // The grounds first, the parts on top of them
    ui.painter().rect_filled(window, 0.0, palette.bg_app);
    ui.painter().rect_filled(places.header, 0.0, palette.bg_toolbar);
    show_in(ui, places.header, Layout::left_to_right(Align::Center), |ui| {
        render_header(ui, look, &state.name, &mut out);
    });
    let below = places.rail.union(places.preview).union(places.transport);
    // Only an open recording has tools
    match state.status {
        StudioStatus::Home => render_message(
            ui,
            look,
            Icon::Clapperboard,
            &look.i18n.tr("studio-home-text"),
            below,
        ),
        StudioStatus::Loading => {
            render_message(ui, look, Icon::Loader, &look.i18n.tr("studio-loading"), below);
        }
        StudioStatus::Failed(why) => {
            render_message(ui, look, Icon::TriangleAlert, &look.i18n.tr(why), below);
        }
        StudioStatus::Ready => render_editor(ui, look, state.tool, (texture, head), &places, &mut out),
    }
    ui.painter().hline(
        window.x_range(),
        places.header.bottom(),
        Stroke::new(1.0, palette.separator),
    );
    out
}

/// Sends the title only when the window shows another one: every viewport command asks for a further frame, so a title sent
/// on every frame would never let the window rest.
fn send_title(ctx: &egui::Context, title: String) {
    let shown = ctx.input(|input| input.viewport().title.clone());
    // Only the first frame of an opened window has work here
    if shown.as_ref() != Some(&title) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
    }
}

/// The shell content of the window.
pub struct StudioWindow {
    hub: Arc<StudioHub>,
    texture: PreviewTexture,
    seen_opens: AtomicU64,
    focus: FocusOnce,
}

/// Brings the window to the front once per opening. A recording is stopped while another app has the keyboard, so without
/// this the editor would open behind that app's windows.
#[derive(Debug, Default)]
pub struct FocusOnce {
    /// The opening whose first frame was drawn.
    drawn: u64,
    /// The opening that was brought to the front.
    front: u64,
}

impl FocusOnce {
    /// Whether to ask for the focus in this frame of opening number `opens`. The first frame only waits: it is drawn while the
    /// window is still hidden, and a window system drops the request of a hidden window.
    pub fn is_due(&mut self, opens: u64) -> bool {
        let shown = self.drawn == opens;
        self.drawn = opens;
        let due = shown && self.front != opens;
        // Asked once; afterwards the user decides what is in front
        if due {
            self.front = opens;
        }
        due
    }

    /// The first frame of an opening was drawn and the request is still to come.
    pub fn is_waiting(&self) -> bool {
        self.front != self.drawn
    }
}

impl StudioWindow {
    /// A window over the hub of the feature.
    pub fn new(hub: Arc<StudioHub>) -> Self {
        Self {
            hub,
            texture: PreviewTexture::default(),
            seen_opens: AtomicU64::new(0),
            focus: FocusOnce::default(),
        }
    }
}

impl WindowContent for StudioWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let state = cx.view.get::<StudioState>().cloned().unwrap_or_default();
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        send_title(ui.ctx(), look.i18n.tr("studio-title"));
        // The window is shown by now
        if self.focus.is_due(state.opens) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        // The next frame comes also when nothing else changes
        if self.focus.is_waiting() {
            ui.ctx().request_repaint_after(NEXT_FRAME);
        }
        self.texture.update(ui.ctx(), self.hub.preview());
        let head = Playhead {
            playing: self.hub.playing(),
            position_ms: self.hub.position_ms(),
            duration_ms: state.duration_ms,
        };
        // Every asked command becomes an intent
        for command in render_window(ui, &look, &state, &self.texture, head) {
            cx.intents.push(Intent::Run(
                sx_kernel::Request::new(command.id, sx_contracts::origin::Origin::Ui).params(command.params),
            ));
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let opens = view.get::<StudioState>().map_or(0, |state| state.opens);
        // A request opens the window once; afterwards the user decides
        (opens > self.seen_opens.swap(opens, Ordering::SeqCst)).then_some(true)
    }

    /// The window has been closed for a while: the recording and its pictures go.
    fn on_release(&mut self, _ctx: &egui::Context) {
        self.texture.release();
        self.hub.close();
    }
}
