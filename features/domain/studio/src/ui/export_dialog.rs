//! The export dialog (S-STU-18): what the file is like, how large it becomes, how far it is and what came out.
//!
//! Original: none (deviation X19, plan v8 U-41 and U-42).

use super::{Look, StudioCmd};
use crate::StudioState;
use crate::gif::Shrunk;
use crate::jobs::{ExportShared, ExportStatus};
use crate::timeline_model::total_of;
use egui::{RichText, Ui, accesskit};
use serde_json::json;
use std::path::Path;
use sx_contracts::message::MessageArg;
use sx_studio_model::{
    EncodingMode, ExportFormat, ExportPrefs, GIF_FPS, GifSize, Project, Resolution, VIDEO_FPS, typed_size,
};
use sx_studio_scene::canvas_size;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{SPACE_8, SPACE_12};
use sx_ui_kit::widgets::{
    ButtonVariant, ConfirmButton, NumberFieldSpec, OverlayCardSpec, SegmentSpec, TileTone, field,
    footer_buttons, number_field, overlay_card, progress_bar, segmented_choice, switch_row,
};

/// Width of the card.
const WIDTH: f32 = 460.0;
/// Bytes of a megabyte as the system's file manager counts them.
const MEGABYTE: f64 = 1_000_000.0;

/// What is exported.
pub struct ExportSource<'a> {
    /// The open project.
    pub project: &'a Project,
    /// Width and height of the recording.
    pub size: (u32, u32),
    /// Length of the recording.
    pub source_ms: i64,
    /// The recording has sound.
    pub has_sound: bool,
    /// The running or the last export.
    pub shared: &'a ExportShared,
}

/// One text of the catalog.
fn text(look: &Look<'_>, key: &str) -> String {
    look.i18n.tr(key)
}

/// A size in megabytes, small files in kilobytes.
pub fn get_size_text(bytes: u64) -> String {
    let bytes = bytes as f64;
    // Below a tenth of a megabyte the number would be zero
    if bytes < MEGABYTE / 10.0 {
        format!("{:.0} KB", bytes / 1000.0)
    } else {
        format!("{:.1} MB", bytes / MEGABYTE)
    }
}

/// A labelled row of choices; `true` after another one was picked.
fn render_choice<T: Copy + PartialEq>(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, key): (&str, &str),
    offers: &[(T, &str, String)],
    value: &mut T,
) -> bool {
    let specs: Vec<SegmentSpec<'_>> = offers
        .iter()
        .map(|(_, id, label)| SegmentSpec {
            id,
            label,
            icon: None,
            enabled: true,
        })
        .collect();
    // A value that is not offered selects nothing
    let mut chosen = offers
        .iter()
        .position(|(offer, ..)| offer == value)
        .unwrap_or(offers.len());
    let label = text(look, key);
    let changed = field(ui, look.theme, &label, None, |ui| {
        segmented_choice(ui, look.theme, id, &label, &specs, &mut chosen)
    });
    // Only a click changes it
    if let Some((offer, ..)) = offers.get(chosen).filter(|_| changed) {
        *value = *offer;
    }
    changed
}

/// The pictures per second.
fn render_rate(ui: &mut Ui, look: &Look<'_>, offers: &[u32], value: &mut u32) -> bool {
    let ids: Vec<String> = offers.iter().map(|fps| format!("s-stu-18-fps-{fps}")).collect();
    let offers: Vec<(u32, &str, String)> = offers
        .iter()
        .zip(&ids)
        .map(|(fps, id)| (*fps, id.as_str(), fps.to_string()))
        .collect();
    render_choice(ui, look, ("s-stu-18-fps", "studio-export-fps"), &offers, value)
}

