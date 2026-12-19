//! The video player window (S-TOOL-17).
//!
//! Original: `VideoPlayerWindow`. Ported from: `$TS packages/ui-dom/src/tools/video-player/video-player-window.tsx`.
//! The `$TS` window wraps a media element; here frames come from the host's [`FrameSource`] (FFmpeg frame extraction
//! through the process seam, decision OI-B2). Sound is not played (see handoff B-39).

use super::feed::FrameFeed;
use super::host::{FrameSource, PickKind, VideoHost};
use super::parts::{How, render_icon_push, render_mono, render_row};
use super::{Look, VideoCmd};
use crate::player::{FRAME, PlayerState, SEEK_STEP, VOLUME_STEP, seek_max, window_title};
use egui::{Align, Color32, Key, Layout, Margin, Rect, RichText, TextureHandle, Ui, UiBuilder, pos2, vec2};
use serde_json::json;
use std::sync::Arc;
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_data::video::format_trim_time;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::H_SM;
use sx_ui_kit::widgets::{SliderSpec, capsule_frame, slider_row};

/// The black of the stage (`.tool-player-stage { background: #000 }`).
const STAGE: Color32 = Color32::BLACK;
/// The room between the bar and the sides of the stage (`.tool-player-bar { left: 24px; right: 24px }`).
const BAR_SIDE: f32 = 24.0;
/// The room between the bar and the foot of the stage (`bottom: 18px`).
const BAR_FOOT: f32 = 18.0;
/// The padding inside the bar (`.tool-player-capsule { padding: 8px 12px }`).
const BAR_PAD: Margin = Margin {
    left: 12,
    right: 12,
    top: 8,
    bottom: 8,
};
/// The space between the parts of the bar (`gap: 10px`).
const BAR_GAP: f32 = 10.0;
/// The width of the volume bar (`.tool-player-volume`).
const VOLUME_WIDTH: f32 = 90.0;
/// The room the loading hint keeps from the corner (`.tool-player-loading { top: 12px; left: 12px }`).
const LOADING_EDGE: f32 = 12.0;
/// The size of the glyph of the invitation and the height of its block: glyph, 8 px, one 18 px line.
const INVITATION_GLYPH: f32 = 32.0;
/// The height of the invitation block.
const INVITATION_HEIGHT: f32 = INVITATION_GLYPH + 8.0 + 18.0;

/// The window's own data: decoder results, the picture and the playback clock.
#[derive(Default)]
pub struct PlayerUi {
    feed: FrameFeed,
    probed: Option<String>,
    clock: f64,
}

/// The keys pressed in one frame.
#[derive(Default)]
struct Pressed {
    /// Ctrl/Cmd+O.
    open: bool,
    /// The plain keys of the original's list.
    keys: Vec<Key>,
}

/// Reads the keys of this frame from the input state.
fn read_pressed(input: &egui::InputState) -> Pressed {
    let wanted = [
        Key::Space,
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowDown,
        Key::M,
        Key::F11,
        Key::Escape,
    ];
    Pressed {
        // Ctrl+O is a chord, the others are single keys
        open: input.modifiers.command && input.key_pressed(Key::O),
        keys: wanted.into_iter().filter(|k| input.key_pressed(*k)).collect(),
    }
}

/// The command of one plain key.
fn key_command(key: Key) -> Option<VideoCmd> {
    // The keys of the original, one command each
    let table = [
        (Key::Space, "video_player.toggle", json!({})),
        (
            Key::ArrowLeft,
            "video_player.seek_by",
            json!({ "seconds": -SEEK_STEP }),
        ),
        (
            Key::ArrowRight,
            "video_player.seek_by",
            json!({ "seconds": SEEK_STEP }),
        ),
        (
            Key::ArrowUp,
            "video_player.volume_by",
            json!({ "delta": VOLUME_STEP }),
        ),
        (
            Key::ArrowDown,
            "video_player.volume_by",
            json!({ "delta": -VOLUME_STEP }),
        ),
        (Key::M, "video_player.toggle_mute", json!({})),
        (Key::F11, "video_player.toggle_fullscreen", json!({})),
        (Key::Escape, "video_player.exit_fullscreen", json!({})),
    ];
    // An unlisted key has no command
    table
        .into_iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, id, params)| VideoCmd::new(id, params))
}

/// The commands of the keys pressed in this frame.
fn get_key_commands(pressed: &Pressed, host: &dyn VideoHost) -> Vec<VideoCmd> {
    let mut out = Vec::new();
    // Ctrl+O opens a video like the Open button
    if pressed.open {
        out.extend(get_open_commands(host));
    }
    // Each pressed key asks for its command
    out.extend(pressed.keys.iter().filter_map(|k| key_command(*k)));
    out
}

