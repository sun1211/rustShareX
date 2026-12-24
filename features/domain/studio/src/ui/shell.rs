//! The window (S-STU-10): the header, the icon rail with its inspector, the preview and the transport; or Home.

use super::clips::{ClipsData, ClipsState, render_clips};
use super::crop::{CropState, CropTarget, render_crop_panel, render_crop_stage};
use super::export_dialog::{ExportSource, render_export};
use super::home::{CardPictures, HomeData, HomeState, render_home};
use super::inspectors::{InspectorState, render_inspector};
use super::keys::{KeyTarget, get_key_commands};
use super::menus::{AddTarget, get_project_keys, render_help, render_project_menu};
use super::preview::{PreviewTexture, render_preview};
use super::relink::render_relink;
use super::shortcuts_dialog::{KeysState, render_keys};
use super::speech_dialog::render_download;
use super::timeline::{TimelineData, TimelineState, get_wanted_height, render_timeline};
use super::transport::{Playhead, render_transport};
use super::{Look, StudioCmd};
use crate::hub::{CropOf, StudioHub};
use crate::jobs::ExportShared;
use crate::library::{LibraryShared, LibraryState};
use crate::timeline_model::total_of;
use crate::waveform::Waveforms;
use crate::{StudioState, StudioStatus, Tool};
use egui::{Align, Layout, Rect, RichText, Stroke, Ui, UiBuilder, pos2, vec2};
use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_studio_model::{Editor, Project};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_SM, SPACE_4, SPACE_8, SPACE_10, SPACE_12, SPACE_16};
use sx_ui_kit::widgets::{ButtonSpec, ButtonVariant, IconButtonSpec, button_ex, icon_button};

/// Height of the header.
const HEADER: f32 = 50.0;
/// Width of the buttons at the end of the header.
const HEADER_END: f32 = 270.0;
/// Width of the icon rail.
const RAIL: f32 = 50.0;
/// Width of the inspector.
const INSPECTOR: f32 = 300.0;
/// Height of the row under the preview.
const TRANSPORT: f32 = 50.0;
/// Most of the window that the timeline takes; more rows scroll.
const TIMELINE_PART: f32 = 0.42;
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
    timeline: Rect,
}

/// Divides the window: the header above, the timeline below, `timeline` high but at most [`TIMELINE_PART`] of the window; between them
/// rail, inspector and the stage with the transport under it.
fn get_places(window: Rect, timeline: f32) -> Places {
    let top = window.top() + HEADER;
    let stage = window.left() + RAIL + INSPECTOR;
    let floor = window.bottom() - timeline.min(window.height() * TIMELINE_PART);
    let foot = floor - TRANSPORT;
    let area = |left: f32, top: f32, right: f32, bottom: f32| {
        // A window smaller than its parts leaves nothing for the last one, never a negative size
        Rect::from_min_max(pos2(left, top), pos2(right.max(left), bottom.max(top)))
    };
    Places {
        header: area(window.left(), window.top(), window.right(), top),
        rail: area(window.left(), top, window.left() + RAIL, floor),
        inspector: area(window.left() + RAIL, top, stage, floor),
        preview: area(stage, top, window.right(), foot).shrink(SPACE_16),
        transport: area(stage, foot, window.right(), floor).shrink2(vec2(SPACE_16, 0.0)),
        timeline: area(window.left(), floor, window.right(), window.bottom()),
    }
}

/// Runs `add` in a child of `place`.
fn show_in<R>(ui: &mut Ui, place: Rect, layout: Layout, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(UiBuilder::new().max_rect(place).layout(layout), add)
        .inner
}

