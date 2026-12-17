//! The animated GIF maker window (S-TOOL-18).
//!
//! Original: `AnimatedGifCreatorForm`. Ported from: `$TS packages/ui-dom/src/tools/gif-maker/gif-maker-window.tsx`.
//! The animated preview picture is not drawn (see handoff B-39); the preview box reports whether frames exist.

use super::host::{PickKind, VideoHost};
use super::parts::{
    How, Stage, render_heading, render_hint, render_icon_push, render_push, render_row, render_section,
    render_small, render_stage, render_wide_push,
};
use super::{Look, VideoCmd};
use crate::gif::{GifState, MakerStatusView};
use egui::{Align, Layout, Ui, vec2};
use serde_json::json;
use std::sync::Arc;
use sx_contracts::message::MessageArg;
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_data::gif::{GIF_DELAY_RANGE, GIF_REPEAT_RANGE, can_create_gif, gif_preview_summary};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::H_SM;
use sx_ui_kit::widgets::{
    ListRow, NumberFieldSpec, Pane, TextFieldSpec, TextKind, ToggleKind, ToolPart, ToolSpec, badge, field,
    inset_filling_list_box, number_field, text_field, toggle, tool_frame, tool_row,
};

/// The left column: the list's buttons, the list and its hint (`.tool-side.tool-gif-list`).
const LEFT: Pane = Pane {
    width: 270.0,
    pad: 12,
    gap: 12.0,
};
/// The middle: the preview (`.tool-main`).
const MAIN: Pane = Pane {
    width: 0.0,
    pad: 16,
    gap: 8.0,
};
/// The right column: the two cards and Create (`.tool-side.tool-gif-options`).
const RIGHT: Pane = Pane {
    width: 320.0,
    pad: 16,
    gap: 12.0,
};
/// The space between the buttons of the list's row (`.h.g6`).
const LIST_GAP: f32 = 6.0;
/// The room the hint under the list takes: its 18 px line and the gap above it.
const HINT_ROOM: f32 = 18.0 + 12.0;
/// The height of the preview's heading row (the badge is the tallest part).
const HEADER_ROW: f32 = 22.0;
/// The space between the parts of the heading row.
const HEADER_GAP: f32 = 8.0;
/// The width of a number box (`.w-sm`).
const SM_WIDTH: f32 = 110.0;

/// The window's own data: the selected row and the boxes while they are edited.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MakerUi {
    /// The selected row.
    pub selected: Option<usize>,
    /// The output box.
    pub output: String,
    /// The output the box was last set from.
    shown_output: String,
}

impl MakerUi {
    /// Takes the kernel's output path into the box when it changed there.
    pub fn sync(&mut self, state: &GifState) {
        // Only a change in the kernel overwrites what the user is typing
        if self.shown_output != state.maker_output {
            self.output.clone_from(&state.maker_output);
            self.shown_output.clone_from(&state.maker_output);
        }
        // A selection past the end of a shorter list is dropped
        if self.selected.is_some_and(|i| i >= state.images.len()) {
            self.selected = None;
        }
    }
}

/// The file name of a path.
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The status line for a state.
fn status_text(look: &Look<'_>, state: &GifState) -> String {
    // One message per state
    match &state.maker_status {
        MakerStatusView::Idle => String::new(),
        MakerStatusView::Creating => look.i18n.tr("gm-status-creating"),
        MakerStatusView::Created => look.i18n.tr("gm-status-created"),
        MakerStatusView::Failed { message } => look.i18n.tr_args(
            "gm-status-failed",
            &[("message", MessageArg::Text(message.clone()))],
            None,
        ),
    }
}

/// The commands of Add: the picked images and a fresh preview; nothing when the picker was cancelled.
fn get_add_commands(host: &dyn VideoHost) -> Vec<VideoCmd> {
    let paths = host.pick_images();
    // A cancelled picker adds nothing
    if paths.is_empty() {
        return Vec::new();
    }
    vec![
        VideoCmd::new("gif_tools.add_images", json!({ "paths": paths })),
        VideoCmd::new("gif_tools.preview", json!({})),
    ]
}

