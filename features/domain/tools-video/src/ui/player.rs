//! The video player window (S-TOOL-17).
//!
//! Original: `VideoPlayerWindow`. Ported from: `$TS packages/ui-dom/src/tools/video-player/video-player-window.tsx`.
//! The `$TS` window wraps a media element; here frames come from the host's [`FrameSource`] (FFmpeg frame extraction
//! through the process seam, decision OI-B2). Sound is not played (see handoff B-39).

use super::host::{Frame, FrameSource, PickKind, VideoHost};
use super::{Look, VideoCmd};
use crate::player::{FRAME, PlayerState, SEEK_STEP, VOLUME_STEP, seek_max, window_title};
use egui::{ColorImage, Key, TextureHandle, TextureOptions, Ui};
use serde_json::json;
use std::sync::{Arc, Mutex};
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_data::video::format_trim_time;
use sx_ui_kit::widgets::{ButtonVariant, SliderSpec, button, slider};

/// What the decoding threads hand back.
#[derive(Default)]
struct Slot {
    /// The length the probe found.
    length: Option<f64>,
    /// A decoded frame not yet on the screen.
    frame: Option<Frame>,
    /// A frame is being decoded.
    busy: bool,
}

/// The window's own data: decoder results, the picture and the playback clock.
#[derive(Default)]
pub struct PlayerUi {
    slot: Arc<Mutex<Slot>>,
    texture: Option<TextureHandle>,
    probed: Option<String>,
    shown: Option<(String, i64)>,
    clock: f64,
}

/// Milliseconds of a time, the key of a frame.
fn millis(seconds: f64) -> i64 {
    (seconds * 1000.0).round() as i64
}

/// Locks the slot even after a panicked decoder.
fn lock(slot: &Mutex<Slot>) -> std::sync::MutexGuard<'_, Slot> {
    slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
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
    ctx: egui::Context,
    out: &mut Vec<VideoCmd>,
) {
    // A new file needs its length
    if state.opened && form.probed != state.file {
        form.probed.clone_from(&state.file);
        form.shown = None;
        let path = state.file.clone().unwrap_or_default();
        let (slot, source, ctx) = (Arc::clone(&form.slot), Arc::clone(source), ctx.clone());
        std::thread::spawn(move || {
            let length = source.length(&path).unwrap_or(0.0);
            lock(&slot).length = Some(length);
            ctx.request_repaint();
        });
    }
    // The probe's answer goes to the kernel once
    if let Some(length) = lock(&form.slot).length.take() {
        out.push(VideoCmd::new("video_player.loaded", json!({ "length": length })));
    }
}

/// Decodes the frame of the current time when it is not the one on the screen.
fn update_frame(form: &mut PlayerUi, state: &PlayerState, source: &Arc<dyn FrameSource>, ctx: egui::Context) {
    // A finished frame becomes the picture
    if let Some(frame) = lock(&form.slot).frame.take() {
        let image = ColorImage::from_rgba_unmultiplied([frame.width, frame.height], &frame.rgba);
        form.texture = Some(ctx.load_texture("video-frame", image, TextureOptions::LINEAR));
    }
    let key = (state.file.clone().unwrap_or_default(), millis(state.time));
    // One decode at a time, only for a time not shown yet
    if state.opened && form.shown.as_ref() != Some(&key) && !lock(&form.slot).busy {
        lock(&form.slot).busy = true;
        form.shown = Some(key.clone());
        let (slot, source, ctx) = (Arc::clone(&form.slot), Arc::clone(source), ctx.clone());
        std::thread::spawn(move || {
            let frame = source.frame(&key.0, key.1 as f64 / 1000.0);
            let mut guard = lock(&slot);
            guard.frame = frame;
            guard.busy = false;
            ctx.request_repaint();
        });
    }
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
fn render_video(ui: &mut Ui, look: &Look<'_>, form: &PlayerUi, state: &PlayerState) {
    // Without a video the window invites opening one
    if state.opened {
        render_opened(ui, look, form, state);
    } else {
        render_invitation(ui, look);
    }
}

/// The hint before a video is open.
fn render_invitation(ui: &mut Ui, look: &Look<'_>) {
    let hint = ui.label(look.i18n.tr("vp-empty"));
    sx_ui_kit::a11y::annotate(ui.ctx(), &hint, "vp-empty");
}

/// The frame of an open video and the loading hint.
fn render_opened(ui: &mut Ui, look: &Look<'_>, form: &PlayerUi, state: &PlayerState) {
    // A decoded frame is drawn, else an empty box stands for it
    match &form.texture {
        Some(texture) => render_picture(ui, texture),
        None => render_placeholder(ui),
    }
    // The loading hint shows until the length is known
    if state.loading {
        render_loading(ui, look);
    }
}

/// The loading hint.
fn render_loading(ui: &mut Ui, look: &Look<'_>) {
    let loading = ui.label(look.i18n.tr("vp-loading"));
    sx_ui_kit::a11y::annotate(ui.ctx(), &loading, "vp-loading");
}

/// The decoded frame, fitted to the width.
fn render_picture(ui: &mut Ui, texture: &TextureHandle) {
    let width = ui.available_width();
    let response = ui.add(
        egui::Image::new(texture)
            .max_width(width)
            .maintain_aspect_ratio(true),
    );
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "vp-video");
}