/// Export, Undo, Redo and Help, from the right.
fn render_header_end(ui: &mut Ui, look: &Look<'_>, state: &StudioState, out: &mut Vec<StudioCmd>) {
    ui.add_space(SPACE_8);
    let spec = ButtonSpec {
        id: "s-stu-export",
        label: &look.i18n.tr("studio-export"),
        icon: None,
        hint: None,
        variant: ButtonVariant::Primary,
        active: false,
        enabled: state.project.is_some(),
        height: H_SM,
    };
    // The choices come first
    if button_ex(ui, look.theme, &spec).clicked() {
        out.push(StudioCmd::new("studio.export_dialog", json!({ "open": true })));
    }
    ui.add_space(SPACE_4);
    out.extend(render_help(ui, look));
    let spec = IconButtonSpec {
        id: "s-stu-clips",
        icon: Icon::Film,
        label: &look.i18n.tr("studio-clips"),
        shortcut: None,
        variant: ButtonVariant::Ghost,
        active: state.library.clips,
        enabled: state.project.is_some(),
    };
    // The panel takes the place of the inspector
    if icon_button(ui, look.theme, &spec).clicked() {
        out.push(StudioCmd::new(
            "studio.clips",
            json!({ "open": !state.library.clips }),
        ));
    }
    // Only an open recording has steps
    for (id, icon, key, enabled, command) in [
        (
            "s-stu-redo",
            Icon::Redo2,
            "studio-redo",
            state.can_redo,
            "studio.redo",
        ),
        (
            "s-stu-undo",
            Icon::Undo2,
            "studio-undo",
            state.can_undo,
            "studio.undo",
        ),
    ] {
        let spec = IconButtonSpec {
            id,
            icon,
            label: &look.i18n.tr(key),
            shortcut: None,
            variant: ButtonVariant::Ghost,
            active: false,
            enabled,
        };
        let clicked = icon_button(ui, look.theme, &spec).clicked();
        out.extend(clicked.then(|| StudioCmd::new(command, json!({}))));
    }
}

/// Home, the project menu and the name of the recording.
fn render_header(ui: &mut Ui, look: &Look<'_>, state: &StudioState, is_open: bool, out: &mut Vec<StudioCmd>) {
    let name = &state.name;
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
    ui.add_space(SPACE_4);
    out.extend(render_project_menu(
        ui,
        look,
        is_open,
        &state.library.shelf.recent,
    ));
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

/// The row under the preview.
fn render_row(
    ui: &mut Ui,
    look: &Look<'_>,
    head: Playhead,
    (editor, total_ms): (&Editor, i64),
    place: Rect,
    out: &mut Vec<StudioCmd>,
) {
    let target = AddTarget {
        editor,
        at: get_time(head),
        total_ms,
    };
    let middle = Layout::left_to_right(Align::Center);
    out.extend(show_in(ui, place, middle, |ui| {
        render_transport(ui, look, head, Some(&target))
    }));
}

/// The position as the timeline counts it.
fn get_time(head: Playhead) -> i64 {
    i64::try_from(head.position_ms).unwrap_or(i64::MAX)
}

/// The rail and the ground of the inspector with the lines between the parts.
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
}

/// The crop editor instead of the inspector and the preview.
fn render_crop(
    ui: &mut Ui,
    look: &Look<'_>,
    (of, editor): (CropOf, &Editor),
    shown: &Shown<'_>,
    (crop, places): (&mut CropState, &Places),
    out: &mut Vec<StudioCmd>,
) {
    let now = CropTarget::new(of, editor, (shown.size, shown.webcam));
    show_in(
        ui,
        places.inspector.shrink(SPACE_12),
        Layout::top_down(Align::Min),
        |ui| {
            render_crop_panel(ui, look, now, crop, out);
        },
    );
    render_crop_stage(ui, look, (shown.texture, places.preview), now, crop, out);
}

/// The inspector and the finished scene.
fn render_scene(
    ui: &mut Ui,
    look: &Look<'_>,
    (state, project): (&StudioState, &Arc<Project>),
    shown: &Shown<'_>,
    (parts, places): (&mut Parts, &Places),
    out: &mut Vec<StudioCmd>,
) {
    show_in(
        ui,
        places.inspector.shrink(SPACE_12),
        Layout::top_down(Align::Min),
        |ui| {
            render_side(ui, look, (state, project), shown, parts, out);
        },
    );
    render_preview(ui, look, shown.texture, places.preview);
}