/// The command of a file dropped on the window: the first path opens like Open file (Original: the window's drop handler); a
/// drop without a path (text, a link) asks for nothing.
fn get_drop_commands(dropped: &[std::path::PathBuf]) -> Vec<VideoCmd> {
    // Only the first dropped file plays
    match dropped.first() {
        Some(path) => vec![VideoCmd::new(
            "video_player.open",
            json!({ "path": path.to_string_lossy() }),
        )],
        None => Vec::new(),
    }
}

/// Playback and the length probe need frames without input; an idle player lets the app settle.
fn schedule_repaint(ctx: &egui::Context, state: &PlayerState) {
    // Only a moving or loading player repaints on its own
    if state.playing || state.loading {
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }
}

/// Asks for a video; a cancelled picker asks for nothing.
fn get_open_commands(host: &dyn VideoHost) -> Vec<VideoCmd> {
    // The picker's answer becomes the open command
    match host.pick(PickKind::Video) {
        Some(path) => vec![VideoCmd::new("video_player.open", json!({ "path": path }))],
        None => Vec::new(),
    }
}

/// Starts the length probe of a newly opened file and collects its answer.
fn update_probe(
    form: &mut PlayerUi,
    state: &PlayerState,
    source: &Arc<dyn FrameSource>,
    ctx: &egui::Context,
    out: &mut Vec<VideoCmd>,
) {
    // A new file needs its length
    if state.opened && form.probed != state.file {
        restart_probe(form, state, source, ctx);
    }
    // The probe's answer goes to the kernel once
    if let Some(length) = form.feed.take_length() {
        out.push(VideoCmd::new("video_player.loaded", json!({ "length": length })));
    }
}

/// Forgets the old file's frame and reads the length of the newly opened one.
fn restart_probe(
    form: &mut PlayerUi,
    state: &PlayerState,
    source: &Arc<dyn FrameSource>,
    ctx: &egui::Context,
) {
    form.probed.clone_from(&state.file);
    form.feed.forget();
    form.feed
        .probe(state.file.clone().unwrap_or_default(), source, ctx);
}

/// Decodes the frame of the current time when it is not the one on the screen.
fn update_frame(
    form: &mut PlayerUi,
    state: &PlayerState,
    source: &Arc<dyn FrameSource>,
    ctx: &egui::Context,
) {
    // Only an open video has frames
    let wanted = state
        .file
        .as_deref()
        .filter(|_| state.opened)
        .map(|file| (file, state.time));
    form.feed.update(wanted, source, ctx);
}

/// Moves the position while playing, one small step per elapsed tenth of a second.
fn get_tick_commands(dt: f64, form: &mut PlayerUi, state: &PlayerState) -> Vec<VideoCmd> {
    // Nothing runs while paused
    if !state.playing {
        form.clock = 0.0;
        return Vec::new();
    }
    form.clock += dt;
    // A tenth of a second has passed: move on
    if form.clock < 0.1 {
        return Vec::new();
    }
    let step = std::mem::take(&mut form.clock);
    // The end stops playback
    if state.time + step >= state.length && state.length > 0.0 {
        return vec![
            VideoCmd::new("video_player.seek_to", json!({ "seconds": state.length })),
            VideoCmd::new("video_player.set_playing", json!({ "playing": false })),
        ];
    }
    vec![VideoCmd::new(
        "video_player.seek_to",
        json!({ "seconds": state.time + step }),
    )]
}

/// The picture, or the placeholder of a video without a frame yet.
fn render_video(ui: &mut Ui, look: &Look<'_>, form: &PlayerUi, (state, stage): (&PlayerState, Rect)) {
    // Without a video the window invites opening one
    if state.opened {
        render_opened(ui, look, form, (state, stage));
    } else {
        render_invitation(ui, look, stage);
    }
}