/// Both sides of a typed size; the other one follows the shape of the picture.
fn render_custom(ui: &mut Ui, look: &Look<'_>, prefs: &mut ExportPrefs, canvas: (u32, u32)) -> bool {
    let mut changed = false;
    let sides = [
        ("s-stu-18-width", "studio-crop-width", prefs.custom.0),
        ("s-stu-18-height", "studio-crop-height", prefs.custom.1),
    ];
    // Width, then height
    for (side, (id, key, now)) in sides.into_iter().enumerate() {
        let label = text(look, key);
        let mut value = f64::from(now);
        let edited = field(ui, look.theme, &label, None, |ui| {
            let spec = NumberFieldSpec {
                id,
                label: &label,
                min: 2.0,
                max: 8192.0,
                step: 1.0,
                enabled: true,
                width: ui.available_width(),
                suffix: Some("px"),
            };
            number_field(ui, look.theme, &spec, &mut value).changed()
        });
        // The typed side stays as it was typed
        if edited {
            prefs.custom = typed_size(side, value as u32, canvas);
        }
        changed |= edited;
    }
    changed
}

/// Why the typed size cannot be used.
fn render_invalid(ui: &mut Ui, look: &Look<'_>) {
    let response = ui.colored_label(look.theme.palette().error, text(look, "studio-export-invalid"));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "s-stu-18-invalid");
}

/// The size of the pictures and about how large the file becomes.
fn render_outcome(ui: &mut Ui, look: &Look<'_>, id: &str, (key, value): (&str, &str)) {
    let line = look
        .i18n
        .tr_args(key, &[("value", MessageArg::from(value))], None);
    let response = ui.label(RichText::new(line).color(look.theme.palette().text_secondary));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, id);
}

/// The choices of an MP4.
fn render_video(ui: &mut Ui, look: &Look<'_>, source: &ExportSource<'_>, prefs: &mut ExportPrefs) -> bool {
    let frame = &source.project.editor.frame;
    let canvas = canvas_size(frame, source.size, None);
    let sizes = [
        (Resolution::Fhd, "s-stu-18-fhd", "FHD".to_owned()),
        (Resolution::Qhd, "s-stu-18-qhd", "QHD".to_owned()),
        (Resolution::Uhd, "s-stu-18-uhd", "4K".to_owned()),
        (
            Resolution::Original,
            "s-stu-18-original",
            text(look, "studio-export-original"),
        ),
        (
            Resolution::Custom,
            "s-stu-18-custom",
            text(look, "studio-export-custom"),
        ),
    ];
    let head = ("s-stu-18-size", "studio-export-resolution");
    let mut changed = render_choice(ui, look, head, &sizes, &mut prefs.resolution);
    // Only a typed size has fields
    if prefs.resolution == Resolution::Custom {
        changed |= render_custom(ui, look, prefs, canvas);
    }
    changed |= render_rate(ui, look, &VIDEO_FPS, &mut prefs.fps);
    let modes = [
        (
            EncodingMode::Fast,
            "s-stu-18-fast",
            text(look, "studio-export-fast"),
        ),
        (
            EncodingMode::Balanced,
            "s-stu-18-balanced",
            text(look, "studio-export-balanced"),
        ),
        (
            EncodingMode::Quality,
            "s-stu-18-quality",
            text(look, "studio-export-quality"),
        ),
    ];
    changed |= render_choice(
        ui,
        look,
        ("s-stu-18-mode", "studio-export-mode"),
        &modes,
        &mut prefs.mode,
    );
    let captions = text(look, "studio-export-captions");
    changed |= switch_row(
        ui,
        look.theme,
        "s-stu-18-captions",
        &captions,
        &mut prefs.captions,
        true,
    )
    .clicked();
    // A wrong size has no outcome
    if prefs.is_valid() {
        render_video_outcome(ui, look, source, prefs);
    } else {
        render_invalid(ui, look);
    }
    changed
}

/// What the choices of an MP4 lead to.
fn render_video_outcome(ui: &mut Ui, look: &Look<'_>, source: &ExportSource<'_>, prefs: &ExportPrefs) {
    let editor = &source.project.editor;
    let size = canvas_size(&editor.frame, source.size, prefs.resolution.longest(prefs.custom));
    let has_sound = source.has_sound || !editor.audio.is_empty();
    let bytes = prefs.estimate(size, total_of(editor, source.source_ms), has_sound);
    // Both lines are guesses from the choices, before anything is written
    let pixels = format!("{} × {}", size.0, size.1);
    render_outcome(ui, look, "s-stu-18-output", ("studio-export-output", &pixels));
    let bytes = get_size_text(bytes);
    render_outcome(ui, look, "s-stu-18-estimate", ("studio-export-estimate", &bytes));
}