/// The commands of Remove: drops the selected row and refreshes the preview.
fn get_remove_commands(form: &mut MakerUi) -> Vec<VideoCmd> {
    // Nothing selected, nothing to remove
    let Some(index) = form.selected.take() else {
        return Vec::new();
    };
    vec![
        VideoCmd::new("gif_tools.remove_image", json!({ "index": index })),
        VideoCmd::new("gif_tools.preview", json!({})),
    ]
}

/// The commands of a move of the selected row by `direction` (-1 up, 1 down); the selection follows the row.
fn get_move_commands(form: &mut MakerUi, direction: i8) -> Vec<VideoCmd> {
    // Nothing selected, nothing to move
    let Some(index) = form.selected else {
        return Vec::new();
    };
    form.selected = Some(index.saturating_add_signed(isize::from(direction)));
    vec![VideoCmd::new(
        "gif_tools.move_image",
        json!({ "index": index, "direction": direction }),
    )]
}

/// Whether a row is selected and the list is not being made into a GIF.
fn can_remove(form: &MakerUi, state: &GifState) -> bool {
    form.selected.is_some() && !state.creating
}

/// Whether the selected row can move one place up.
fn can_move_up(form: &MakerUi, state: &GifState) -> bool {
    form.selected.is_some_and(|i| i > 0) && !state.creating
}

/// Whether the selected row can move one place down.
fn can_move_down(form: &MakerUi, state: &GifState) -> bool {
    let last = state.images.len().saturating_sub(1);
    form.selected.is_some_and(|i| i < last) && !state.creating
}

/// The count text, in the muted ink.
fn render_count(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    let args = [("n", MessageArg::Text(state.images.len().to_string()))];
    let text = look.i18n.tr_args("gm-count", &args, None);
    render_small(ui, "gm-count", &text, look.theme.palette().text_secondary);
}

/// Add, Remove, the two move buttons and the count.
fn render_toolbar(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut MakerUi,
    state: &GifState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    let add_enabled = !state.creating;
    let remove_enabled = can_remove(form, state);
    let up_enabled = can_move_up(form, state);
    let down_enabled = can_move_down(form, state);
    render_row(ui, (H_SM, LIST_GAP), |ui| {
        // Add asks the picker and refreshes the preview
        if render_push(
            ui,
            look,
            ("gm-add", "gm-add"),
            Some(Icon::Plus),
            How::small(add_enabled),
        ) {
            out.extend(get_add_commands(host));
        }
        let remove = ("gm-remove", "gm-remove");
        // Remove drops the selected row
        if render_icon_push(ui, look, remove, Icon::Trash2, How::ghost(remove_enabled)) {
            out.extend(get_remove_commands(form));
        }
        let up = ("gm-up", "gm-up");
        // Up moves the selected row one place towards the start
        if render_icon_push(ui, look, up, Icon::ArrowUp, How::ghost(up_enabled)) {
            out.extend(get_move_commands(form, -1));
        }
        let down = ("gm-down", "gm-down");
        // Down moves it one place towards the end
        if render_icon_push(ui, look, down, Icon::ArrowDown, How::ghost(down_enabled)) {
            out.extend(get_move_commands(form, 1));
        }
        // The count sits at the right end of the row
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            render_count(ui, look, state)
        });
    });
}

/// The invitation of an empty list.
fn render_no_images(ui: &mut Ui, look: &Look<'_>) {
    let text = look.i18n.tr("gm-empty");
    render_small(ui, "gm-empty", &text, look.theme.palette().text_secondary);
}

/// The room the hint under the list takes: none while there are images.
fn get_hint_room(empty: bool) -> f32 {
    // Only an empty list has a hint
    match empty {
        true => HINT_ROOM,
        false => 0.0,
    }
}