/// The hint before a video is open: a film glyph over the words, in the middle of the stage.
fn render_invitation(ui: &mut Ui, look: &Look<'_>, stage: Rect) {
    // The block is as wide as the stage and centred on it
    let block = Rect::from_center_size(stage.center(), vec2(stage.width(), INVITATION_HEIGHT));
    let builder = UiBuilder::new()
        .max_rect(block)
        .layout(Layout::top_down(Align::Center));
    ui.scope_builder(builder, |ui| {
        let p = look.theme.palette();
        ui.spacing_mut().item_spacing.y = 8.0;
        // The glyph of an empty block is drawn with a thinner line (`.empty .ic { stroke-width: 1.25 }`)
        ui.add(
            Icon::Film
                .image_stroked(INVITATION_GLYPH, 1.25)
                .tint(p.text_tertiary),
        );
        // The words are the `.empty .t` title: 14 px, 600, the text colour
        let words = RichText::new(look.i18n.tr("vp-empty"))
            .size(14.0)
            .family(sx_ui_kit::fonts::weight_family(600))
            .color(p.text)
            .line_height(Some(18.0));
        let hint = ui.label(words);
        sx_ui_kit::a11y::annotate(ui.ctx(), &hint, "vp-empty");
    });
}

/// The frame of an open video and the loading hint.
fn render_opened(ui: &mut Ui, look: &Look<'_>, form: &PlayerUi, (state, stage): (&PlayerState, Rect)) {
    // A decoded frame is drawn, else an empty box stands for it
    let name = look.i18n.tr("vp-video");
    // The picture is there once the decoder answered
    match form.feed.texture() {
        Some(texture) => render_picture(ui, texture, (stage, &name)),
        None => render_placeholder(ui, (stage, &name)),
    }
    // The loading hint shows until the length is known
    if state.loading {
        render_loading(ui, look, stage);
    }
}

/// The loading hint, in the top left corner of the stage.
fn render_loading(ui: &mut Ui, look: &Look<'_>, stage: Rect) {
    // A spinner and the words side by side on the first line of the stage
    // A spinner and the words side by side on the first line of the stage
    let corner = stage.left_top() + vec2(LOADING_EDGE, LOADING_EDGE);
    let builder = UiBuilder::new()
        .max_rect(Rect::from_min_size(corner, vec2(stage.width(), H_SM)))
        .layout(Layout::left_to_right(Align::Center));
    ui.scope_builder(builder, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add(egui::Spinner::new().size(14.0));
        let words = RichText::new(look.i18n.tr("vp-loading")).color(look.theme.palette().text_secondary);
        let loading = ui.label(words);
        sx_ui_kit::a11y::annotate(ui.ctx(), &loading, "vp-loading");
    });
}

/// The decoded frame, as large as the stage lets it be and centred (`object-fit: contain`).
fn render_picture(ui: &mut Ui, texture: &TextureHandle, (stage, name): (Rect, &str)) {
    // The scale at which the frame touches the stage on its tighter side
    let full = texture.size_vec2();
    let share = (stage.width() / full.x).min(stage.height() / full.y);
    let target = Rect::from_center_size(stage.center(), full * share);
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture.id(), target, whole, Color32::WHITE);
    // A node of the picture's size stands for it
    let response = ui.allocate_rect(target, egui::Sense::hover());
    render_video_node(ui, &response, name);
}

/// Names the node that stands for the video on the stage.
fn render_video_node(ui: &Ui, response: &egui::Response, name: &str) {
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Image, true, name));
    sx_ui_kit::a11y::annotate(ui.ctx(), response, "vp-video");
}

/// The box shown before the first frame arrived: nothing to see on the black.
fn render_placeholder(ui: &mut Ui, (stage, name): (Rect, &str)) {
    let middle = Rect::from_center_size(stage.center(), egui::Vec2::ZERO);
    let response = ui.allocate_rect(middle, egui::Sense::hover());
    render_video_node(ui, &response, name);
}

/// The glyph and the name of Play (Pause while it plays).
fn get_play(playing: bool) -> (Icon, &'static str) {
    // The button shows what a click does next
    match playing {
        true => (Icon::Pause, "vp-pause"),
        false => (Icon::Play, "vp-play-label"),
    }
}

/// The glyph and the name of Mute (Unmute while muted).
fn get_mute(muted: bool) -> (Icon, &'static str) {
    // The button shows what a click does next
    match muted {
        true => (Icon::Volume2, "vp-unmute"),
        false => (Icon::Volume2, "vp-mute"),
    }
}

/// The glyph and the name of Fullscreen (Exit fullscreen while it is on).
fn get_fullscreen(fullscreen: bool) -> (Icon, &'static str) {
    // The button shows what a click does next
    match fullscreen {
        true => (Icon::Minimize2, "vp-exit-fullscreen"),
        false => (Icon::Maximize, "vp-fullscreen"),
    }
}