/// The clips panel or the inspector.
fn render_side(
    ui: &mut Ui,
    look: &Look<'_>,
    (state, project): (&StudioState, &Arc<Project>),
    shown: &Shown<'_>,
    parts: &mut Parts,
    out: &mut Vec<StudioCmd>,
) {
    let data = ClipsData {
        library: &state.library,
        shared: shown.library,
        at: get_time(shown.head),
    };
    // One of them at a time
    if state.library.clips {
        out.extend(render_clips(
            ui,
            look,
            &data,
            &mut parts.clips,
            &mut parts.pictures,
        ));
    } else {
        render_inspector(
            ui,
            look,
            (state, project, shown.sounds),
            &mut parts.inspector,
            out,
        );
    }
}

/// The timeline under everything else.
fn render_foot(
    ui: &mut Ui,
    look: &Look<'_>,
    data: &TimelineData<'_>,
    timeline: &mut TimelineState,
    place: Rect,
) -> Vec<StudioCmd> {
    let palette = look.theme.palette();
    // A panel with a line above it
    ui.painter().rect_filled(place, 0.0, palette.bg_panel);
    ui.painter()
        .hline(place.x_range(), place.top(), Stroke::new(1.0, palette.separator));
    let inside = place.shrink2(vec2(SPACE_12, 0.0));
    render_timeline(ui, look, data, timeline, inside)
}

/// What the window draws besides the state.
pub struct Shown<'a> {
    /// The picture of the preview.
    pub texture: &'a PreviewTexture,
    /// The position.
    pub head: Playhead,
    /// Length of the recording, which is not the length of the timeline.
    pub source_ms: i64,
    /// Width and height of the recording.
    pub size: (u32, u32),
    /// Width and height of the webcam recording.
    pub webcam: (u32, u32),
    /// The names of its sound tracks.
    pub sounds: &'a [String],
    /// How loud the added sounds are.
    pub waves: &'a Waveforms,
    /// The running or the last export.
    pub export: &'a ExportShared,
    /// The pictures of the library.
    pub library: &'a LibraryShared,
    /// Milliseconds since 1970.
    pub now_ms: u64,
}

/// What the parts of the window keep between frames.
#[derive(Default)]
pub struct Parts {
    /// The timeline.
    pub timeline: TimelineState,
    /// The inspectors and the crop editor.
    pub inspector: InspectorState,
    /// The list of the keys.
    pub keys: KeysState,
    /// The clips panel.
    pub clips: ClipsState,
    /// Home.
    pub home: HomeState,
    /// The pictures of both.
    pub pictures: CardPictures,
}

/// Everything an open recording has.
fn render_editor(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &StudioState,
    shown: &Shown<'_>,
    parts: &mut Parts,
    places: &Places,
) -> Vec<StudioCmd> {
    let mut out = Vec::new();
    render_sides(ui, look, state.tool, places, &mut out);
    // An open recording always has a project
    if let Some(project) = &state.project {
        render_project(ui, look, (state, project), shown, (parts, places), &mut out);
    }
    out
}

/// The parts that show the project.
fn render_project(
    ui: &mut Ui,
    look: &Look<'_>,
    (state, project): (&StudioState, &Arc<Project>),
    shown: &Shown<'_>,
    (parts, places): (&mut Parts, &Places),
    out: &mut Vec<StudioCmd>,
) {
    let editor = &project.editor;
    // The crop editor takes the place of the scene
    if let Some(of) = state.cropping {
        render_crop(
            ui,
            look,
            (of, editor),
            shown,
            (&mut parts.inspector.crop, places),
            out,
        );
    } else {
        render_scene(ui, look, (state, project), shown, (parts, places), out);
    }
    // Over everything, and before the keys of the editor
    if state.keys_open {
        out.extend(render_keys(ui, look, &state.shortcuts, &mut parts.keys));
    }
    // The same for the export
    if state.exporting {
        render_export_dialog(ui, look, (state, project), shown, out);
    }
    // The question before a download
    if let Some(wanted) = state.speech.asked {
        out.extend(render_download(ui, look, wanted));
    }
    let total = total_of(editor, shown.source_ms);
    render_row(ui, look, shown.head, (editor, total), places.transport, out);
    render_edits(
        ui,
        look,
        (state, editor),
        shown,
        (&mut parts.timeline, places),
        out,
    );
}