/// The rows of the list, one per image, each its file name with a picture glyph.
fn render_rows(ui: &mut Ui, look: &Look<'_>, form: &mut MakerUi, state: &GifState) {
    let ids: Vec<String> = (0..state.images.len()).map(|i| format!("gm-row-{i}")).collect();
    let rows: Vec<ListRow<'_>> = state
        .images
        .iter()
        .zip(&ids)
        .map(|(path, id)| ListRow {
            id,
            label: file_name(path),
            icon: Some(Icon::Image),
            rule: false,
            detail: None,
        })
        .collect();
    let name = look.i18n.tr("gm-list");
    let picked = inset_filling_list_box(ui, look.theme, ("gm-list", &name), &rows, form.selected);
    // A click or an arrow selects the row
    if let Some(index) = picked {
        form.selected = Some(index);
    }
}

/// The list of images, as high as the column leaves, and under it the invitation to add some.
fn render_list(ui: &mut Ui, look: &Look<'_>, form: &mut MakerUi, state: &GifState) {
    let empty = state.images.is_empty();
    // The list takes the height the hint under it leaves
    let height = (ui.available_height() - get_hint_room(empty)).max(0.0);
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
        render_rows(ui, look, form, state);
    });
    // An empty list invites adding images
    if empty {
        render_no_images(ui, look);
    }
}

/// The summary badge.
fn render_summary(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    let (frames, total) = gif_preview_summary(state.image_count as u64, state.delay.max(0) as u64);
    let args = [
        ("frames", MessageArg::Text(frames.to_string())),
        ("ms", MessageArg::Text(total.to_string())),
    ];
    badge(
        ui,
        look.theme,
        "gm-summary",
        &look.i18n.tr_args("gm-summary", &args, None),
    );
}

/// The id of the preview's box: the animation's while there is one, else a box of its own.
fn get_preview_id(ready: bool) -> &'static str {
    // Only a ready preview is the animation
    match ready {
        true => "gm-preview",
        false => "gm-preview-box",
    }
}

/// The preview box: the checker board of an animation from two images on, else the hint on the inset.
fn render_preview(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    // The preview is the animation's box once there are two frames, else the hint on the inset
    let ready = state.preview_count >= 2;
    let name = look.i18n.tr("gm-preview-ready");
    let hint = look.i18n.tr("gm-preview-empty");
    let stage = Stage {
        id: get_preview_id(ready),
        name: &name,
        picture: None,
        opened: ready,
        invitation: ("gm-preview-empty", &hint),
    };
    let height = ui.available_height();
    render_stage(ui, look.theme, &stage, height);
}

/// The heading row and the preview under it.
fn render_preview_column(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    render_row(ui, (HEADER_ROW, HEADER_GAP), |ui| {
        render_heading(ui, look.theme, &look.i18n.tr("gm-preview"));
        // The summary sits at the right end of the row
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            render_summary(ui, look, state);
        });
    });
    render_preview(ui, look, state);
}

/// A whole-number box of the animation options: its id (also the key of its label), the kernel's name for it and its limits.
struct Count {
    /// The id of the box and the key of its label.
    id: &'static str,
    /// The name of the option in `gif_tools.configure`.
    option: &'static str,
    /// The smallest and the largest value.
    range: (u32, u32),
    /// How far an arrow moves the value.
    step: f64,
    /// The unit written inside the box.
    suffix: Option<&'static str>,
}

/// The delay between frames.
const DELAY: Count = Count {
    id: "gm-delay",
    option: "delay",
    range: GIF_DELAY_RANGE,
    step: 100.0,
    suffix: Some("ms"),
};
/// How often the animation repeats.
const REPEAT: Count = Count {
    id: "gm-repeat",
    option: "repeatCount",
    range: GIF_REPEAT_RANGE,
    step: 1.0,
    suffix: None,
};

