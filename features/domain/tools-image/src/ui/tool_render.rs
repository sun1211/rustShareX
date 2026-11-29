//! Drawing of the eight image tool windows (S-TOOL-01..08). Every branch is one `render_*` call (convention §8); what
//! to show was decided by the model's view.

use super::tool_model::{Field, Flag, ICON_SIZES, POSITIONS, Pick, Text, ToolAction, ToolView};
use super::widgets::{
    Choice, Field as TextField, Look, render_button, render_check, render_error, render_field, render_number,
    render_picture, render_primary, render_radio, render_select, render_slider, render_text,
};
use crate::tools::Tool;
use egui::{TextureHandle, Ui, Vec2};
use sx_ui_kit::a11y;
use sx_ui_kit::widgets::TextKind;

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
    (id, key): (&str, &str),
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
        width: 220.0,
    };
    render_select(ui, &draw.look, out, &choice, move |i| ToolAction::Pick(pick, i));
}

/// A radio group whose ids are `<id>-<name>`.
fn render_choices(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ToolAction>,
    (id, key): (&str, &str),
    names: &[String],
    at: usize,
    pick: Pick,
) {
    let options: Vec<(String, String)> = names
        .iter()
        .map(|n| (format!("{id}-{}", n.to_lowercase()), n.clone()))
        .collect();
    render_radio(ui, &draw.look, out, (id, key), &options, at, move |i| {
        ToolAction::Pick(pick, i)
    });
}

/// A number box.
fn render_num(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ToolAction>,
    ids: (&str, &str),
    range: (f64, f64),
    value: f64,
    field: Field,
) {
    render_number(
        ui,
        &draw.look,
        out,
        ids,
        (range.0, range.1, 1.0),
        value,
        move |v| ToolAction::Num(field, v),
    );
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
    render_slider(ui, &draw.look, out, ids, (0.0, 100.0), value, move |v| {
        ToolAction::Num(field, v)
    });
}

/// A single-line text box.
fn render_line(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ToolAction>,
    ids: (&str, &str),
    value: &str,
    text: Text,
) {
    let label = draw.look.i18n.tr(ids.1);
    let field = TextField {
        id: ids.0,
        label: &label,
        hint: "",
        kind: TextKind::Single,
        enabled: !draw.view.busy,
        width: 220.0,
    };
    render_field(ui, &draw.look, out, &field, value, move |v| {
        ToolAction::Text(text, v)
    });
}

/// A button.
fn render_act(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<ToolAction>,
    ids: (&str, &str),
    action: ToolAction,
    enabled: bool,
) {
    render_button(ui, &draw.look, out, ids, action, enabled);
}

/// The file list: count, rows and the buttons.
fn render_list(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_text(ui, &draw.look, "s-it-count", &draw.view.count);
    // An empty list says how to fill it
    if draw.view.empty {
        render_text(ui, &draw.look, "s-it-empty", &draw.look.i18n.tr("it-empty"));
    }
    // One selectable row per picture
    for (index, name) in draw.view.rows.iter().enumerate() {
        render_row(ui, draw, out, index, name);
    }
    ui.horizontal(|ui| {
        render_act(
            ui,
            draw,
            out,
            ("s-it-add", "it-add"),
            ToolAction::Add,
            !draw.view.busy,
        );
        render_act(
            ui,
            draw,
            out,
            ("s-it-remove", "it-remove"),
            ToolAction::Remove,
            draw.view.selected.is_some(),
        );
    });
    // Only the combiner orders its pictures
    if draw.view.has_move {
        render_move(ui, draw, out);
    }
}

/// Up and Down.
fn render_move(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let enabled = draw.view.selected.is_some();
    ui.horizontal(|ui| {
        render_act(ui, draw, out, ("s-it-up", "it-up"), ToolAction::Up, enabled);
        render_act(ui, draw, out, ("s-it-down", "it-down"), ToolAction::Down, enabled);
    });
}

/// One row of the list.
fn render_row(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>, index: usize, name: &str) {
    let selected = draw.view.selected == Some(index);
    let response = ui.selectable_label(selected, name);
    a11y::annotate(ui.ctx(), &response, &format!("s-it-row-{index}"));
    a11y::set_label(ui.ctx(), &response, name);
    // A click selects the row
    if response.clicked() {
        out.push(ToolAction::Select(index));
    }
}

