//! The animated GIF maker window (S-TOOL-18).
//!
//! Original: `AnimatedGifCreatorForm`. Ported from: `$TS packages/ui-dom/src/tools/gif-maker/gif-maker-window.tsx`.
//! The animated preview picture is not drawn (see handoff B-39); the preview box reports whether frames exist.

use super::host::{PickKind, VideoHost};
use super::{Look, VideoCmd};
use crate::gif::{GifState, MakerStatusView};
use egui::Ui;
use serde_json::json;
use std::sync::Arc;
use sx_contracts::message::MessageArg;
use sx_kernel::ReadView;
use sx_shell::intents::Intent;
use sx_shell::windows::{WindowContent, WindowCx};
use sx_tools_data::gif::{GIF_DELAY_RANGE, GIF_REPEAT_RANGE, can_create_gif, gif_preview_summary};
use sx_ui_kit::widgets::{
    ButtonVariant, NumberFieldSpec, TextFieldSpec, TextKind, ToggleKind, button, number_field, text_field,
    toggle,
};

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

/// A toolbar button.
fn render_tool(ui: &mut Ui, look: &Look<'_>, id: &str, enabled: bool) -> bool {
    button(
        ui,
        look.theme,
        id,
        &look.i18n.tr(id),
        ButtonVariant::Toolbar,
        false,
        enabled,
    )
    .clicked()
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

/// The count text.
fn render_count(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    let args = [("n", MessageArg::Text(state.images.len().to_string()))];
    let label = ui.label(look.i18n.tr_args("gm-count", &args, None));
    sx_ui_kit::a11y::annotate(ui.ctx(), &label, "gm-count");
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
    ui.horizontal(|ui| {
        // Add asks the picker and refreshes the preview
        if render_tool(ui, look, "gm-add", add_enabled) {
            out.extend(get_add_commands(host));
        }
        // Remove drops the selected row
        if render_tool(ui, look, "gm-remove", remove_enabled) {
            out.extend(get_remove_commands(form));
        }
        // Up moves the selected row one place towards the start
        if render_tool(ui, look, "gm-up", up_enabled) {
            out.extend(get_move_commands(form, -1));
        }
        // Down moves it one place towards the end
        if render_tool(ui, look, "gm-down", down_enabled) {
            out.extend(get_move_commands(form, 1));
        }
        render_count(ui, look, state);
    });
}

/// The invitation of an empty list.
fn render_no_images(ui: &mut Ui, look: &Look<'_>) {
    let hint = ui.label(look.i18n.tr("gm-empty"));
    sx_ui_kit::a11y::annotate(ui.ctx(), &hint, "gm-empty");
}

/// One row of the list.
fn render_row(ui: &mut Ui, look: &Look<'_>, form: &mut MakerUi, state: &GifState, index: usize) {
    let id = format!("gm-row-{index}");
    let name = file_name(&state.images[index]);
    let active = form.selected == Some(index);
    let row = button(
        ui,
        look.theme,
        &id,
        name,
        ButtonVariant::Picker,
        active,
        !state.creating,
    );
    // A click selects the row
    if row.clicked() {
        form.selected = Some(index);
    }
}

/// The list of images, or the invitation to add some.
fn render_list(ui: &mut Ui, look: &Look<'_>, form: &mut MakerUi, state: &GifState) {
    // An empty list invites adding images
    if state.images.is_empty() {
        render_no_images(ui, look);
    } else {
        // One row per image
        for index in 0..state.images.len() {
            render_row(ui, look, form, state, index);
        }
    }
}

/// The summary badge.
fn render_summary(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    let (frames, total) = gif_preview_summary(state.image_count as u64, state.delay.max(0) as u64);
    let args = [
        ("frames", MessageArg::Text(frames.to_string())),
        ("ms", MessageArg::Text(total.to_string())),
    ];
    let badge = ui.label(look.i18n.tr_args("gm-summary", &args, None));
    sx_ui_kit::a11y::annotate(ui.ctx(), &badge, "gm-summary");
}

/// The preview box of two or more images.
fn render_preview_ready(ui: &mut Ui, look: &Look<'_>) {
    let shown = ui.label(look.i18n.tr("gm-preview-ready"));
    sx_ui_kit::a11y::annotate(ui.ctx(), &shown, "gm-preview");
}

/// The hint of a preview that needs more images.
fn render_preview_hint(ui: &mut Ui, look: &Look<'_>) {
    let hint = ui.label(look.i18n.tr("gm-preview-empty"));
    sx_ui_kit::a11y::annotate(ui.ctx(), &hint, "gm-preview-empty");
}

/// The preview: frames exist from two images on.
fn render_preview(ui: &mut Ui, look: &Look<'_>, state: &GifState) {
    render_summary(ui, look, state);
    // Two frames make an animation to show
    if state.preview_count >= 2 {
        render_preview_ready(ui, look);
    } else {
        render_preview_hint(ui, look);
    }
}

/// A whole-number box that reports a changed value.
fn render_number(
    ui: &mut Ui,
    look: &Look<'_>,
    id: &str,
    range: (u32, u32),
    step: f64,
    enabled: bool,
    value: i64,
) -> Option<f64> {
    let spec = NumberFieldSpec {
        id,
        label: &look.i18n.tr(id),
        min: f64::from(range.0),
        max: f64::from(range.1),
        step,
        enabled,
        width: 110.0,
        suffix: None,
    };
    let mut shown = value as f64;
    number_field(ui, look.theme, &spec, &mut shown);
    // Only a different number is reported
    if (shown - value as f64).abs() > f64::EPSILON {
        return Some(shown);
    }
    None
}

/// The animation options: delay, loop and repeat count.
fn render_options(ui: &mut Ui, look: &Look<'_>, state: &GifState, out: &mut Vec<VideoCmd>) {
    let enabled = !state.creating;
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("gm-delay"));
        // A new delay goes to the kernel, which clamps it
        if let Some(delay) = render_number(ui, look, "gm-delay", GIF_DELAY_RANGE, 100.0, enabled, state.delay)
        {
            out.push(VideoCmd::new("gif_tools.configure", json!({ "delay": delay })));
        }
    });
    let mut looped = state.looped;
    toggle(
        ui,
        look.theme,
        "gm-loop",
        &look.i18n.tr("gm-loop"),
        &mut looped,
        ToggleKind::Checkbox,
        enabled,
    );
    // A flipped box goes to the kernel
    if looped != state.looped {
        out.push(VideoCmd::new("gif_tools.configure", json!({ "looped": looped })));
    }
    ui.horizontal(|ui| {
        ui.label(look.i18n.tr("gm-repeat"));
        // A new repeat count goes to the kernel, which clamps it
        if let Some(count) = render_number(
            ui,
            look,
            "gm-repeat",
            GIF_REPEAT_RANGE,
            1.0,
            enabled,
            state.repeat_count,
        ) {
            out.push(VideoCmd::new(
                "gif_tools.configure",
                json!({ "repeatCount": count }),
            ));
        }
    });
    ui.label(look.i18n.tr("gm-repeat-hint"));
}