/// A whole-number box in a row with its label; a changed value goes to the kernel, which clamps it.
fn render_count_row(
    ui: &mut Ui,
    look: &Look<'_>,
    (count, value, enabled): (&Count, i64, bool),
    out: &mut Vec<VideoCmd>,
) {
    let label = look.i18n.tr(count.id);
    let spec = NumberFieldSpec {
        id: count.id,
        label: &label,
        min: f64::from(count.range.0),
        max: f64::from(count.range.1),
        step: count.step,
        enabled,
        width: SM_WIDTH,
        suffix: count.suffix,
    };
    let mut shown = value as f64;
    tool_row(ui, look.theme, &label, |ui| {
        number_field(ui, look.theme, &spec, &mut shown)
    });
    // Only a different number is reported
    if (shown - value as f64).abs() > f64::EPSILON {
        out.push(get_configure_command(count.option, json!(shown)));
    }
}

/// The command that sets one option of the maker.
fn get_configure_command(option: &str, value: serde_json::Value) -> VideoCmd {
    let mut params = serde_json::Map::new();
    params.insert(option.to_owned(), value);
    VideoCmd::new("gif_tools.configure", params.into())
}

/// The loop box.
fn render_loop(ui: &mut Ui, look: &Look<'_>, state: &GifState, out: &mut Vec<VideoCmd>) {
    let mut looped = state.looped;
    toggle(
        ui,
        look.theme,
        "gm-loop",
        &look.i18n.tr("gm-loop"),
        &mut looped,
        ToggleKind::Checkbox,
        !state.creating,
    );
    // A flipped box goes to the kernel
    if looped != state.looped {
        out.push(VideoCmd::new("gif_tools.configure", json!({ "looped": looped })));
    }
}

/// The animation options: delay, loop and repeat count.
fn render_options(ui: &mut Ui, look: &Look<'_>, state: &GifState, out: &mut Vec<VideoCmd>) {
    // Delay, loop and repeat, in the order of the old card
    let enabled = !state.creating;
    render_count_row(ui, look, (&DELAY, state.delay, enabled), out);
    render_loop(ui, look, state, out);
    render_count_row(ui, look, (&REPEAT, state.repeat_count, enabled), out);
    render_hint(ui, look.theme, &look.i18n.tr("gm-repeat-hint"));
}

/// The output file: the box and Browse side by side.
fn render_path(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut MakerUi,
    state: &GifState,
    (host, out): (&dyn VideoHost, &mut Vec<VideoCmd>),
) {
    let label = look.i18n.tr("gm-output");
    field(ui, look.theme, &label, None, |ui| {
        ui.horizontal(|ui| {
            // The button keeps its own width; the box takes what is left of the row
            let browse = ("gm-browse", "gm-browse");
            let button = super::parts::measure_push(ui, look, browse, None, How::small(true));
            let room = ui.available_width() - button - ui.spacing().item_spacing.x;
            let spec = TextFieldSpec {
                id: "gm-output",
                label: &label,
                hint: "",
                kind: TextKind::Single,
                invalid: false,
                enabled: !state.creating,
                width: room.max(0.0),
            };
            let response = text_field(ui, look.theme, &spec, &mut form.output);
            // An edit or leaving the box commits a changed path
            if (response.changed() || response.lost_focus()) && form.output != state.maker_output {
                out.push(VideoCmd::new(
                    "gif_tools.set_maker_output",
                    json!({ "path": form.output.clone() }),
                ));
            }
            // Browse asks for the file to write
            if render_push(ui, look, browse, None, How::small(!state.creating))
                && let Some(path) = host.pick(PickKind::SaveGif)
            {
                out.push(VideoCmd::new(
                    "gif_tools.set_maker_output",
                    json!({ "path": path }),
                ));
            }
        });
    });
}

/// The Output card: the file and the status line under it.
fn render_output(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut MakerUi,
    state: &GifState,
    (host, out): (&dyn VideoHost, &mut Vec<VideoCmd>),
) {
    render_path(ui, look, form, state, (host, out));
    // An empty status is a line of no height
    let status = status_text(look, state);
    render_small(ui, "gm-status", &status, look.theme.palette().text_secondary);
}

