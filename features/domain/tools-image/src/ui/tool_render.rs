//! Drawing of the eight image tool windows (S-TOOL-01..08). Every branch is one `render_*` call (convention §8); what
//! to show was decided by the model's view.

use super::tool_model::{Field, Flag, ICON_SIZES, Pick, Text, ToolAction, ToolView};
use super::widgets::{
    Choice, Field as TextField, Look, Push, measure_push, render_check, render_check_text, render_color,
    render_field, render_grid_size, render_hint, render_icon_action, render_mono_field, render_muted,
    render_path, render_position_grid, render_push, render_radio, render_seg, render_select, render_slider,
    render_split_grid, render_strong, render_text, render_unit_number,
};
use crate::tools::Tool;
use egui::{TextureHandle, Ui, Vec2, accesskit};
use sx_contracts::message::MessageArg;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_SM, RADIUS_SM};
use sx_ui_kit::widgets::{
    CardActionSpec, ListRow, Pane, StatusKind, TextKind, ToolPart, ToolSpec, banner, card_action,
    drop_zone_filling, empty_block, empty_block_hinted, field, flush_list_box, tool_frame, tool_row,
};

/// Space between the buttons of the list's bar.
const BAR_GAP: f32 = 6.0;
/// The width of a short number box (`.num` with `width="sm"`).
const NUMBER_WIDTH: f32 = 110.0;
/// The smallest height of the preview box (`.preview { min-height: 120px }`).
const PREVIEW_MIN: f32 = 120.0;
/// The room of the note under the combined preview.
const NOTE_ROOM: f32 = 24.0;
/// The height of the "No preview yet" block, to centre it: 32 above, the glyph 36, 8, one title line 18, 32 below.
const EMPTY_HEIGHT: f32 = 126.0;
/// The narrowest a folder field is drawn.
const FIELD_MIN: f32 = 80.0;
/// The width of a select box of middle size (`width="md"`).
const SELECT_WIDTH: f32 = 170.0;
/// The gap of the PNG rows (`.v`) and of a row and its note (`.v.g6`).
const PNG_GAP: f32 = 8.0;
const NOTE_GAP: f32 = 6.0;
/// The gap of the watermark's source rows (`.v`).
const SOURCE_GAP: f32 = 8.0;
/// The comparer's path boxes (`.w-lg`) and the extra space before the second (`.tool-gap` less the bar's own gap).
const SLOT_WIDTH: f32 = 260.0;
const SLOT_GAP: f32 = 12.0;
/// What the rest of the bar takes (two names, two buttons, the switch and the gaps), and the narrowest a box gets.
const SLOT_FIXED: f32 = 440.0;
const SLOT_MIN: f32 = 80.0;
/// The middle of the comparer has no padding of its own.
const BARE: Pane = Pane {
    width: 0.0,
    pad: 0,
    gap: 0.0,
};
/// The height of the comparer's empty state: 32, glyph 28, 8, title 18, 8, hint 18, 32.
const COMPARE_EMPTY: f32 = 144.0;
/// The padding and row gap of the comparer's result (`.p16 .v.g8`).
const RESULT_PAD: i8 = 16;
const RESULT_GAP: f32 = 8.0;
/// The height of one 12 px line.
const LINE_HEIGHT: f32 = 15.0;
/// The one column of the single-picture tools: 20 px around, 16 px between its blocks.
const COLUMN: Pane = Pane {
    width: 0.0,
    pad: 20,
    gap: 16.0,
};
/// The nine squares, row by row: node id and the old name, in the order of [`POSITIONS`].
const PLACES: [(&str, &str); 9] = [
    ("s-wm-position-top-left", "TopLeft"),
    ("s-wm-position-top-center", "TopCenter"),
    ("s-wm-position-top-right", "TopRight"),
    ("s-wm-position-middle-left", "MiddleLeft"),
    ("s-wm-position-center", "Center"),
    ("s-wm-position-middle-right", "MiddleRight"),
    ("s-wm-position-bottom-left", "BottomLeft"),
    ("s-wm-position-bottom-center", "BottomCenter"),
    ("s-wm-position-bottom-right", "BottomRight"),
];

/// Everything a window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a ToolView,
    /// The preview picture.
    pub texture: Option<&'a TextureHandle>,
    /// The resizer and thumbnailer numbers and the options, read from the state.
    pub values: &'a Values,
}

/// The option values the controls show.
#[derive(Clone, Debug, Default)]
pub struct Values {
    /// Resizer width, height, mode, format, quality.
    pub rs: (f64, f64, usize, usize, f64),
    /// Thumbnail width, height, quality.
    pub th: (f64, f64, f64),
    /// Converter format, quality, PNG level, PNG depth, PNG filter, BMP depth, GIF, JPEG subsampling.
    pub cv: (usize, f64, f64, usize, usize, usize, usize, usize),
    /// Converter WebP lossless.
    pub cv_lossless: bool,
    /// Combiner orientation, alignment, space, wrap.
    pub cb: (usize, usize, f64, f64),
    /// Combiner auto fill.
    pub cb_fill: bool,
    /// Watermark type, text, size, margin, opacity, scale, rotation.
    pub wm: (usize, String, f64, f64, f64, f64, f64),
    /// Watermark picture path.
    pub wm_image: String,
    /// The output folder and name template.
    pub output: (String, String),
    /// Splitter rows and columns.
    pub sp: (f64, f64),
    /// Comparer slider and mode.
    pub cp: (f64, usize),
    /// The chosen icon sizes.
    pub ic_sizes: Vec<u32>,
    /// Icon depth index.
    pub ic_depth: usize,
}

/// A labelled select over names with a stable id.
fn render_choice(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ToolAction>,
    ids: (&str, &str),
    names: &[&str],
    at: usize,
    pick: Pick,
) {
    render_pick(ui, draw, out, (ids, SELECT_WIDTH), names, at, pick);
}

/// A select under or beside its row label, as wide as the card.
fn render_labelled_pick(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ToolAction>,
    ids: (&str, &str),
    names: &[&str],
    at: usize,
    pick: Pick,
) {
    render_labelled(ui, draw, ids.1, |ui, _| {
        let width = ui.available_width();
        render_pick(ui, draw, out, (ids, width), names, at, pick);
    });
}

/// A select `width` wide that reports the picked index.
fn render_pick(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ToolAction>,
    ((id, key), width): ((&str, &str), f32),
    names: &[&str],
    at: usize,
    pick: Pick,
) {
    let label = draw.look.i18n.tr(key);
    let options: Vec<String> = names.iter().map(|n| (*n).to_owned()).collect();
    let choice = Choice {
        id,
        label: &label,
        options: &options,
        selected: Some(at),
        placeholder: "",
        enabled: !draw.view.busy,
        width,
    };
    render_select(ui, &draw.look, out, &choice, move |i| ToolAction::Pick(pick, i));
}

/// Rows that belong together, `gap` apart, under one named group (the old wrapper `div`).
fn render_group(ui: &mut Ui, (id, name, gap): (&str, &str, f32), add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = gap;
        a11y::describe_ui(ui, accesskit::Role::Group, name, id);
        add(ui);
    });
}