/// The choices of a GIF.
fn render_gif(ui: &mut Ui, look: &Look<'_>, source: &ExportSource<'_>, prefs: &mut ExportPrefs) -> bool {
    let mut changed = render_rate(ui, look, &GIF_FPS, &mut prefs.gif_fps);
    let sizes = [
        (GifSize::Medium, "s-stu-18-gif-medium", "720p".to_owned()),
        (GifSize::Large, "s-stu-18-gif-large", "1080p".to_owned()),
        (
            GifSize::Original,
            "s-stu-18-gif-original",
            text(look, "studio-export-original"),
        ),
    ];
    changed |= render_choice(
        ui,
        look,
        ("s-stu-18-gif-size", "studio-export-height"),
        &sizes,
        &mut prefs.gif_size,
    );
    // Two switches
    for (id, key, on) in [
        ("s-stu-18-loop", "studio-export-loop", &mut prefs.gif_loop),
        (
            "s-stu-18-optimize",
            "studio-export-optimize",
            &mut prefs.gif_optimize,
        ),
    ] {
        changed |= switch_row(ui, look.theme, id, &text(look, key), on, true).clicked();
    }
    ui.label(
        RichText::new(text(look, "studio-export-optimize-hint")).color(look.theme.palette().text_secondary),
    );
    let frame = &source.project.editor.frame;
    let longest = prefs.gif_size.longest(canvas_size(frame, source.size, None));
    let size = canvas_size(frame, source.size, Some(longest));
    let pixels = format!("{} × {}", size.0, size.1);
    render_outcome(ui, look, "s-stu-18-output", ("studio-export-output", &pixels));
    changed
}

/// Every choice; the command that keeps them after a change.
fn render_choices(
    ui: &mut Ui,
    look: &Look<'_>,
    source: &ExportSource<'_>,
    mut prefs: ExportPrefs,
) -> Option<StudioCmd> {
    let formats = [
        (ExportFormat::Mp4, "s-stu-18-mp4", "MP4".to_owned()),
        (ExportFormat::Gif, "s-stu-18-gif", "GIF".to_owned()),
    ];
    let head = ("s-stu-18-format", "studio-export-format");
    let mut changed = render_choice(ui, look, head, &formats, &mut prefs.format);
    // Each format has its own choices
    changed |= match prefs.format {
        ExportFormat::Mp4 => render_video(ui, look, source, &mut prefs),
        ExportFormat::Gif => render_gif(ui, look, source, &mut prefs),
    };
    changed.then(|| StudioCmd::new("studio.export_choose", json!({ "prefs": prefs })))
}

/// How far the export is.
fn render_progress(ui: &mut Ui, look: &Look<'_>, shared: &ExportShared) {
    let progress = shared.progress();
    // Before the first picture nobody knows the total
    let share = (progress.total > 0).then(|| progress.done as f32 / progress.total as f32);
    let percent = format!("{:.0} %", share.unwrap_or_default() * 100.0);
    render_outcome(ui, look, "s-stu-18-percent", ("studio-export-running", &percent));
    let width = ui.available_width();
    progress_bar(ui, look.theme, "s-stu-18-progress", share, width);
}

/// What the smaller GIF saved.
pub fn get_shrunk_text(look: &Look<'_>, shrunk: Shrunk) -> String {
    let percent = shrunk.percent();
    // One text per ending
    if shrunk.failed {
        text(look, "studio-export-shrink-failed")
    } else if percent == 0 {
        text(look, "studio-export-shrink-none")
    } else {
        let saved = get_size_text(shrunk.before.saturating_sub(shrunk.after));
        let args = [
            ("size", MessageArg::from(saved.as_str())),
            ("percent", MessageArg::from(percent.to_string().as_str())),
        ];
        look.i18n.tr_args("studio-export-shrunk", &args, None)
    }
}