/// Create, as wide as the column.
fn render_create(ui: &mut Ui, look: &Look<'_>, state: &GifState, out: &mut Vec<VideoCmd>) {
    let how = How::accent(can_create_gif(state.images.len(), state.creating));
    // Create makes the GIF with the options the kernel holds
    if render_wide_push(ui, look, ("gm-create", "gm-create"), Some(Icon::Film), how) {
        out.push(VideoCmd::new("gif_tools.create", json!({})));
    }
}

/// The right column: the two cards and Create.
fn render_options_column(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut MakerUi,
    state: &GifState,
    (host, out): (&dyn VideoHost, &mut Vec<VideoCmd>),
) {
    // The Animation card, the Output card, then Create under them
    let animation = ("gm-card-animation", "gm-animation", Icon::Film);
    render_section(ui, look, animation, |ui| render_options(ui, look, state, out));
    let output = ("gm-card-output", "gm-output-title", Icon::Download);
    render_section(ui, look, output, |ui| {
        render_output(ui, look, form, state, (host, out));
    });
    render_create(ui, look, state, out);
}

/// The left column: the list's buttons and the list.
fn render_list_column(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut MakerUi,
    state: &GifState,
    (host, out): (&dyn VideoHost, &mut Vec<VideoCmd>),
) {
    render_toolbar(ui, look, form, state, host, out);
    render_list(ui, look, form, state);
}

/// The whole window; returns the commands the user asked for.
pub fn render_window(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut MakerUi,
    state: &GifState,
    host: &dyn VideoHost,
) -> Vec<VideoCmd> {
    // Commands collect while the parts draw; the boxes first follow the kernel
    let mut out = Vec::new();
    form.sync(state);
    // Three columns under the shell's frame: the list, the preview, the options
    let spec = ToolSpec {
        id: "gm",
        toolbar: None,
        left: Some(LEFT),
        right: Some(RIGHT),
        footer: false,
        main: MAIN,
    };
    // Each part has its own column
    tool_frame(ui, look.theme, &spec, |ui, part| match part {
        ToolPart::Left => render_list_column(ui, look, form, state, (host, &mut out)),
        ToolPart::Centre => render_preview_column(ui, look, state),
        ToolPart::Right => render_options_column(ui, look, form, state, (host, &mut out)),
        ToolPart::Toolbar | ToolPart::Footer => {}
    });
    out
}

/// The shell content of the GIF maker window.
pub struct GifMakerWindow {
    seen_opens: std::sync::atomic::AtomicU64,
    host: Arc<dyn VideoHost>,
    form: MakerUi,
}

impl GifMakerWindow {
    /// A window over the host.
    pub fn new(host: Arc<dyn VideoHost>) -> Self {
        Self {
            seen_opens: std::sync::atomic::AtomicU64::new(0),
            host,
            form: MakerUi::default(),
        }
    }
}

impl WindowContent for GifMakerWindow {
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        let state = cx.view.get::<GifState>().cloned().unwrap_or_default();
        let look = Look {
            theme: cx.theme,
            i18n: cx.i18n,
        };
        let host = Arc::clone(&self.host);
        // The tool frame draws its own margins, panels and scroll, straight on the window's area
        let commands = render_window(ui, &look, &mut self.form, &state, &*host);
        // Every asked command becomes an intent
        for command in commands {
            cx.intents.push(Intent::Run(
                sx_kernel::Request::new(command.id, sx_contracts::origin::Origin::Ui).params(command.params),
            ));
        }
    }

    fn wants_open(&self, view: &ReadView) -> Option<bool> {
        let opens = view.get::<GifState>().map_or(0, |s| s.maker_opens);
        // A request opens the window once; otherwise the user decides
        if opens > self.seen_opens.swap(opens, std::sync::atomic::Ordering::SeqCst) {
            Some(true)
        } else {
            None
        }
    }
}