/// The export dialog over the editor.
fn render_export_dialog(
    ui: &mut Ui,
    look: &Look<'_>,
    (state, project): (&StudioState, &Arc<Project>),
    shown: &Shown<'_>,
    out: &mut Vec<StudioCmd>,
) {
    let source = ExportSource {
        project,
        size: shown.size,
        source_ms: shown.source_ms,
        has_sound: !shown.sounds.is_empty(),
        shared: shown.export,
    };
    out.extend(render_export(ui, look, state, &source));
}

/// Home below the header.
fn render_library(
    ui: &mut Ui,
    look: &Look<'_>,
    library: &LibraryState,
    shown: &Shown<'_>,
    (parts, place): (&mut Parts, Rect),
) -> Vec<StudioCmd> {
    let data = HomeData {
        library,
        shared: shown.library,
        now_ms: shown.now_ms,
    };
    render_home(ui, look, &data, (&mut parts.home, &mut parts.pictures), place)
}

/// The timeline and the keys that change it.
fn render_edits(
    ui: &mut Ui,
    look: &Look<'_>,
    (state, editor): (&StudioState, &Editor),
    shown: &Shown<'_>,
    (timeline, places): (&mut TimelineState, &Places),
    out: &mut Vec<StudioCmd>,
) {
    let selection = &state.selection;
    let target = KeyTarget {
        editor,
        selection,
        at: get_time(shown.head),
    };
    // The keys work wherever the pointer is, but not under a dialog
    if !state.keys_open && !state.exporting {
        out.extend(get_key_commands(ui, &state.shortcuts, &target));
    }
    let data = TimelineData {
        editor,
        source_ms: shown.source_ms,
        selection,
        position_ms: shown.head.position_ms,
        marks: &state.marks,
        waves: shown.waves,
    };
    out.extend(render_foot(ui, look, &data, timeline, places.timeline));
}