/// The finished file.
fn render_done(ui: &mut Ui, look: &Look<'_>, shared: &ExportShared) {
    let (output, shrunk) = shared.result();
    let path = output.unwrap_or_default();
    let name = Path::new(&path).file_name().unwrap_or_default().to_string_lossy();
    render_outcome(ui, look, "s-stu-18-done", ("studio-export-done", &name));
    // Only a GIF that should become smaller has this line
    if let Some(shrunk) = shrunk {
        render_shrunk(ui, look, shrunk);
    }
}

/// What the smaller GIF saved.
fn render_shrunk(ui: &mut Ui, look: &Look<'_>, shrunk: Shrunk) {
    let response = ui.label(get_shrunk_text(look, shrunk));
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "s-stu-18-shrunk");
}

/// Why there is no file.
fn render_failure(ui: &mut Ui, look: &Look<'_>, shared: &ExportShared) {
    let why = shared.failure().unwrap_or_default();
    let line = format!("{} {why}", text(look, "studio-export-failed"));
    let response = ui.colored_label(look.theme.palette().error, line);
    sx_ui_kit::a11y::annotate(ui.ctx(), &response, "s-stu-18-failed");
}

/// The end of the last export.
fn render_ending(ui: &mut Ui, look: &Look<'_>, state: &StudioState, shared: &ExportShared) {
    // Nothing to say about one that was never started or was stopped by the user
    match state.export {
        ExportStatus::Done => render_done(ui, look, shared),
        ExportStatus::Failed => render_failure(ui, look, shared),
        ExportStatus::Idle | ExportStatus::Running | ExportStatus::Cancelled => {}
    }
}

/// Draws the dialog over the editor.
pub fn render_export(
    ui: &mut Ui,
    look: &Look<'_>,
    state: &StudioState,
    source: &ExportSource<'_>,
) -> Vec<StudioCmd> {
    let (title, close) = (text(look, "studio-export"), text(look, "studio-keys-close"));
    let spec = OverlayCardSpec {
        id: "s-stu-18",
        title: &title,
        width: WIDTH,
        icon: Icon::Video,
        tone: TileTone::Accent,
        subtitle: None,
        head: true,
        close_id: Some("s-stu-18-close"),
        close_label: &close,
        dismissable: true,
        role: accesskit::Role::Dialog,
        child_focus: false,
    };
    let running = state.export == ExportStatus::Running;
    let labels = ["studio-export-stop", "studio-export-save", "studio-export-run"].map(|key| text(look, key));
    let [stop, save, run] = labels.each_ref();
    let button = |id, label, variant| ConfirmButton {
        id,
        label,
        variant,
        icon: None,
    };
    // One that runs can only be stopped
    let buttons = if running {
        vec![button("s-stu-18-stop", stop, ButtonVariant::Default)]
    } else {
        vec![
            button("s-stu-18-save", save, ButtonVariant::Default),
            button("s-stu-18-run", run, ButtonVariant::Primary),
        ]
    };
    let mut out = Vec::new();
    let shown = overlay_card(
        ui.ctx(),
        look.theme,
        &spec,
        |ui, _| {
            ui.spacing_mut().item_spacing.y = SPACE_12;
            // The choices of a running export are made
            if running {
                render_progress(ui, look, source.shared);
            } else {
                out.extend(render_choices(ui, look, source, state.export_prefs));
            }
            render_ending(ui, look, state, source.shared);
            ui.add_space(SPACE_8);
        },
        |ui, opened| footer_buttons(ui, look.theme, &buttons, None, opened),
    );
    out.extend(
        shown
            .foot
            .and_then(|index| get_answer(index, running, state.export_prefs)),
    );
    // The export goes on without the dialog
    if shown.close || shown.cancelled {
        out.push(StudioCmd::new("studio.export_dialog", json!({ "open": false })));
    }
    out
}

/// What a button of the foot asks for.
fn get_answer(index: usize, running: bool, prefs: ExportPrefs) -> Option<StudioCmd> {
    // The only button of a running export
    if running {
        return Some(StudioCmd::new("studio.export_cancel", json!({})));
    }
    let prefs = ExportPrefs {
        run_tasks: index == 1,
        ..prefs
    };
    // The message under the fields says what is wrong
    prefs
        .is_valid()
        .then(|| StudioCmd::new("studio.export", json!({ "prefs": prefs })))
}