/// Open, the frame steps and Play.
fn render_transport(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &PlayerState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    // Open asks the picker
    if render_icon_push(
        ui,
        look,
        ("vp-open", "vp-open"),
        Icon::FolderOpen,
        How::ghost(true),
    ) {
        out.extend(get_open_commands(host));
    }
    // One frame back
    if render_icon_push(
        ui,
        look,
        ("vp-prev", "vp-prev"),
        Icon::SkipBack,
        How::ghost(state.opened),
    ) {
        out.push(VideoCmd::new(
            "video_player.seek_by",
            json!({ "seconds": -FRAME }),
        ));
    }
    // Play or pause, in the accent
    let (icon, key) = get_play(state.playing);
    // A click toggles playback
    if render_icon_push(ui, look, ("vp-play", key), icon, How::accent_small(state.opened)) {
        out.push(VideoCmd::new("video_player.toggle", json!({})));
    }
    // One frame forward
    if render_icon_push(
        ui,
        look,
        ("vp-next", "vp-next"),
        Icon::SkipForward,
        How::ghost(state.opened),
    ) {
        out.push(VideoCmd::new("video_player.seek_by", json!({ "seconds": FRAME })));
    }
}

/// The time text and the seek bar, which takes the room the other parts leave.
fn render_seek(ui: &mut Ui, look: &Look<'_>, state: &PlayerState, out: &mut Vec<VideoCmd>) {
    let text = format!(
        "{} / {}",
        format_trim_time(state.time),
        format_trim_time(state.length)
    );
    render_mono(ui, look.theme, "vp-time", &text);
    // Mute, the volume bar and Fullscreen follow, each a gap away
    let after = BAR_GAP + H_SM + BAR_GAP + VOLUME_WIDTH + BAR_GAP + H_SM;
    let spec = SliderSpec {
        id: "vp-seek",
        label: &look.i18n.tr("vp-seek"),
        min: 0.0,
        max: seek_max(state.length),
        step: 0.01,
        suffix: "",
        show_value: false,
        enabled: state.opened,
        width: (ui.available_width() - after).max(40.0),
    };
    let mut value = state.time;
    // Dragging the bar seeks to the new position
    if slider_row(ui, look.theme, &spec, &mut value).changed() {
        out.push(VideoCmd::new("video_player.seek_to", json!({ "seconds": value })));
    }
}

/// Mute, the volume bar and Fullscreen.
fn render_sound(ui: &mut Ui, look: &Look<'_>, state: &PlayerState, out: &mut Vec<VideoCmd>) {
    // Mute or unmute; a muted player shows the button on
    let (icon, key) = get_mute(state.muted);
    let mute = How::ghost(state.opened).on(state.muted);
    // A click toggles the sound
    if render_icon_push(ui, look, ("vp-mute", key), icon, mute) {
        out.push(VideoCmd::new("video_player.toggle_mute", json!({})));
    }
    let spec = SliderSpec {
        id: "vp-volume",
        label: &look.i18n.tr("vp-volume"),
        min: 0.0,
        max: 1.0,
        step: 0.05,
        suffix: "",
        show_value: false,
        enabled: true,
        width: VOLUME_WIDTH,
    };
    let mut volume = state.volume;
    // Dragging the volume bar sets the volume
    if slider_row(ui, look.theme, &spec, &mut volume).changed() {
        out.push(VideoCmd::new(
            "video_player.set_volume",
            json!({ "volume": volume }),
        ));
    }
    // Enter or leave fullscreen
    let (icon, key) = get_fullscreen(state.fullscreen);
    // A click toggles fullscreen
    if render_icon_push(ui, look, ("vp-fullscreen", key), icon, How::ghost(true)) {
        out.push(VideoCmd::new("video_player.toggle_fullscreen", json!({})));
    }
}

/// The pill over the foot of the stage: the controls in one row.
fn render_bar(
    ui: &mut Ui,
    look: &Look<'_>,
    (state, stage): (&PlayerState, Rect),
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    // The bar is 24 px from the sides and 18 px above the foot; it is placed from the bottom up
    let area = Rect::from_min_max(
        pos2(stage.left() + BAR_SIDE, stage.top()),
        pos2(stage.right() - BAR_SIDE, stage.bottom() - BAR_FOOT),
    );
    let builder = UiBuilder::new()
        .max_rect(area)
        .layout(Layout::bottom_up(Align::Min));
    ui.scope_builder(builder, |ui| {
        capsule_frame(look.theme).inner_margin(BAR_PAD).show(ui, |ui| {
            // The pill spans the width the stage gives it
            ui.set_width(ui.available_width());
            render_row(ui, (H_SM, BAR_GAP), |ui| {
                render_transport(ui, look, state, host, out);
                render_seek(ui, look, state, out);
                render_sound(ui, look, state, out);
            });
        });
    });
}