/// The preview picture with its title and failure.
fn render_preview(ui: &mut Ui, draw: &Draw<'_>) {
    render_text(ui, &draw.look, "s-it-preview-title", &draw.view.preview_title);
    render_picture(
        ui,
        "s-it-preview",
        &draw.view.preview_title,
        draw.texture,
        Vec2::new(300.0, 260.0),
    );
    // A failed preview says why
    if !draw.view.preview_error.is_empty() {
        render_error(ui, &draw.look, "s-it-preview-error", &draw.view.preview_error);
    }
}

/// The output card: folder, name template and the tool's own extra rows.
fn render_output(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_line(
        ui,
        draw,
        out,
        ("s-it-folder", "it-folder"),
        &draw.values.output.0,
        Text::Folder,
    );
    render_act(
        ui,
        draw,
        out,
        ("s-it-folder-browse", "it-folder-browse"),
        ToolAction::BrowseFolder,
        !draw.view.busy,
    );
    render_line(
        ui,
        draw,
        out,
        ("s-it-template", "it-template"),
        &draw.values.output.1,
        Text::Template,
    );
}

/// The message line and the run button.
fn render_foot(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_text(ui, &draw.look, "s-it-message", &draw.view.message);
    let run = ("s-it-run", draw.view.run_key);
    render_primary(ui, &draw.look, out, run, ToolAction::Run, draw.view.can_run);
}

/// The resizer's options.
fn render_resizer(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let rs = &draw.values.rs;
    render_num(
        ui,
        draw,
        out,
        ("s-rs-width", "it-width"),
        (1.0, 10000.0),
        rs.0,
        Field::RsWidth,
    );
    render_num(
        ui,
        draw,
        out,
        ("s-rs-height", "it-height"),
        (1.0, 10000.0),
        rs.1,
        Field::RsHeight,
    );
    let modes = ["Fill".to_owned(), "Fit".to_owned(), "Stretch".to_owned()];
    render_choices(
        ui,
        draw,
        out,
        ("s-rs-mode", "it-rs-mode"),
        &modes,
        rs.2,
        Pick::RsMode,
    );
    render_choice(
        ui,
        draw,
        out,
        ("s-rs-format", "it-rs-format"),
        &["PNG", "JPEG"],
        rs.3,
        Pick::RsFormat,
    );
    // The JPEG options appear with the JPEG format
    if draw.view.show_jpeg {
        render_resizer_jpeg(ui, draw, out);
    }
}

/// The resizer's JPEG quality and background.
fn render_resizer_jpeg(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_text(ui, &draw.look, "s-rs-jpeg", &draw.look.i18n.tr("it-rs-quality"));
    render_slide(
        ui,
        draw,
        out,
        ("s-rs-quality", "it-rs-quality"),
        draw.values.rs.4,
        Field::RsQuality,
    );
    render_line(
        ui,
        draw,
        out,
        ("s-rs-background", "it-background"),
        &draw.view.background,
        Text::Background,
    );
}

/// The thumbnailer's options.
fn render_thumbnailer(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let th = draw.values.th;
    render_num(
        ui,
        draw,
        out,
        ("s-th-width", "it-width"),
        (1.0, 10000.0),
        th.0,
        Field::ThWidth,
    );
    render_num(
        ui,
        draw,
        out,
        ("s-th-height", "it-height"),
        (1.0, 10000.0),
        th.1,
        Field::ThHeight,
    );
    render_slide(
        ui,
        draw,
        out,
        ("s-th-quality", "it-th-quality"),
        th.2,
        Field::ThQuality,
    );
}

/// The converter's options.
fn render_converter(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let cv = &draw.values.cv;
    render_choice(
        ui,
        draw,
        out,
        ("s-cv-format", "it-cv-format"),
        &["PNG", "JPEG", "WEBP", "GIF", "BMP"],
        cv.0,
        Pick::CvFormat,
    );
    // Only JPEG and WebP have a quality
    if draw.view.cv_quality {
        render_converter_quality(ui, draw, out);
    }
    // Each format has its own rows
    if draw.view.cv_png {
        render_converter_png(ui, draw, out);
    }
    // BMP has no extra options, only its note
    if draw.view.cv_bmp {
        render_choice(
            ui,
            draw,
            out,
            ("s-cv-bmp-depth", "it-cv-depth"),
            &["Automatic", "32 bits", "24 bits"],
            cv.5,
            Pick::CvBmpDepth,
        );
    }
    // GIF has no extra options, only its note
    if draw.view.cv_gif {
        render_choice(
            ui,
            draw,
            out,
            ("s-cv-gif-quality", "it-cv-gif"),
            &["Default", "Bit8", "Octree", "Adaptive"],
            cv.6,
            Pick::CvGif,
        );
    }
    // JPEG shows quality and chroma rows
    if draw.view.cv_jpeg {
        render_converter_jpeg(ui, draw, out);
    }
    // WebP shows the lossless switch
    if draw.view.cv_webp {
        render_check(
            ui,
            &draw.look,
            out,
            ("s-cv-webp-lossless", "it-cv-lossless"),
            draw.values.cv_lossless,
            |on| ToolAction::Flag(Flag::CvLossless, on),
        );
    }
    // Formats without alpha get a background colour
    if draw.view.cv_background {
        render_line(
            ui,
            draw,
            out,
            ("s-cv-background", "it-background"),
            &draw.view.background,
            Text::Background,
        );
    }
}