/// A slider.
fn render_slide(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ToolAction>,
    ids: (&str, &str),
    value: f64,
    field: Field,
) {
    let how = (0.0, 100.0);
    render_slider(ui, &draw.look, out, ids, how, value, move |v| {
        ToolAction::Num(field, v)
    });
}

/// The file list pane: the button bar, then the empty words or the rows.
fn render_list(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // The bar is as high as its small buttons, not as a full control
    ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = H_SM;
        ui.horizontal(|ui| render_list_bar(ui, draw, out));
    });
    // An empty list says how to fill it; only a filled one has the list
    if draw.view.empty {
        render_list_empty(ui, draw);
    } else {
        render_rows(ui, draw, out);
    }
}

/// Add, Remove, the combiner's Up and Down, and the count at the right.
fn render_list_bar(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    ui.spacing_mut().item_spacing.x = BAR_GAP;
    let add = Push {
        icon: Some(Icon::Plus),
        primary: false,
        enabled: !draw.view.busy,
        small: true,
        width: 0.0,
    };
    render_push(ui, &draw.look, out, ("s-it-add", "it-add"), add, ToolAction::Add);
    let picked = draw.view.selected.is_some();
    render_icon_action(
        ui,
        &draw.look,
        out,
        ("s-it-remove", "it-remove"),
        (Icon::Trash2, picked),
        ToolAction::Remove,
    );
    // Only the combiner orders its pictures
    if draw.view.has_move {
        render_move(ui, draw, out);
    }
    let at_right = egui::Layout::right_to_left(egui::Align::Center);
    ui.with_layout(at_right, |ui| {
        render_muted(ui, &draw.look, "s-it-count", &draw.view.count);
    });
}

/// Up and Down.
fn render_move(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // Both move the selected picture one place
    let picked = draw.view.selected.is_some();
    let up = ("s-it-up", "it-up");
    render_icon_action(ui, &draw.look, out, up, (Icon::ArrowUp, picked), ToolAction::Up);
    let down = ("s-it-down", "it-down");
    render_icon_action(
        ui,
        &draw.look,
        out,
        down,
        (Icon::ArrowDown, picked),
        ToolAction::Down,
    );
}

/// The empty list: the picture glyph and how to fill it.
fn render_list_empty(ui: &mut Ui, draw: &Draw<'_>) {
    let words = draw.look.i18n.tr("it-empty");
    empty_block(ui, draw.look.theme, "s-it-empty", Icon::ImagePlus, &words, "");
}

/// One selectable row per picture.
fn render_rows(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let ids: Vec<String> = (0..draw.view.rows.len())
        .map(|i| format!("s-it-row-{i}"))
        .collect();
    let rows: Vec<ListRow<'_>> = ids
        .iter()
        .zip(&draw.view.rows)
        .map(|(id, name)| ListRow {
            id,
            label: name,
            icon: Some(Icon::Image),
            rule: false,
            detail: None,
        })
        .collect();
    let list = ("s-it-list", "Images");
    // A click selects the row
    out.extend(flush_list_box(ui, draw.look.theme, list, &rows, draw.view.selected).map(ToolAction::Select));
}

/// The middle of a batch window: the chosen file's path, the preview, and the combiner's note.
fn render_preview(ui: &mut Ui, draw: &Draw<'_>) {
    // The combiner previews the whole list, not one file
    if draw.view.has_output {
        render_path(ui, &draw.look, "s-it-preview-title", &draw.view.preview_title);
    }
    render_preview_body(ui, draw);
}

/// A failed preview shows only its reason; otherwise the picture's box.
fn render_preview_body(ui: &mut Ui, draw: &Draw<'_>) {
    // The reason replaces the picture
    if draw.view.preview_error.is_empty() {
        render_preview_box(ui, draw);
    } else {
        render_preview_failure(ui, draw);
    }
}

/// Why the preview failed.
fn render_preview_failure(ui: &mut Ui, draw: &Draw<'_>) {
    let text = &draw.view.preview_error;
    banner(ui, draw.look.theme, "s-it-preview-error", StatusKind::Error, text);
}

/// The bordered box that fills the middle, with room for the combiner's note under it.
fn render_preview_box(ui: &mut Ui, draw: &Draw<'_>) {
    let p = draw.look.theme.palette();
    let note = !draw.view.preview_note.is_empty();
    let height = ui.available_height() - get_note_room(note);
    let size = Vec2::new(ui.available_width(), height.max(PREVIEW_MIN));
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect(
        rect,
        RADIUS_SM,
        p.bg_inset,
        egui::Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    a11y::annotate(ui.ctx(), &response, "s-it-preview");
    a11y::set_label(ui.ctx(), &response, &draw.view.preview_title);
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(1.0)));
    render_preview_content(&mut inside, draw);
    // The combiner says how many pictures it put together
    if note {
        render_muted(ui, &draw.look, "s-it-preview-note", &draw.view.preview_note);
    }
}

/// The room the note under the preview takes.
fn get_note_room(note: bool) -> f32 {
    // Only a combined preview has the line
    match note {
        true => NOTE_ROOM,
        false => 0.0,
    }
}

/// The picture, never enlarged, in the middle of the box; without one, the old "No preview yet".
fn render_preview_content(ui: &mut Ui, draw: &Draw<'_>) {
    let room = ui.available_size();
    // A loaded texture is drawn centred
    if let Some(texture) = draw.texture {
        ui.centered_and_justified(|ui| ui.add(egui::Image::new(texture).max_size(room)));
    } else if draw.view.has_output {
        render_no_preview(ui, draw);
    }
}

/// The empty preview of a batch tool (the combiner's box stays blank).
fn render_no_preview(ui: &mut Ui, draw: &Draw<'_>) {
    // The block is centred in the box
    ui.add_space((ui.available_height() - EMPTY_HEIGHT).max(0.0) / 2.0);
    let words = draw.look.i18n.tr("it-no-preview");
    empty_block(ui, draw.look.theme, "s-it-no-preview", Icon::Image, &words, "");
}

/// A label above or beside its control, as the card is wide.
fn render_labelled(ui: &mut Ui, draw: &Draw<'_>, key: &str, add: impl FnOnce(&mut Ui, &str)) {
    let label = with_colon(draw.look.i18n.tr(key));
    tool_row(ui, draw.look.theme, &label, |ui| add(ui, &label));
}

/// A row label ends with a colon; the translated words may or may not have one already.
fn with_colon(words: String) -> String {
    // Full-width colons of the Asian languages count too
    if words.ends_with(':') || words.ends_with('：') {
        return words;
    }
    words + ":"
}

/// The output card's rows: name template, then the folder with its Browse button.
fn render_output(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // Name template first, then the folder, as the old card lists them
    render_labelled(ui, draw, "it-template", |ui, label| {
        let field = TextField {
            id: "s-it-template",
            label,
            hint: "",
            kind: TextKind::Single,
            enabled: !draw.view.busy,
            width: ui.available_width(),
        };
        let make = |v| ToolAction::Text(Text::Template, v);
        render_mono_field(ui, &draw.look, out, &field, &draw.values.output.1, make);
    });
    render_labelled(ui, draw, "it-folder", |ui, label| {
        ui.horizontal(|ui| render_folder(ui, draw, out, label));
    });
}