/// The box shown before the first frame arrived.
fn render_placeholder(ui: &mut Ui) {
    let response = ui.label("");
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "vp-video");
}

/// A control-bar button.
fn render_tool(ui: &mut Ui, look: &Look<'_>, id: &str, label_key: &str, enabled: bool) -> bool {
    button(
        ui,
        look.theme,
        id,
        &look.i18n.tr(label_key),
        ButtonVariant::Toolbar,
        false,
        enabled,
    )
    .clicked()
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
    if render_tool(ui, look, "vp-open", "vp-open", true) {
        out.extend(get_open_commands(host));
    }
    // One frame back
    if render_tool(ui, look, "vp-prev", "vp-prev", state.opened) {
        out.push(VideoCmd::new(
            "video_player.seek_by",
            json!({ "seconds": -FRAME }),
        ));
    }
    // Branch on the current state
    let play_key = if state.playing {
        "vp-pause"
    } else {
        "vp-play-label"
    };
    // Play or pause
    if render_tool(ui, look, "vp-play", play_key, state.opened) {
        out.push(VideoCmd::new("video_player.toggle", json!({})));
    }
    // One frame forward
    if render_tool(ui, look, "vp-next", "vp-next", state.opened) {
        out.push(VideoCmd::new("video_player.seek_by", json!({ "seconds": FRAME })));
    }
}

/// The time text and the seek bar.
fn render_seek(ui: &mut Ui, look: &Look<'_>, state: &PlayerState, out: &mut Vec<VideoCmd>) {
    let text = format!(
        "{} / {}",
        format_trim_time(state.time),
        format_trim_time(state.length)
    );
    let label = ui.label(text);
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, "vp-time");
    let spec = SliderSpec {
        id: "vp-seek",
        label: &look.i18n.tr("vp-seek"),
        min: 0.0,
        max: seek_max(state.length),
        step: 0.01,
        suffix: "",
        show_value: false,
        enabled: state.opened,
        width: 260.0,
    };
    let mut value = state.time;
    // Dragging the bar seeks to the new position
    if slider(ui, look.theme, &spec, &mut value).changed() {
        out.push(VideoCmd::new("video_player.seek_to", json!({ "seconds": value })));
    }
}

/// Mute, the volume bar and Fullscreen.
fn render_sound(ui: &mut Ui, look: &Look<'_>, state: &PlayerState, out: &mut Vec<VideoCmd>) {
    // Branch on the current state
    let mute_key = if state.muted { "vp-unmute" } else { "vp-mute" };
    // Mute or unmute
    if render_tool(ui, look, "vp-mute", mute_key, state.opened) {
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
        width: 100.0,
    };
    let mut volume = state.volume;
    // Dragging the volume bar sets the volume
    if slider(ui, look.theme, &spec, &mut volume).changed() {
        out.push(VideoCmd::new(
            "video_player.set_volume",
            json!({ "volume": volume }),
        ));
    }
    // Branch on the current state
    let screen_key = if state.fullscreen {
        "vp-exit-fullscreen"
    } else {
        "vp-fullscreen"
    };
    // Enter or leave fullscreen
    if render_tool(ui, look, "vp-fullscreen", screen_key, true) {
        out.push(VideoCmd::new("video_player.toggle_fullscreen", json!({})));
    }
}

/// Runs the probe and the frame decode when the host has a decoder.
fn update_decoder(
    form: &mut PlayerUi,
    state: &PlayerState,
    host: &dyn VideoHost,
    ctx: egui::Context,
    out: &mut Vec<VideoCmd>,
) {
    // The decoder exists only in builds that have one
    if let Some(source) = host.frames() {
        update_probe(form, state, &source, ctx.clone(), out);
        update_frame(form, state, &source, ctx);
    }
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
    update_decoder(form, state, host, ui.ctx().clone(), &mut out);
    ui.vertical(|ui| {
        render_video(ui, look, form, state);
        ui.horizontal(|ui| {
            render_transport(ui, look, state, host, &mut out);
            render_seek(ui, look, state, &mut out);
            render_sound(ui, look, state, &mut out);
        });
    });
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
    fn sync_viewport(&mut self, ctx: egui::Context, state: &PlayerState) {
        // The title follows the file
        if self.titled != state.file {
            self.titled.clone_from(&state.file);
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(window_title(state.file.as_deref())));
        }
        // Fullscreen follows the state
        if self.fullscreen != state.fullscreen {
            self.fullscreen = state.fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(state.fullscreen));
        }
    }
}

impl WindowContent for VideoPlayerWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let state = cx.view.get::<PlayerState>().cloned().unwrap_or_default();
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let host = Arc::clone(&self.host);
        let commands = egui::CentralPanel::default()
            .show(ui, |ui| render_window(ui, &look, &mut self.form, &state, &*host))
            .inner;
        self.sync_viewport(ui.ctx().clone(), &state);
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