/// Runs the probe and the frame decode when the host has a decoder.
fn update_decoder(
    form: &mut PlayerUi,
    state: &PlayerState,
    host: &dyn VideoHost,
    ctx: &egui::Context,
    out: &mut Vec<VideoCmd>,
) {
    // The decoder exists only in builds that have one
    if let Some(source) = host.frames() {
        render_decoder_update(form, state, &source, ctx, out);
    }
}

/// The probe and the frame decode of one frame, against the host's decoder.
fn render_decoder_update(
    form: &mut PlayerUi,
    state: &PlayerState,
    source: &Arc<dyn FrameSource>,
    ctx: &egui::Context,
    out: &mut Vec<VideoCmd>,
) {
    update_probe(form, state, source, ctx, out);
    update_frame(form, state, source, ctx);
}

/// The whole window; returns the commands the user asked for.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut PlayerUi,
    state: &PlayerState,
    host: &dyn VideoHost,
) -> Vec<VideoCmd> {
    // Keys, playback ticks and the decoder run before the drawing
    let pressed = ui.input(read_pressed);
    let dt = f64::from(ui.input(|i| i.unstable_dt));
    let mut out = get_key_commands(&pressed, host);
    // A file dropped on the window opens like the Open button
    let dropped: Vec<std::path::PathBuf> = ui.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .collect()
    });
    out.extend(get_drop_commands(&dropped));
    out.extend(get_tick_commands(dt, form, state));
    update_decoder(form, state, host, ui.ctx(), &mut out);
    // The black stage covers the window; the picture and the bar are drawn over it
    let stage = ui.available_rect_before_wrap();
    ui.painter().rect_filled(stage, 0.0, STAGE);
    render_video(ui, look, form, (state, stage));
    render_bar(ui, look, (state, stage), host, &mut out);
    out
}

/// The shell content of the player window.
pub struct VideoPlayerWindow {
    seen_opens: std::sync::atomic::AtomicU64,
    host: Arc<dyn VideoHost>,
    form: PlayerUi,
    titled: Option<String>,
    fullscreen: bool,
}

impl VideoPlayerWindow {
    /// A window over the host.
    pub fn new(host: Arc<dyn VideoHost>) -> Self {
        Self {
            seen_opens: std::sync::atomic::AtomicU64::new(0),
            host,
            form: PlayerUi::default(),
            titled: None,
            fullscreen: false,
        }
    }

    /// Keeps the OS window's title and fullscreen mode in step with the state.
    fn sync_viewport(&mut self, ctx: &egui::Context, state: &PlayerState) {
        // The title follows the file
        if self.titled != state.file {
            self.render_title_change(ctx, state);
        }
        // Fullscreen follows the state
        if self.fullscreen != state.fullscreen {
            self.render_fullscreen_change(ctx, state);
        }
    }

    /// Remembers the new file and puts its name in the OS window's title.
    fn render_title_change(&mut self, ctx: &egui::Context, state: &PlayerState) {
        self.titled.clone_from(&state.file);
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(window_title(state.file.as_deref())));
    }

    /// Remembers the new mode and asks the OS window to enter or leave fullscreen.
    fn render_fullscreen_change(&mut self, ctx: &egui::Context, state: &PlayerState) {
        self.fullscreen = state.fullscreen;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(state.fullscreen));
    }
}

impl WindowContent for VideoPlayerWindow {
    /// The frame on the graphics card goes; the next frame decodes the current time again.
    fn on_release(&mut self, _ctx: &egui::Context) {
        self.form.feed.release();
    }

    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let state = cx.view.get::<PlayerState>().cloned().unwrap_or_default();
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let host = Arc::clone(&self.host);
        // The stage draws straight on the window's area, with no margin of its own
        let commands = render_window(ui, &look, &mut self.form, &state, &*host);
        self.sync_viewport(ui.ctx(), &state);
        schedule_repaint(ui.ctx(), &state);
        // Every asked command becomes an intent
        for command in commands {
            cx.intents.push(Intent::Run(
                sx_kernel::Request::new(command.id, sx_contracts::origin::Origin::Ui).params(command.params),
            ));
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let opens = view.get::<PlayerState>().map_or(0, |s| s.opens);
        // A request opens the window once; otherwise the user decides
        if opens > self.seen_opens.swap(opens, std::sync::atomic::Ordering::SeqCst) {
            Some(true)
        } else {
            None
        }
    }
}