/// The folder field and its Browse button.
fn render_folder(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>, label: &str) {
    // The field first, the button after it
    let browse = ("s-it-folder-browse", "it-folder-browse");
    let push = get_browse_push(draw);
    let width = get_field_width(ui, draw, browse, push);
    let field = TextField {
        id: "s-it-folder",
        label,
        hint: "",
        kind: TextKind::Single,
        enabled: !draw.view.busy,
        width,
    };
    let make = |v| ToolAction::Text(Text::Folder, v);
    render_mono_field(ui, &draw.look, out, &field, &draw.values.output.0, make);
    render_push(ui, &draw.look, out, browse, push, ToolAction::BrowseFolder);
}

/// The small Browse… button beside a path.
fn get_browse_push(draw: &Draw<'_>) -> Push {
    Push {
        icon: None,
        primary: false,
        enabled: !draw.view.busy,
        small: true,
        width: 0.0,
    }
}

/// What a path field gets: the row less the button and the gap before it.
fn get_field_width(ui: &Ui, draw: &Draw<'_>, browse: (&str, &str), push: Push) -> f32 {
    let taken = measure_push(ui, &draw.look, browse, push) + ui.spacing().item_spacing.x;
    (ui.available_width() - taken).max(FIELD_MIN)
}

/// The tool's action, as wide as its column, and the message line under it.
fn render_foot(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_run(ui, draw, out);
    render_message(ui, draw);
}

/// The tool's action.
fn render_run(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let push = Push {
        icon: Some(get_tool_icon(draw.view.tool)),
        primary: true,
        enabled: draw.view.can_run,
        small: false,
        width: ui.available_width(),
    };
    let run = ("s-it-run", draw.view.run_key);
    render_push(ui, &draw.look, out, run, push, ToolAction::Run);
}

/// What the last action said, or how to get there.
fn render_message(ui: &mut Ui, draw: &Draw<'_>) {
    render_muted(ui, &draw.look, "s-it-message", &draw.view.message);
}

/// The glyph on a tool's options card: the converter's card has its own, the others repeat the action's.
fn get_card_icon(tool: Tool) -> Icon {
    // `optionsIcon` differs from `actionIcon` only there
    match tool {
        Tool::Converter => Icon::Repeat,
        Tool::Combiner
        | Tool::Resizer
        | Tool::Watermark
        | Tool::Thumbnailer
        | Tool::Splitter
        | Tool::Comparer
        | Tool::Icon => get_tool_icon(tool),
    }
}

/// The glyph of a batch tool, on its card and on its action.
fn get_tool_icon(tool: Tool) -> Icon {
    // One glyph per tool, as the old windows have them
    match tool {
        Tool::Combiner => Icon::LayoutGrid,
        Tool::Resizer => Icon::Maximize2,
        Tool::Converter => Icon::RefreshCw,
        Tool::Watermark => Icon::Stamp,
        Tool::Thumbnailer => Icon::Images,
        Tool::Splitter => Icon::Grid2x2,
        Tool::Comparer => Icon::Columns2,
        Tool::Icon => Icon::FileImage,
    }
}

/// The resizer card: the target size and how the picture is fitted into it.
fn render_resizer(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // Width, height, then the three modes
    let rs = &draw.values.rs;
    let width = ("s-rs-width", "it-width", Field::RsWidth);
    render_pixels(ui, draw, out, width, rs.0);
    let height = ("s-rs-height", "it-height", Field::RsHeight);
    render_pixels(ui, draw, out, height, rs.1);
    let options = ["Fill", "Fit", "Stretch"]
        .map(|name| (format!("s-rs-mode-{}", name.to_lowercase()), name.to_owned()));
    render_labelled(ui, draw, "it-rs-mode", |ui, label| {
        let make = |i| ToolAction::Pick(Pick::RsMode, i);
        let group = ("s-rs-mode", label);
        render_seg(ui, &draw.look, out, group, &options, rs.2, make);
    });
}

/// A side length in pixels.
fn render_pixels(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ToolAction>,
    (id, key, field): (&str, &str, Field),
    value: f64,
) {
    render_labelled(ui, draw, key, |ui, label| {
        let how = ((1.0, 10000.0), Some("px"), NUMBER_WIDTH);
        let make = |v| ToolAction::Num(field, v);
        render_unit_number(ui, &draw.look, out, (id, label), how, value, make);
    });
}

/// The output format above the name template; JPEG adds its quality and background.
fn render_resizer_output(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_labelled(ui, draw, "it-rs-format", |ui, _| {
        let at = draw.values.rs.3;
        render_choice(
            ui,
            draw,
            out,
            ("s-rs-format", "it-rs-format"),
            &["PNG", "JPEG"],
            at,
            Pick::RsFormat,
        );
    });
    // The JPEG options appear with the JPEG format
    if draw.view.show_jpeg {
        render_resizer_jpeg(ui, draw, out);
    }
}

/// The resizer's JPEG quality and background.
fn render_resizer_jpeg(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // The quality row carries the group id the tests look for, then the background colour
    let quality = draw.look.i18n.tr("it-rs-quality");
    ui.vertical(|ui| {
        a11y::describe_ui(ui, accesskit::Role::Group, &quality, "s-rs-jpeg");
        render_labelled(ui, draw, "it-rs-quality", |ui, _| {
            let ids = ("s-rs-quality", "it-rs-quality");
            render_slide(ui, draw, out, ids, draw.values.rs.4, Field::RsQuality);
        });
    });
    render_labelled(ui, draw, "it-background", |ui, label| {
        let make = |v| ToolAction::Text(Text::Background, v);
        let ids = ("s-rs-background", label);
        render_color(ui, &draw.look, out, ids, &draw.view.background, make);
    });
}

/// The thumbnail size card: width and height in pixels, then the JPEG quality.
fn render_thumbnailer(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // Two sizes and the quality slider
    let th = draw.values.th;
    let width = ("s-th-width", "it-width", Field::ThWidth);
    render_pixels(ui, draw, out, width, th.0);
    let height = ("s-th-height", "it-height", Field::ThHeight);
    render_pixels(ui, draw, out, height, th.1);
    render_labelled(ui, draw, "it-th-quality", |ui, _| {
        let ids = ("s-th-quality", "it-th-quality");
        render_slide(ui, draw, out, ids, th.2, Field::ThQuality);
    });
}

/// The converter's options: the format, the quality when it has one, that format's own rows, then the background.
fn render_converter(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_format(ui, draw, out);
    // Only JPEG and WebP have a quality
    if draw.view.cv_quality {
        render_converter_quality(ui, draw, out);
    }
    // Each format has its own rows
    if draw.view.cv_png {
        render_converter_png(ui, draw, out);
    }
    // BMP has only its bit depth
    if draw.view.cv_bmp {
        render_bmp(ui, draw, out);
    }
    // GIF has only its quantiser
    if draw.view.cv_gif {
        render_gif(ui, draw, out);
    }
    // JPEG has the chroma rows
    if draw.view.cv_jpeg {
        render_converter_jpeg(ui, draw, out);
    }
    // WebP has the lossless box
    if draw.view.cv_webp {
        render_lossless(ui, draw, out);
    }
    // Formats without alpha get a background colour
    if draw.view.cv_background {
        render_background(ui, draw, out);
    }
}