/// The quality row with the WebP effort hint.
fn render_converter_quality(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_text(
        ui,
        &draw.look,
        "s-cv-quality-row",
        &draw.look.i18n.tr("it-cv-quality"),
    );
    render_slide(
        ui,
        draw,
        out,
        ("s-cv-quality", "it-cv-quality"),
        draw.values.cv.1,
        Field::CvQuality,
    );
    // Only the lossless WebP has the hint
    if draw.view.cv_webp {
        render_text(ui, &draw.look, "s-cv-effort-hint", &draw.view.cv_hint);
    }
}

/// The PNG rows.
fn render_converter_png(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // PNG card: filter and compression level
    let cv = &draw.values.cv;
    render_text(ui, &draw.look, "s-cv-png", &draw.look.i18n.tr("it-cv-png"));
    render_choice(
        ui,
        draw,
        out,
        ("s-cv-png-depth", "it-cv-depth"),
        &["Automatic", "32 bits", "24 bits"],
        cv.3,
        Pick::CvPngDepth,
    );
    render_num(
        ui,
        draw,
        out,
        ("s-cv-png-level", "it-cv-level"),
        (0.0, 9.0),
        cv.2,
        Field::CvPngLevel,
    );
    let filters = [
        "Automatic (all filters)",
        "No filtering",
        "Sub (left pixel)",
        "Up (pixel above)",
        "Average (left and above)",
        "Paeth (prediction)",
    ];
    render_choice(
        ui,
        draw,
        out,
        ("s-cv-png-filter", "it-cv-filter"),
        &filters,
        cv.4,
        Pick::CvPngFilter,
    );
}

/// The JPEG rows with the subsampling hint.
fn render_converter_jpeg(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_text(ui, &draw.look, "s-cv-jpeg", &draw.view.cv_jpeg_hint);
    let names = [
        "4:2:0 (smaller files)",
        "4:2:2 (balanced)",
        "4:4:4 (full color resolution)",
    ];
    render_choice(
        ui,
        draw,
        out,
        ("s-cv-jpeg-sub", "it-cv-sub"),
        &names,
        draw.values.cv.7,
        Pick::CvJpegSub,
    );
}

/// The watermark's options.
fn render_watermark(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    let wm = &draw.values.wm;
    let types = ["Text".to_owned(), "Image".to_owned()];
    render_choices(
        ui,
        draw,
        out,
        ("s-wm-type", "it-wm-type"),
        &types,
        wm.0,
        Pick::WmType,
    );
    // A text watermark has its text and colour, an image watermark its picture and scale
    if draw.view.wm_text {
        render_watermark_text(ui, draw, out);
    } else {
        render_watermark_image(ui, draw, out);
    }
    render_positions(ui, draw, out);
    render_num(
        ui,
        draw,
        out,
        ("s-wm-margin", "it-wm-margin"),
        (0.0, 10000.0),
        wm.3,
        Field::WmMargin,
    );
    render_slide(
        ui,
        draw,
        out,
        ("s-wm-opacity", "it-wm-opacity"),
        wm.4,
        Field::WmOpacity,
    );
    render_num(
        ui,
        draw,
        out,
        ("s-wm-rotation", "it-wm-rotation"),
        (-180.0, 180.0),
        wm.6,
        Field::WmRotation,
    );
}

/// The text watermark rows.
fn render_watermark_text(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // Text watermark card: text, font and colour
    let wm = &draw.values.wm;
    render_text(ui, &draw.look, "s-wm-text-card", &draw.look.i18n.tr("it-wm-text"));
    render_line(ui, draw, out, ("s-wm-text", "it-wm-text"), &wm.1, Text::WmText);
    render_num(
        ui,
        draw,
        out,
        ("s-wm-size", "it-wm-size"),
        (1.0, 500.0),
        wm.2,
        Field::WmSize,
    );
    render_line(
        ui,
        draw,
        out,
        ("s-wm-color", "it-wm-color"),
        &draw.view.wm_color,
        Text::WmColor,
    );
}