/// Draws the window and returns what the user asked for.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &StudioState,
    shown: &Shown<'_>,
    parts: &mut Parts,
) -> Vec<StudioCmd> {
    let mut out = Vec::new();
    let window = ui.available_rect_before_wrap();
    let open = state
        .project
        .as_ref()
        .filter(|_| state.status == StudioStatus::Ready);
    let wanted = open.map_or(0.0, |project| get_wanted_height(&project.editor));
    let places = get_places(window, wanted);
    let palette = look.theme.palette();
    // The grounds first, the parts on top of them
    ui.painter().rect_filled(window, 0.0, palette.bg_app);
    ui.painter().rect_filled(places.header, 0.0, palette.bg_toolbar);
    show_in(ui, places.header, Layout::left_to_right(Align::Center), |ui| {
        render_header(ui, look, state, open.is_some(), &mut out);
    });
    let end = places.header.with_min_x(places.header.right() - HEADER_END);
    show_in(ui, end, Layout::right_to_left(Align::Center), |ui| {
        render_header_end(ui, look, state, &mut out);
    });
    let below = places.rail.union(places.preview).union(places.transport);
    // Only an open recording has tools
    match state.status {
        StudioStatus::Home => {
            out.extend(render_library(
                ui,
                look,
                &state.library,
                shown,
                (parts, window.with_min_y(places.header.bottom())),
            ));
        }
        StudioStatus::Loading => {
            render_message(ui, look, Icon::Loader, &look.i18n.tr("studio-loading"), below);
        }
        StudioStatus::Failed(why) => {
            render_message(ui, look, Icon::TriangleAlert, &look.i18n.tr(why), below);
        }
        StudioStatus::Missing => out.extend(render_relink(ui, look)),
        StudioStatus::Ready => out.extend(render_editor(ui, look, state, shown, parts, &places)),
    }
    out.extend(get_project_keys(ui));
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

/// Milliseconds since 1970.
fn get_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

/// The shell content of the window.
pub struct StudioWindow {
    hub: Arc<StudioHub>,
    texture: PreviewTexture,
    seen_opens: AtomicU64,
    seen_closes: AtomicU64,
    focus: FocusOnce,
    parts: Parts,
    told: Told,
}

/// The toast with a text.
fn get_tip(text: String) -> Intent {
    let request = sx_kernel::Request::new("notifications.show_tip", sx_contracts::origin::Origin::Ui);
    Intent::Run(request.params(json!({ "text": text })))
}

/// Saves or asks, then closes the window.
fn get_leave() -> Intent {
    let request = sx_kernel::Request::new("studio.leave", sx_contracts::origin::Origin::Ui);
    Intent::Run(request.params(json!({ "to": "close" })))
}

/// What of the state was said already.
#[derive(Debug, Default)]
pub struct Told {
    /// The opening and its number of notices.
    seen: (u64, u64),
}

impl Told {
    /// The key of a text that was not shown yet.
    pub fn get_news(&mut self, state: &StudioState) -> Option<&'static str> {
        let now = (state.opens, state.notices);
        // Every opening counts from the beginning
        let is_new = now != self.seen && state.notices > 0;
        self.seen = now;
        state.notice.filter(|_| is_new)
    }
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
    /// Nothing of opening number `opens` was drawn yet.
    pub fn is_new(&self, opens: u64) -> bool {
        self.drawn != opens
    }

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
            seen_closes: AtomicU64::new(0),
            focus: FocusOnce::default(),
            parts: Parts::default(),
            told: Told::default(),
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
        // Another recording begins with its whole timeline
        if self.focus.is_new(state.opens) {
            self.parts = Parts::default();
        }
        // A project that is not saved keeps the window until the user has decided
        if state.holds_window() && sx_shell::windows::is_close_requested(ui) {
            cx.intents.push(get_leave());
        }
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
        let (size, sounds) = self.hub.footage().unwrap_or_default();
        let shown = Shown {
            texture: &self.texture,
            head,
            source_ms: self.hub.recording().map_or(0, |(length, _)| length),
            size,
            webcam: self.hub.webcam_size().unwrap_or_default(),
            sounds: &sounds,
            waves: &self.hub.sounds,
            export: &self.hub.export,
            library: &self.hub.library,
            now_ms: get_now(),
        };
        // What the commands had to say becomes a toast
        if let Some(text) = self.told.get_news(&state) {
            cx.intents.push(get_tip(look.i18n.tr(text)));
        }
        // Every asked command becomes an intent
        for command in render_window(ui, &look, &state, &shown, &mut self.parts) {
            cx.intents.push(Intent::Run(
                sx_kernel::Request::new(command.id, sx_contracts::origin::Origin::Ui).params(command.params),
            ));
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let state = view.get::<StudioState>()?;
        let (opens, closes) = (state.opens, state.file.closes);
        let is_asked = opens > self.seen_opens.swap(opens, Ordering::SeqCst);
        let is_left = closes > self.seen_closes.swap(closes, Ordering::SeqCst);
        // A request opens the window once and an answered question closes it once. A project that is not saved holds it, so that the
        // shell does not close it by itself; otherwise the user decides
        let is_held = state.holds_window();
        (is_asked || is_left || is_held).then_some(is_asked || is_held)
    }

    /// The window has been closed for a while: the recording and its pictures go.
    fn on_release(&mut self, _ctx: &egui::Context) {
        self.texture.release();
        // The pictures of the library are read again from their files
        self.parts = Parts::default();
        self.hub.library.release();
        self.hub.close();
    }
}