/// The output format, in a box of the usual width.
fn render_format(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // A format box is narrower than the other rows' controls
    let names = ["PNG", "JPEG", "WEBP", "GIF", "BMP"];
    let at = draw.values.cv.0;
    render_labelled(ui, draw, "it-cv-format", |ui, _| {
        let ids = (("s-cv-format", "it-cv-format"), SELECT_WIDTH);
        render_pick(ui, draw, out, ids, &names, at, Pick::CvFormat);
    });
}

/// BMP's bit depth.
fn render_bmp(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let names = ["Automatic", "32 bits", "24 bits"];
    let ids = ("s-cv-bmp-depth", "it-cv-depth");
    let at = draw.values.cv.5;
    render_labelled_pick(ui, draw, out, ids, &names, at, Pick::CvBmpDepth);
}

/// GIF's quantiser.
fn render_gif(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let names = ["Default", "Bit8", "Octree", "Adaptive"];
    let ids = ("s-cv-gif-quality", "it-cv-gif");
    let at = draw.values.cv.6;
    render_labelled_pick(ui, draw, out, ids, &names, at, Pick::CvGif);
}

/// WebP's lossless box.
fn render_lossless(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // The old box is labelled like a row, with its colon
    let label = with_colon(draw.look.i18n.tr("it-cv-lossless"));
    let ids = ("s-cv-webp-lossless", label.as_str());
    let on = draw.values.cv_lossless;
    render_check_text(ui, &draw.look, out, ids, on, |on| {
        ToolAction::Flag(Flag::CvLossless, on)
    });
}

/// The background colour of a format without alpha.
fn render_background(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_labelled(ui, draw, "it-background", |ui, label| {
        let ids = ("s-cv-background", label);
        render_color(ui, &draw.look, out, ids, &draw.view.background, |v| {
            ToolAction::Text(Text::Background, v)
        });
    });
}

/// The quality row; lossless WebP calls it the effort and explains it.
fn render_converter_quality(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let key = draw.view.cv_quality_key;
    let name = draw.look.i18n.tr(key);
    // The slider row and its note are one group
    render_group(ui, ("s-cv-quality-row", &name, NOTE_GAP), |ui| {
        render_labelled(ui, draw, key, |ui, _| {
            let ids = ("s-cv-quality", key);
            render_slide(ui, draw, out, ids, draw.values.cv.1, Field::CvQuality);
        });
        render_hint(ui, &draw.look, "s-cv-effort-hint", &draw.view.cv_effort_hint);
    });
}

/// The PNG rows.
fn render_converter_png(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let name = draw.look.i18n.tr("it-cv-png");
    render_group(ui, ("s-cv-png", &name, PNG_GAP), |ui| {
        render_png_rows(ui, draw, out);
    });
}

/// Bit depth, compression level with its note, then the filter.
fn render_png_rows(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // Depth first
    let cv = &draw.values.cv;
    let depths = ["Automatic", "32 bits", "24 bits"];
    let depth = ("s-cv-png-depth", "it-cv-depth");
    render_labelled_pick(ui, draw, out, depth, &depths, cv.3, Pick::CvPngDepth);
    // The level box is as wide as the card
    render_labelled(ui, draw, "it-cv-level", |ui, label| {
        let how = ((0.0, 9.0), None, ui.available_width());
        let make = |v| ToolAction::Num(Field::CvPngLevel, v);
        let ids = ("s-cv-png-level", label);
        render_unit_number(ui, &draw.look, out, ids, how, cv.2, make);
    });
    render_hint(ui, &draw.look, "s-cv-png-hint", &draw.view.cv_png_hint);
    // The filter names are the original's
    let filters = [
        "Automatic (all filters)",
        "No filtering",
        "Sub (left pixel)",
        "Up (pixel above)",
        "Average (left and above)",
        "Paeth (prediction)",
    ];
    let filter = ("s-cv-png-filter", "it-cv-filter");
    render_labelled_pick(ui, draw, out, filter, &filters, cv.4, Pick::CvPngFilter);
}

/// The JPEG rows with the subsampling note.
fn render_converter_jpeg(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let name = draw.look.i18n.tr("it-cv-sub");
    // The select and its note are one group
    render_group(ui, ("s-cv-jpeg", &name, NOTE_GAP), |ui| {
        let names = [
            "4:2:0 (smaller files)",
            "4:2:2 (balanced)",
            "4:4:4 (full color resolution)",
        ];
        let ids = ("s-cv-jpeg-sub", "it-cv-sub");
        let at = draw.values.cv.7;
        render_labelled_pick(ui, draw, out, ids, &names, at, Pick::CvJpegSub);
        render_hint(ui, &draw.look, "s-cv-jpeg-hint", &draw.view.cv_jpeg_hint);
    });
}

/// The watermark's options: its type, that type's rows, the position grid, then margin, opacity and rotation.
fn render_watermark(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let wm = &draw.values.wm;
    render_watermark_type(ui, draw, out);
    // A text watermark has its text and colour, an image watermark its picture and scale
    if draw.view.wm_text {
        render_watermark_text(ui, draw, out);
    } else {
        render_watermark_image(ui, draw, out);
    }
    render_positions(ui, draw, out);
    // Then the three numbers, in the old order
    render_labelled(ui, draw, "it-wm-margin", |ui, label| {
        let how = ((0.0, 10000.0), Some("px"), NUMBER_WIDTH);
        let make = |v| ToolAction::Num(Field::WmMargin, v);
        let ids = ("s-wm-margin", label);
        render_unit_number(ui, &draw.look, out, ids, how, wm.3, make);
    });
    render_labelled(ui, draw, "it-wm-opacity", |ui, _| {
        let ids = ("s-wm-opacity", "it-wm-opacity");
        render_slide(ui, draw, out, ids, wm.4, Field::WmOpacity);
    });
    render_labelled(ui, draw, "it-wm-rotation", |ui, label| {
        let how = ((-180.0, 180.0), Some("°"), NUMBER_WIDTH);
        let make = |v| ToolAction::Num(Field::WmRotation, v);
        let ids = ("s-wm-rotation", label);
        render_unit_number(ui, &draw.look, out, ids, how, wm.6, make);
    });
}

/// Text or picture.
fn render_watermark_type(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let at = draw.values.wm.0;
    // The two words are the original's
    let options = [
        ("s-wm-type-text".to_owned(), "Text".to_owned()),
        ("s-wm-type-image".to_owned(), "Image".to_owned()),
    ];
    render_labelled(ui, draw, "it-wm-type", |ui, label| {
        let ids = ("s-wm-type", label);
        render_seg(ui, &draw.look, out, ids, &options, at, |i| {
            ToolAction::Pick(Pick::WmType, i)
        });
    });
}

/// The text watermark rows.
fn render_watermark_text(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let name = draw.look.i18n.tr("it-wm-text");
    render_group(ui, ("s-wm-text-card", &name, SOURCE_GAP), |ui| {
        render_text_rows(ui, draw, out);
    });
}