/// The image watermark rows.
fn render_watermark_image(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_text(
        ui,
        &draw.look,
        "s-wm-image-card",
        &draw.look.i18n.tr("it-wm-image"),
    );
    render_line(
        ui,
        draw,
        out,
        ("s-wm-image", "it-wm-image"),
        &draw.values.wm_image,
        Text::WmImage,
    );
    render_act(
        ui,
        draw,
        out,
        ("s-wm-image-browse", "it-folder-browse"),
        ToolAction::BrowseWatermark,
        !draw.view.busy,
    );
    render_num(
        ui,
        draw,
        out,
        ("s-wm-scale", "it-wm-scale"),
        (1.0, 100.0),
        draw.values.wm.5,
        Field::WmScale,
    );
}

/// The nine position squares.
fn render_positions(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // The squares are named after their place in the picture
    let places = [
        "top-left",
        "top-center",
        "top-right",
        "middle-left",
        "center",
        "middle-right",
        "bottom-left",
        "bottom-center",
        "bottom-right",
    ];
    let names: Vec<String> = places
        .iter()
        .take(POSITIONS.len())
        .map(|n| (*n).to_owned())
        .collect();
    render_choices(
        ui,
        draw,
        out,
        ("s-wm-position", "it-wm-position"),
        &names,
        draw.view.position,
        Pick::WmPosition,
    );
}

/// The combiner's options.
fn render_combiner(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // Combiner card: orientation, alignment and spacing
    let cb = &draw.values.cb;
    let orientations = ["Vertical".to_owned(), "Horizontal".to_owned()];
    render_choices(
        ui,
        draw,
        out,
        ("s-cb-orientation", "it-cb-orientation"),
        &orientations,
        cb.0,
        Pick::CbOrientation,
    );
    render_choices(
        ui,
        draw,
        out,
        ("s-cb-alignment", "it-cb-alignment"),
        &draw.view.alignments,
        cb.1,
        Pick::CbAlignment,
    );
    render_num(
        ui,
        draw,
        out,
        ("s-cb-space", "it-cb-space"),
        (0.0, 1000.0),
        cb.2,
        Field::CbSpace,
    );
    render_num(
        ui,
        draw,
        out,
        ("s-cb-wrap", "it-cb-wrap"),
        (0.0, 1000.0),
        cb.3,
        Field::CbWrap,
    );
    render_check(
        ui,
        &draw.look,
        out,
        ("s-cb-autofill", "it-cb-autofill"),
        draw.values.cb_fill,
        |on| ToolAction::Flag(Flag::CbFill, on),
    );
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

/// The right column of a batch window: options, output, message and the run button.
fn render_side(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_options(ui, draw, out);
    // The combiner has no output card, its result goes to the workflow
    if draw.view.has_output {
        render_output(ui, draw, out);
    }
    render_foot(ui, draw, out);
}

/// A window with a file list.
fn render_batch(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    egui::Panel::left("s-it-list-panel")
        .exact_size(210.0)
        .show(ui, |ui| render_list(ui, draw, out));
    egui::Panel::right("s-it-side-panel")
        .exact_size(330.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .show(ui, |ui| render_side(ui, draw, out))
                .inner
        });
    egui::CentralPanel::default().show(ui, |ui| render_preview(ui, draw));
}

/// The splitter.
fn render_splitter(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // Splitter card: the picture, grid size and split action
    render_text(ui, &draw.look, "s-sp-image", &draw.view.first);
    render_act(
        ui,
        draw,
        out,
        ("s-sp-browse-image", "it-folder-browse"),
        ToolAction::BrowseSlot(0),
        !draw.view.busy,
    );
    render_num(
        ui,
        draw,
        out,
        ("s-sp-rows", "it-sp-rows"),
        (1.0, 100.0),
        draw.values.sp.0,
        Field::SpRows,
    );
    render_num(
        ui,
        draw,
        out,
        ("s-sp-columns", "it-sp-columns"),
        (1.0, 100.0),
        draw.values.sp.1,
        Field::SpColumns,
    );
    render_text(ui, &draw.look, "s-sp-grid", &draw.view.grid);
    render_line(
        ui,
        draw,
        out,
        ("s-sp-folder", "it-folder"),
        &draw.values.output.0,
        Text::Folder,
    );
    render_act(
        ui,
        draw,
        out,
        ("s-it-folder-browse", "it-folder-browse"),
        ToolAction::BrowseFolder,
        !draw.view.busy,
    );
    render_text(ui, &draw.look, "s-sp-message", &draw.view.message);
    render_primary(
        ui,
        &draw.look,
        out,
        ("s-sp-run", draw.view.run_key),
        ToolAction::Run,
        draw.view.can_run,
    );
}