/// The output file: the box and Browse.
fn render_output(
    ui: &mut Ui,
    look: &Look<'_>,
    form: &mut MakerUi,
    state: &GifState,
    host: &dyn VideoHost,
    out: &mut Vec<VideoCmd>,
) {
    ui.horizontal(|ui| {
        let spec = TextFieldSpec {
            id: "gm-output",
            label: &look.i18n.tr("gm-output"),
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: !state.creating,
            width: 360.0,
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
        if render_tool(ui, look, "gm-browse", !state.creating)
            && let Some(path) = host.pick(PickKind::SaveGif)
        {
            out.push(VideoCmd::new(
                "gif_tools.set_maker_output",
                json!({ "path": path }),
            ));
        }
    });
}

/// Create and the status line.
fn render_footer(ui: &mut Ui, look: &Look<'_>, state: &GifState, out: &mut Vec<VideoCmd>) {
    // Create makes the GIF with the options the kernel holds
    if render_tool(
        ui,
        look,
        "gm-create",
        can_create_gif(state.images.len(), state.creating),
    ) {
        out.push(VideoCmd::new("gif_tools.create", json!({})));
    }
    let status = ui.label(status_text(look, state));
    sx_ui_kit::a11y::annotate(ui.ctx(), &status, "gm-status");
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
    ui.vertical(|ui| {
        render_toolbar(ui, look, form, state, host, &mut out);
        render_list(ui, look, form, state);
        render_preview(ui, look, state);
        render_options(ui, look, state, &mut out);
        render_output(ui, look, form, state, host, &mut out);
        render_footer(ui, look, state, &mut out);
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
        let commands = egui::CentralPanel::default()
            .show(ui, |ui| {
                // A form taller than the window scrolls
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| render_window(ui, &look, &mut self.form, &state, &*host))
                    .inner
            })
            .inner;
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