/// The text, its size and its colour.
fn render_text_rows(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let wm = &draw.values.wm;
    let text = ("s-wm-text", "it-wm-text");
    render_wide_line(ui, draw, out, text, &wm.1, Text::WmText);
    // The size is a short number
    render_labelled(ui, draw, "it-wm-size", |ui, label| {
        let how = ((1.0, 500.0), Some("px"), NUMBER_WIDTH);
        let make = |v| ToolAction::Num(Field::WmSize, v);
        let ids = ("s-wm-size", label);
        render_unit_number(ui, &draw.look, out, ids, how, wm.2, make);
    });
    render_labelled(ui, draw, "it-wm-color", |ui, label| {
        let ids = ("s-wm-color", label);
        render_color(ui, &draw.look, out, ids, &draw.view.wm_color, |v| {
            ToolAction::Text(Text::WmColor, v)
        });
    });
}

/// The image watermark rows.
fn render_watermark_image(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let name = draw.look.i18n.tr("it-wm-image");
    render_group(ui, ("s-wm-image-card", &name, SOURCE_GAP), |ui| {
        render_image_rows(ui, draw, out);
    });
}

/// The picture with its Browse button, and the scale.
fn render_image_rows(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let wm = &draw.values.wm;
    render_labelled(ui, draw, "it-wm-image", |ui, label| {
        render_image_path(ui, draw, out, label);
    });
    // Percent of the picture's own size
    render_labelled(ui, draw, "it-wm-scale", |ui, label| {
        let how = ((1.0, 100.0), Some("%"), NUMBER_WIDTH);
        let make = |v| ToolAction::Num(Field::WmScale, v);
        let ids = ("s-wm-scale", label);
        render_unit_number(ui, &draw.look, out, ids, how, wm.5, make);
    });
}

/// The watermark picture's path and its Browse button.
fn render_image_path(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>, label: &str) {
    let browse = ("s-wm-image-browse", "it-folder-browse");
    let push = get_browse_push(draw);
    let width = get_field_width(ui, draw, browse, push);
    let field = TextField {
        id: "s-wm-image",
        label,
        hint: "",
        kind: TextKind::Single,
        enabled: !draw.view.busy,
        width,
    };
    // The field first, the button after it
    let make = |v| ToolAction::Text(Text::WmImage, v);
    render_field(ui, &draw.look, out, &field, &draw.values.wm_image, make);
    render_push(ui, &draw.look, out, browse, push, ToolAction::BrowseWatermark);
}

/// A labelled text box as wide as the card.
fn render_wide_line(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ToolAction>,
    (id, key): (&str, &str),
    value: &str,
    text: Text,
) {
    render_labelled(ui, draw, key, |ui, label| {
        let field = TextField {
            id,
            label,
            hint: "",
            kind: TextKind::Single,
            enabled: !draw.view.busy,
            width: ui.available_width(),
        };
        let make = |v| ToolAction::Text(text, v);
        render_field(ui, &draw.look, out, &field, value, make);
    });
}

/// The nine position squares.
fn render_positions(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // One grid under its label
    render_labelled(ui, draw, "it-wm-position", |ui, label| {
        let ids = ("s-wm-position", label);
        let at = draw.view.position;
        render_position_grid(ui, &draw.look, out, ids, &PLACES, at, |i| {
            ToolAction::Pick(Pick::WmPosition, i)
        });
    });
}

/// The combiner's layout rows.
fn render_combiner(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // Orientation, alignment, spacing, wrap, then the background switch
    render_orientation(ui, draw, out);
    render_alignment(ui, draw, out);
    let cb = &draw.values.cb;
    render_labelled(ui, draw, "it-cb-space", |ui, label| {
        let how = ((0.0, 1000.0), Some("px"), NUMBER_WIDTH);
        let make = |v| ToolAction::Num(Field::CbSpace, v);
        render_unit_number(ui, &draw.look, out, ("s-cb-space", label), how, cb.2, make);
    });
    render_labelled(ui, draw, "it-cb-wrap", |ui, label| {
        let how = ((0.0, 1000.0), None, NUMBER_WIDTH);
        let make = |v| ToolAction::Num(Field::CbWrap, v);
        render_unit_number(ui, &draw.look, out, ("s-cb-wrap", label), how, cb.3, make);
    });
    render_check(
        ui,
        &draw.look,
        out,
        ("s-cb-autofill", "it-cb-autofill"),
        draw.values.cb_fill,
        |on| ToolAction::Flag(Flag::CbFill, on),
    );
}

/// Horizontal, then Vertical, as the old window lists them; the model counts Vertical first.
fn render_orientation(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // The options are shown in the old order, the model keeps its own
    let options = [
        ("s-cb-orientation-horizontal", "it-cb-horizontal"),
        ("s-cb-orientation-vertical", "it-cb-vertical"),
    ]
    .map(|(id, key)| (id.to_owned(), draw.look.i18n.tr(key)));
    render_labelled(ui, draw, "it-cb-orientation", |ui, label| {
        let shown = get_other_of_two(draw.values.cb.0);
        let make = |i| ToolAction::Pick(Pick::CbOrientation, get_other_of_two(i));
        let group = ("s-cb-orientation", label);
        render_seg(ui, &draw.look, out, group, &options, shown, make);
    });
}

/// The place of an option in a list of two that is drawn the other way round.
fn get_other_of_two(at: usize) -> usize {
    1_usize.saturating_sub(at)
}

/// The three alignments, named for the orientation.
fn render_alignment(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // The option ids carry the shown names
    let options: Vec<(String, String)> = draw
        .view
        .alignments
        .iter()
        .map(|name| (format!("s-cb-alignment-{}", name.to_lowercase()), name.clone()))
        .collect();
    render_labelled(ui, draw, "it-cb-alignment", |ui, label| {
        let make = |i| ToolAction::Pick(Pick::CbAlignment, i);
        let group = ("s-cb-alignment", label);
        render_seg(ui, &draw.look, out, group, &options, draw.values.cb.1, make);
    });
}

/// The options of a batch tool.
fn render_options(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // One options card per tool
    match draw.view.tool {
        Tool::Resizer => render_resizer(ui, draw, out),
        Tool::Converter => render_converter(ui, draw, out),
        Tool::Watermark => render_watermark(ui, draw, out),
        Tool::Thumbnailer => render_thumbnailer(ui, draw, out),
        Tool::Combiner => render_combiner(ui, draw, out),
        Tool::Splitter | Tool::Comparer | Tool::Icon => {}
    }
}

/// The right pane of a batch window: the options card, then the output card with the action, or (combiner) the action alone.
fn render_side(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_options_card(ui, draw, out);
    // The combiner has no output card, its result goes to the workflow
    if draw.view.has_output {
        render_output_card(ui, draw, out);
    } else {
        render_foot(ui, draw, out);
    }
}

/// The title of a tool's options card.
fn get_options_title(tool: Tool) -> &'static str {
    // One title per tool, as the old windows have them
    match tool {
        Tool::Resizer => "it-run-resize",
        Tool::Converter => "it-output",
        Tool::Watermark => "it-watermark",
        Tool::Thumbnailer => "it-th-size",
        Tool::Combiner | Tool::Splitter | Tool::Comparer | Tool::Icon => "it-cb-layout",
    }
}