/// The comparer's picture slots and result.
fn render_comparer(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    render_text(ui, &draw.look, "s-cp-first", &draw.view.first);
    render_act(
        ui,
        draw,
        out,
        ("s-cp-choose-first", "it-cp-first"),
        ToolAction::BrowseSlot(0),
        true,
    );
    render_text(ui, &draw.look, "s-cp-second", &draw.view.second);
    render_act(
        ui,
        draw,
        out,
        ("s-cp-choose-second", "it-cp-second"),
        ToolAction::BrowseSlot(1),
        true,
    );
    // Without a comparison the placeholder and the status explain what is missing
    if draw.view.has_comparison {
        render_comparison(ui, draw, out);
    } else {
        render_comparer_empty(ui, draw);
    }
}

/// The comparer before two pictures are chosen.
fn render_comparer_empty(ui: &mut Ui, draw: &Draw<'_>) {
    render_text(
        ui,
        &draw.look,
        "s-cp-placeholder",
        &draw.look.i18n.tr("it-cp-placeholder"),
    );
    render_text(ui, &draw.look, "s-cp-status", &draw.view.status);
}

/// The comparer's result: similarity, mode, slider and the difference picture.
fn render_comparison(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // Comparer card: similarity text and the view mode
    render_text(ui, &draw.look, "s-cp-similarity", &draw.view.similarity);
    let modes = ["Slider".to_owned(), "Diff".to_owned()];
    render_choices(
        ui,
        draw,
        out,
        ("s-cp-mode", "it-cp-mode"),
        &modes,
        draw.values.cp.1,
        Pick::CpMode,
    );
    render_slide(
        ui,
        draw,
        out,
        ("s-cp-slider", "it-cp-slider"),
        draw.values.cp.0,
        Field::CpSlider,
    );
    render_picture(
        ui,
        "s-cp-diff",
        &draw.view.preview_title,
        draw.texture,
        Vec2::new(400.0, 300.0),
    );
}

/// The icon converter.
fn render_icon(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    // Without a picture the drop hint shows
    if draw.view.empty {
        render_text(ui, &draw.look, "s-ic-drop", &draw.look.i18n.tr("it-ic-drop"));
    }
    render_text(ui, &draw.look, "s-ic-image", &draw.view.first);
    render_act(
        ui,
        draw,
        out,
        ("s-ic-browse", "it-folder-browse"),
        ToolAction::BrowseSlot(0),
        !draw.view.busy,
    );
    render_picture(
        ui,
        "s-ic-preview",
        &draw.view.first,
        draw.texture,
        Vec2::new(96.0, 96.0),
    );
    // The standard sizes sit in one row
    ui.horizontal_wrapped(|ui| render_icon_sizes(ui, draw, out));
    render_text(ui, &draw.look, "s-ic-size", &draw.view.icon_label);
    let depths = ["32".to_owned(), "8".to_owned()];
    render_choices(
        ui,
        draw,
        out,
        ("s-ic-depth", "it-ic-depth"),
        &depths,
        draw.values.ic_depth,
        Pick::IcDepth,
    );
    render_text(ui, &draw.look, "s-ic-message", &draw.view.message);
    render_primary(
        ui,
        &draw.look,
        out,
        ("s-ic-run", draw.view.run_key),
        ToolAction::Run,
        draw.view.can_run,
    );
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
    let key = format!("it-ic-size-{size}");
    render_check(ui, &draw.look, out, (&id, &key), on, move |checked| {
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
        Tool::Combiner | Tool::Resizer | Tool::Converter | Tool::Watermark | Tool::Thumbnailer => {
            render_batch(ui, draw, &mut out);
        }
    }
    out
}

/// The splitter in a panel.
fn render_splitter_panel(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    egui::CentralPanel::default().show(ui, |ui| render_splitter(ui, draw, out));
}

/// The comparer in a panel.
fn render_comparer_panel(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    egui::CentralPanel::default().show(ui, |ui| render_comparer(ui, draw, out));
}

/// The icon converter in a panel.
fn render_icon_panel(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<ToolAction>) {
    egui::CentralPanel::default().show(ui, |ui| render_icon(ui, draw, out));
}