/// The options card: the tool's glyph and title above its rows.
fn render_options_card(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let title = draw.look.i18n.tr(get_options_title(draw.view.tool));
    let head = CardActionSpec {
        id: "s-it-options",
        title: &title,
        icon: Some(get_card_icon(draw.view.tool)),
    };
    card_action(
        ui,
        draw.look.theme,
        &head,
        |_| {},
        |ui| render_options(ui, draw, out),
    );
}

/// The output card: the template and folder rows, then the action.
fn render_output_card(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // The action sits inside the card, under the rows
    let title = draw.look.i18n.tr("it-output");
    let head = CardActionSpec {
        id: "s-it-output",
        title: &title,
        icon: Some(Icon::Download),
    };
    card_action(
        ui,
        draw.look.theme,
        &head,
        |_| {},
        |ui| {
            render_output_extra(ui, draw, out);
            render_output(ui, draw, out);
            render_output_foot(ui, draw, out);
        },
    );
}

/// The action inside the output card; the thumbnailer has it under the cards.
fn render_output_foot(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // The thumbnailer's window has no side pane
    if draw.view.tool != Tool::Thumbnailer {
        render_foot(ui, draw, out);
    }
}

/// The rows of the output card before the name template (only the resizer has its format there).
fn render_output_extra(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // One tool adds rows
    if draw.view.tool == Tool::Resizer {
        render_resizer_output(ui, draw, out);
    }
}

/// A window with a file list: the list, the preview and the options pane.
fn render_batch(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let spec = ToolSpec {
        id: "s-it",
        toolbar: None,
        left: Some(Pane::LIST),
        right: Some(Pane::SIDE),
        footer: false,
        main: Pane::MAIN,
    };
    tool_frame(ui, draw.look.theme, &spec, |ui, part| {
        render_batch_part(ui, draw, out, part);
    });
}

/// One part of a batch window.
fn render_batch_part(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>, part: ToolPart) {
    // A batch window has no bands
    match part {
        ToolPart::Left => render_list(ui, draw, out),
        ToolPart::Right => render_side(ui, draw, out),
        ToolPart::Centre => render_preview(ui, draw),
        ToolPart::Toolbar | ToolPart::Footer => {}
    }
}

/// The thumbnailer: no preview, its cards fill the middle.
fn render_cards_window(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let spec = ToolSpec {
        id: "s-it",
        toolbar: None,
        left: Some(Pane::LIST),
        right: None,
        footer: false,
        main: Pane::MAIN,
    };
    tool_frame(ui, draw.look.theme, &spec, |ui, part| {
        render_cards_part(ui, draw, out, part);
    });
}

/// One part of the thumbnailer's window.
fn render_cards_part(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>, part: ToolPart) {
    // Only a list and a middle
    match part {
        ToolPart::Left => render_list(ui, draw, out),
        ToolPart::Centre => render_cards_main(ui, draw, out),
        ToolPart::Right | ToolPart::Toolbar | ToolPart::Footer => {}
    }
}

/// The two cards, the message, then the action.
fn render_cards_main(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_options_card(ui, draw, out);
    render_output_card(ui, draw, out);
    render_message(ui, draw);
    render_run(ui, draw, out);
}

/// The splitter: the picture, the output folder, the split layout card, the message and the action.
fn render_splitter(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let image = PathBox {
        ids: ("s-sp-image", "it-sp-image"),
        value: &draw.view.first,
        text: Text::Image,
        browse: "s-sp-browse-image",
        action: ToolAction::BrowseSlot(0),
    };
    render_path_box(ui, draw, out, image);
    // Where the pieces are written
    let folder = PathBox {
        ids: ("s-sp-folder", "it-folder"),
        value: &draw.values.output.0,
        text: Text::Folder,
        browse: "s-it-folder-browse",
        action: ToolAction::BrowseFolder,
    };
    render_path_box(ui, draw, out, folder);
    render_split_card(ui, draw, out);
    render_muted(ui, &draw.look, "s-sp-message", &draw.view.message);
    render_end_run(ui, draw, out, "s-sp-run");
}

/// A path typed or browsed: its label above, the box, then Browse….
struct PathBox<'a> {
    ids: (&'a str, &'a str),
    value: &'a str,
    text: Text,
    browse: &'a str,
    action: ToolAction,
}

/// Draws a [`PathBox`].
fn render_path_box(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>, path: PathBox<'_>) {
    let label = draw.look.i18n.tr(path.ids.1);
    field(ui, draw.look.theme, &label, None, |ui| {
        ui.horizontal(|ui| render_path_row(ui, draw, out, &label, path));
    });
}

/// The box takes what the button leaves.
fn render_path_row(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>, label: &str, path: PathBox<'_>) {
    // These Browse buttons are of the full control height
    let browse = (path.browse, "it-folder-browse");
    let push = Push {
        small: false,
        ..get_browse_push(draw)
    };
    let entry = TextField {
        id: path.ids.0,
        label,
        hint: "",
        kind: TextKind::Single,
        enabled: !draw.view.busy,
        width: get_field_width(ui, draw, browse, push),
    };
    let text = path.text;
    let make = |v| ToolAction::Text(text, v);
    render_field(ui, &draw.look, out, &entry, path.value, make);
    render_push(ui, &draw.look, out, browse, push, path.action);
}

/// The columns, the rows and a drawing of the grid.
fn render_split_card(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let title = draw.look.i18n.tr("it-sp-layout");
    let head = CardActionSpec {
        id: "s-sp-card",
        title: &title,
        icon: Some(get_tool_icon(draw.view.tool)),
    };
    let body = |ui: &mut Ui| render_split_rows(ui, draw, out);
    card_action(ui, draw.look.theme, &head, |_| {}, body);
}

/// The rows of the split layout card, columns first as the old card lists them.
fn render_split_rows(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let columns = ("s-sp-columns", "it-sp-columns", Field::SpColumns);
    render_count(ui, draw, out, columns, draw.values.sp.1);
    // Then the rows
    let rows = ("s-sp-rows", "it-sp-rows", Field::SpRows);
    render_count(ui, draw, out, rows, draw.values.sp.0);
    ui.horizontal(|ui| render_grid_line(ui, draw));
}

/// A count from 1 to 100 under or beside its label.
fn render_count(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ToolAction>,
    (id, key, field): (&str, &str, Field),
    value: f64,
) {
    render_labelled(ui, draw, key, |ui, label| {
        let how = ((1.0, 100.0), None, NUMBER_WIDTH);
        let make = |v| ToolAction::Num(field, v);
        render_unit_number(ui, &draw.look, out, (id, label), how, value, make);
    });
}

/// The drawing of the grid and its size in words.
fn render_grid_line(ui: &mut Ui, draw: &Draw<'_>) {
    render_split_grid(ui, &draw.look, draw.view.grid_cells);
    let words = with_colon(draw.look.i18n.tr("it-sp-grid"));
    render_grid_size(ui, &draw.look, "s-sp-grid", (&words, &draw.view.grid));
}

/// The action alone at the right end of its row.
fn render_end_run(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>, id: &str) {
    let push = Push {
        icon: Some(get_tool_icon(draw.view.tool)),
        primary: true,
        enabled: draw.view.can_run,
        small: false,
        width: 0.0,
    };
    // The row is as high as the button
    ui.horizontal(|ui| {
        let right = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(right, |ui| {
            let run = (id, draw.view.run_key);
            render_push(ui, &draw.look, out, run, push, ToolAction::Run);
        });
    });
}

/// The comparer: the two boxes and the view switch in the top bar, the empty state or the result under it.
fn render_comparer_part(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>, part: ToolPart) {
    // Only a top bar and a middle
    match part {
        ToolPart::Toolbar => render_compare_bar(ui, draw, out),
        ToolPart::Centre => render_compare_body(ui, draw, out),
        ToolPart::Left | ToolPart::Right | ToolPart::Footer => {}
    }
}

/// Image 1, Image 2 and, at the right end, how to compare them.
fn render_compare_bar(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // The boxes give way when the window is narrower than the old one
    let width = get_slot_width(ui.available_width());
    let first = PathBox {
        ids: ("s-cp-first", "it-cp-image1"),
        value: &draw.view.first,
        text: Text::Image,
        browse: "s-cp-choose-first",
        action: ToolAction::BrowseSlot(0),
    };
    render_compare_slot(ui, draw, out, first, width);
    // The second picture stands a little apart (`.tool-gap`)
    ui.add_space(SLOT_GAP);
    let second = PathBox {
        ids: ("s-cp-second", "it-cp-image2"),
        value: &draw.view.second,
        text: Text::SecondImage,
        browse: "s-cp-choose-second",
        action: ToolAction::BrowseSlot(1),
    };
    render_compare_slot(ui, draw, out, second, width);
    let right = egui::Layout::right_to_left(egui::Align::Center);
    ui.with_layout(right, |ui| render_compare_modes(ui, draw, out));
}

/// How wide each path box is in a bar `bar` wide: half of what the names, buttons and the switch leave, at most `.w-lg`.
fn get_slot_width(bar: f32) -> f32 {
    ((bar - SLOT_FIXED) / 2.0).clamp(SLOT_MIN, SLOT_WIDTH)
}

/// One picture of the top bar: its name, its path and Choose….
fn render_compare_slot(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ToolAction>,
    path: PathBox<'_>,
    width: f32,
) {
    let label = draw.look.i18n.tr(path.ids.1);
    render_strong(ui, &draw.look, &label);
    let entry = TextField {
        id: path.ids.0,
        label: &label,
        hint: "",
        kind: TextKind::Single,
        enabled: true,
        width,
    };
    // A typed path is taken at once
    let text = path.text;
    let make = |v| ToolAction::Text(text, v);
    render_mono_field(ui, &draw.look, out, &entry, path.value, make);
    let push = Push {
        icon: None,
        primary: false,
        enabled: true,
        small: true,
        width: 0.0,
    };
    let choose = (path.browse, "it-cp-choose");
    render_push(ui, &draw.look, out, choose, push, path.action);
}

/// Slider or Diff View.
fn render_compare_modes(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // The two words of the old segmented control
    let options = [
        ("s-cp-mode-slider".to_owned(), draw.look.i18n.tr("it-cp-slider")),
        ("s-cp-mode-diff".to_owned(), draw.look.i18n.tr("it-cp-diff")),
    ];
    let label = draw.look.i18n.tr("it-cp-mode");
    let ids = ("s-cp-mode", label.as_str());
    let at = draw.values.cp.1;
    render_seg(ui, &draw.look, out, ids, &options, at, |i| {
        ToolAction::Pick(Pick::CpMode, i)
    });
}

/// Until both pictures are compared, what to do; then the result.
fn render_compare_body(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // The result replaces the placeholder
    if draw.view.has_comparison {
        render_comparison(ui, draw, out);
    } else {
        render_comparer_empty(ui, draw);
    }
}

/// The comparer before two pictures are chosen, in the middle of the window.
fn render_comparer_empty(ui: &mut Ui, draw: &Draw<'_>) {
    // Glyph, what to do, and why nothing shows yet
    ui.add_space((ui.available_height() - COMPARE_EMPTY).max(0.0) / 2.0);
    let words = draw.look.i18n.tr("it-cp-placeholder");
    let ids = ("s-cp-placeholder", "s-cp-status");
    let text = (words.as_str(), draw.view.status.as_str());
    empty_block_hinted(ui, draw.look.theme, ids, Icon::Columns2, text);
}

/// The comparer's result: the picture, the slider of its mode and the similarity line.
fn render_comparison(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let frame = egui::Frame::new().inner_margin(RESULT_PAD);
    frame.show(ui, |ui| render_comparison_rows(ui, draw, out));
}

/// The rows of the result, the picture taking what the others leave.
fn render_comparison_rows(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    ui.spacing_mut().item_spacing.y = RESULT_GAP;
    let height = ui.available_height() - get_result_room(draw.values.cp.1);
    let name = draw.view.preview_title.clone();
    render_picture_box(ui, draw, ("s-cp-diff", &name), height);
    // Only the Slider mode has the slider
    if draw.values.cp.1 == 0 {
        render_compare_slider(ui, draw, out);
    }
    ui.horizontal(|ui| render_compare_line(ui, draw));
}

/// What the rows under the picture take: the similarity line, and the slider in its mode.
fn get_result_room(mode: usize) -> f32 {
    // A slider row is a text line high too
    match mode {
        0 => 2.0 * (LINE_HEIGHT + RESULT_GAP),
        _ => LINE_HEIGHT + RESULT_GAP,
    }
}

/// The slider of the Slider mode.
fn render_compare_slider(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let ids = ("s-cp-slider", "it-cp-position");
    render_slide(ui, draw, out, ids, draw.values.cp.0, Field::CpSlider);
}

/// The similarity at the left, the status at the right.
fn render_compare_line(ui: &mut Ui, draw: &Draw<'_>) {
    render_text(ui, &draw.look, "s-cp-similarity", &draw.view.similarity);
    let right = egui::Layout::right_to_left(egui::Align::Center);
    ui.with_layout(right, |ui| {
        render_muted(ui, &draw.look, "s-cp-status", &draw.view.status);
    });
}

/// The icon converter's picture side: the path, then the drop zone or the picture, then its size.
fn render_icon_main(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let image = PathBox {
        ids: ("s-ic-image", "it-sp-image"),
        value: &draw.view.first,
        text: Text::Image,
        browse: "s-ic-browse",
        action: ToolAction::BrowseSlot(0),
    };
    render_path_box(ui, draw, out, image);
    // Without a picture the drop zone takes its place
    if draw.view.empty {
        render_icon_drop(ui, draw);
    } else {
        render_icon_picture(ui, draw);
    }
}

/// Where to drop a picture.
fn render_icon_drop(ui: &mut Ui, draw: &Draw<'_>) {
    // The two lines of the old zone, over all the height left
    let title = draw.look.i18n.tr("it-ic-drop");
    let hint = draw.look.i18n.tr("it-ic-drop-hint");
    let words = (title.as_str(), hint.as_str());
    let height = ui.available_height();
    drop_zone_filling(ui, draw.look.theme, "s-ic-drop", Icon::ImagePlus, words, height);
}

/// The chosen picture in its box, its size in pixels under it.
fn render_icon_picture(ui: &mut Ui, draw: &Draw<'_>) {
    let size = &draw.view.picture_size;
    // The size line needs its own room under the box
    let room = get_line_room(size, ui.spacing().item_spacing.y);
    let alt = draw.look.i18n.tr("it-ic-preview");
    render_picture_box(ui, draw, ("s-ic-preview", &alt), ui.available_height() - room);
    render_hint_line(ui, draw, "s-ic-size", size);
}

/// What the size line and the gap above it take.
fn get_line_room(line: &str, gap: f32) -> f32 {
    // No line, no room
    if line.is_empty() {
        return 0.0;
    }
    LINE_HEIGHT + gap
}

/// A secondary line under a box; without words it is left out altogether.
fn render_hint_line(ui: &mut Ui, draw: &Draw<'_>, id: &str, text: &str) {
    // An empty line would still take a gap
    if !text.is_empty() {
        render_muted(ui, &draw.look, id, text);
    }
}

/// A bordered box `height` high with the picture in its middle, never enlarged.
fn render_picture_box(ui: &mut Ui, draw: &Draw<'_>, (id, name): (&str, &str), height: f32) {
    // Inset fill and a 1 px border, as `.preview`
    let p = draw.look.theme.palette();
    let size = Vec2::new(ui.available_width(), height.max(PREVIEW_MIN));
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let line = egui::Stroke::new(1.0, p.border);
    ui.painter()
        .rect(rect, RADIUS_SM, p.bg_inset, line, egui::StrokeKind::Inside);
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_label(ui.ctx(), &response, name);
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(1.0)));
    render_preview_content(&mut inside, draw);
}

/// The icon converter's cards, the message and Convert….
fn render_icon_side(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // The two cards, the message, then the action as wide as the side
    render_sizes_card(ui, draw, out);
    render_depth_card(ui, draw, out);
    render_muted(ui, &draw.look, "s-ic-message", &draw.view.message);
    // The action as wide as the side
    let push = Push {
        icon: Some(get_tool_icon(draw.view.tool)),
        primary: true,
        enabled: draw.view.can_run,
        small: false,
        width: ui.available_width(),
    };
    let run = ("s-ic-run", draw.view.run_key);
    render_push(ui, &draw.look, out, run, push, ToolAction::Run);
}

/// One box per standard size.
fn render_sizes_card(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let title = draw.look.i18n.tr("it-ic-sizes");
    let head = CardActionSpec {
        id: "s-ic-sizes",
        title: &title,
        icon: Some(Icon::Ruler),
    };
    let body = |ui: &mut Ui| render_icon_sizes(ui, draw, out);
    card_action(ui, draw.look.theme, &head, |_| {}, body);
}

/// The two bit depths.
fn render_depth_card(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let title = draw.look.i18n.tr("it-ic-depth");
    let head = CardActionSpec {
        id: "s-ic-depth-card",
        title: &title,
        icon: None,
    };
    let body = |ui: &mut Ui| render_depths(ui, draw, out);
    card_action(ui, draw.look.theme, &head, |_| {}, body);
}

/// 8 bits first, as the old card lists them; the model counts 32 bits first.
fn render_depths(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // Words as the old radios say them
    let options = [
        ("s-ic-depth-8".to_owned(), draw.look.i18n.tr("it-ic-depth-8")),
        ("s-ic-depth-32".to_owned(), draw.look.i18n.tr("it-ic-depth-32")),
    ];
    let at = get_other_of_two(draw.values.ic_depth);
    let ids = ("s-ic-depth", "it-ic-depth");
    render_radio(ui, &draw.look, out, ids, &options, at, |i| {
        ToolAction::Pick(Pick::IcDepth, get_other_of_two(i))
    });
}

/// One check box per standard size.
fn render_icon_sizes(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // One check box per standard size
    for size in ICON_SIZES {
        render_icon_size(ui, draw, out, size);
    }
}

/// The check box of one icon size.
fn render_icon_size(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>, size: u32) {
    // One icon size checkbox, ticked when selected
    let on = draw.values.ic_sizes.contains(&size);
    let id = format!("s-ic-size-{size}");
    let args = [("size", MessageArg::Int(i64::from(size)))];
    let label = draw.look.i18n.tr_args("it-icon-size", &args, None);
    render_check_text(ui, &draw.look, out, (&id, &label), on, move |checked| {
        ToolAction::IconSize(size, checked)
    });
}

/// Draws a whole tool window and returns what the user did.
pub fn show_tool(ui: &mut Ui, draw: &Draw<'_>) -> Vec<ToolAction> {
    let mut out = Vec::new();
    // Each tool has its own layout
    match draw.view.tool {
        Tool::Splitter => render_splitter_panel(ui, draw, &mut out),
        Tool::Comparer => render_comparer_panel(ui, draw, &mut out),
        Tool::Icon => render_icon_panel(ui, draw, &mut out),
        Tool::Thumbnailer => render_cards_window(ui, draw, &mut out),
        Tool::Combiner | Tool::Resizer | Tool::Converter | Tool::Watermark => {
            render_batch(ui, draw, &mut out);
        }
    }
    out
}

/// The splitter's window: one padded column.
fn render_splitter_panel(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let spec = get_column_spec("s-sp");
    tool_frame(ui, draw.look.theme, &spec, |ui, _| {
        render_splitter(ui, draw, out);
    });
}

/// A window that is one padded column (`.p20 .v.g16`).
fn get_column_spec(id: &str) -> ToolSpec<'_> {
    ToolSpec {
        id,
        toolbar: None,
        left: None,
        right: None,
        footer: false,
        main: COLUMN,
    }
}

/// The comparer's window: the top bar over the middle.
fn render_comparer_panel(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let spec = ToolSpec {
        id: "s-cp",
        toolbar: Some(sx_ui_kit::theme::generated::H_MD),
        left: None,
        right: None,
        footer: false,
        main: BARE,
    };
    tool_frame(ui, draw.look.theme, &spec, |ui, part| {
        render_comparer_part(ui, draw, out, part);
    });
}

/// The icon converter's window: the picture and, at the right, its options.
fn render_icon_panel(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let spec = ToolSpec {
        id: "s-ic",
        toolbar: None,
        left: None,
        right: Some(Pane::SIDE),
        footer: false,
        main: Pane::MAIN,
    };
    tool_frame(ui, draw.look.theme, &spec, |ui, part| {
        render_icon_part(ui, draw, out, part);
    });
}

/// One part of the icon converter's window.
fn render_icon_part(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>, part: ToolPart) {
    // Only a middle and a side
    match part {
        ToolPart::Centre => render_icon_main(ui, draw, out),
        ToolPart::Right => render_icon_side(ui, draw, out),
        ToolPart::Left | ToolPart::Toolbar | ToolPart::Footer => {}
    }
}
