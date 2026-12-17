//! Drawing of the directory indexer window (S-TOOL-21): a toolbar over two panes, the options at the left and the generated
//! output at the right. Every branch is one `render_*` call (convention §8).
//!
//! Original: `DirectoryIndexerForm`. Ported from: `$TS packages/ui-dom/src/tools/directory-indexer/directory-indexer-window.tsx`.

use super::model::{IndexerAction, IndexerView};
use crate::data_tools::ui::kit::{Look, render_check};
use egui::{Align, Layout, RichText, Ui, vec2};
use sx_ui_kit::a11y;
use sx_ui_kit::fonts;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, H_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, CardActionSpec, NumberFieldSpec, Pane, SegmentSpec, StatusKind, TextAreaSpec,
    TextFieldSpec, TextKind, ToolPart, ToolSpec, badge, badge_success, banner, button_ex, card_action,
    empty_block_hinted, field, hint_label, number_field, progress_bar, segmented_choice, text_area_filling,
    text_field_mono, tool_frame, tool_row,
};

/// The options pane (`.tool-side.tool-indexer-options`): 330 px wide with 16 px of padding, its cards 12 px apart.
const LEFT: Pane = Pane {
    width: 330.0,
    pad: 16,
    gap: 12.0,
};
/// The output pane (`.tool-main`).
const MAIN: Pane = Pane {
    width: 0.0,
    pad: 16,
    gap: 8.0,
};
/// The width of the folder box on the bar (`.w-xl`).
const FOLDER_WIDTH: f32 = 360.0;
/// The width of the depth box (`.w-sm`).
const DEPTH_WIDTH: f32 = 110.0;
/// The space between a button and the box beside it (`.g8`).
const FIELD_GAP: f32 = 8.0;
/// The space between the buttons under the output (`.g8`).
const ACTION_GAP: f32 = 8.0;
/// The height of the heading's row: the state pill is the tallest part.
const HEAD_ROW: f32 = 22.0;
/// The height of the heading's row while it has no pill: the heading's own line.
const HEAD_LINE: f32 = 20.0;
/// The size and line height of the heading (`.heading`).
const HEAD_FONT: (f32, f32) = (15.0, 20.0);
/// The height of a note line (`.small`: 12 px on a 16 px line).
const NOTE_LINE: f32 = 16.0;
/// The height of the invitation block with its hint line.
const EMPTY_HEIGHT: f32 = 144.0;
/// The ids of the format segments, in the order of the formats.
const FORMAT_IDS: [&str; 4] = [
    "s-ix-format-html",
    "s-ix-format-txt",
    "s-ix-format-xml",
    "s-ix-format-json",
];

/// The kit spec of a button of the window.
fn get_spec<'a>(
    id: &'a str,
    label: &'a str,
    icon: Option<Icon>,
    (variant, height): (ButtonVariant, f32),
) -> ButtonSpec<'a> {
    ButtonSpec {
        id,
        label,
        icon,
        hint: None,
        variant,
        active: false,
        enabled: true,
        height,
    }
}

/// A button with its words and glyph; a click reports `action`.
fn render_push(
    ui: &mut Ui,
    look: Look<'_>,
    out: &mut Vec<IndexerAction>,
    (id, key): (&str, &str),
    (icon, how, enabled): (Option<Icon>, (ButtonVariant, f32), bool),
    action: IndexerAction,
) {
    let label = look.i18n.tr(key);
    let spec = ButtonSpec {
        enabled,
        ..get_spec(id, &label, icon, how)
    };
    // A click reports the action
    if button_ex(ui, look.theme, &spec).clicked() {
        out.push(action);
    }
}

/// The folder box of the bar: monospace, 360 px wide.
fn render_folder_box(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    let label = look.i18n.tr("indexer-folder");
    let spec = TextFieldSpec {
        id: "s-ix-folder",
        label: &label,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: !view.generating,
        width: FOLDER_WIDTH,
    };
    let mut edited = view.folder.clone();
    // An edit reports the whole new text
    if text_field_mono(ui, look.theme, &spec, &mut edited).changed() {
        out.push(IndexerAction::Folder(edited));
    }
}

/// The bar: the folder box, Browse and Generate output.
fn render_toolbar(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    // The folder box first, then the two buttons, small as the bar's controls
    render_folder_box(ui, look, view, out);
    let small = (ButtonVariant::Default, H_SM);
    let browse = ("s-ix-browse", "indexer-browse");
    render_push(
        ui,
        look,
        out,
        browse,
        (None, small, !view.generating),
        IndexerAction::Browse,
    );
    let generate = ("s-ix-generate", "indexer-generate");
    let primary = (
        Some(Icon::Play),
        (ButtonVariant::Primary, H_SM),
        view.can_generate,
    );
    render_push(ui, look, out, generate, primary, IndexerAction::Generate);
}

/// One card of the pane: its title, with a glyph when it has one, over `body`.
fn render_section(
    ui: &mut Ui,
    look: Look<'_>,
    (id, title, icon): (&str, &str, Option<Icon>),
    body: impl FnOnce(&mut Ui),
) {
    let head = CardActionSpec { id, title, icon };
    card_action(ui, look.theme, &head, |_| {}, body);
}

/// The format choice: HTML | Text | XML | JSON in a segmented frame, the chosen one raised.
fn render_format(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    let label = look.i18n.tr("indexer-format");
    let specs: Vec<SegmentSpec<'_>> = FORMAT_IDS
        .iter()
        .zip(&view.formats)
        .map(|(id, text)| SegmentSpec {
            id,
            label: text,
            icon: None,
            enabled: true,
        })
        .collect();
    let mut selected = view.format;
    tool_row(ui, look.theme, &label, |ui| {
        let changed = segmented_choice(ui, look.theme, "s-ix-format", &label, &specs, &mut selected);
        // A click on another segment reports the new format
        if changed {
            out.push(IndexerAction::Format(selected));
        }
    });
}

/// The depth box in its row and the hint under it.
fn render_depth(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    let label = look.i18n.tr("indexer-depth");
    let spec = NumberFieldSpec {
        id: "s-ix-depth",
        label: &label,
        min: 0.0,
        max: 1000.0,
        step: 1.0,
        enabled: true,
        width: DEPTH_WIDTH,
        suffix: None,
    };
    let mut depth = f64::from(view.settings.max_depth_level);
    let changed = tool_row(ui, look.theme, &label, |ui| {
        number_field(ui, look.theme, &spec, &mut depth).changed()
    });
    // An edit reports the new depth
    if changed {
        out.push(IndexerAction::Depth(depth));
    }
    hint_label(ui, look.theme, &look.i18n.tr("indexer-depth-hint"));
}

/// The five options every format has.
fn render_common(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    // Format and depth first, then the five checkboxes in the old order
    let s = &view.settings;
    render_format(ui, look, view, out);
    render_depth(ui, look, view, out);
    let skip_folders = ("s-ix-skip-hidden-folders", "indexer-skip-hidden-folders");
    render_check(
        ui,
        look,
        out,
        skip_folders,
        s.skip_hidden_folders,
        IndexerAction::SkipHiddenFolders,
        true,
    );
    let skip_files = ("s-ix-skip-hidden-files", "indexer-skip-hidden-files");
    render_check(
        ui,
        look,
        out,
        skip_files,
        s.skip_hidden_files,
        IndexerAction::SkipHiddenFiles,
        true,
    );
    let folders_only = ("s-ix-folders-only", "indexer-folders-only");
    render_check(
        ui,
        look,
        out,
        folders_only,
        s.skip_files,
        IndexerAction::FoldersOnly,
        true,
    );
    let sizes = ("s-ix-show-sizes", "indexer-show-sizes");
    render_check(
        ui,
        look,
        out,
        sizes,
        s.show_size_info,
        IndexerAction::ShowSizes,
        true,
    );
    // The last option adds a footer line to the output
    let footer = ("s-ix-footer", "indexer-footer");
    render_check(ui, look, out, footer, s.add_footer, IndexerAction::Footer, true);
}

/// The indentation box in its row and the box that adds an empty line, the options of the text format.
fn render_text_options(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    let s = &view.settings;
    let label = look.i18n.tr("indexer-indentation");
    let mut edited = s.indentation_text.clone();
    let changed = tool_row(ui, look.theme, &label, |ui| {
        let spec = TextFieldSpec {
            id: "s-ix-indentation",
            label: &label,
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: true,
            width: ui.available_width(),
        };
        sx_ui_kit::widgets::text_field(ui, look.theme, &spec, &mut edited).changed()
    });
    // An edit reports the whole new text
    if changed {
        out.push(IndexerAction::Indentation(edited));
    }
    let empty_line = ("s-ix-empty-line", "indexer-empty-line");
    render_check(
        ui,
        look,
        out,
        empty_line,
        s.add_empty_line_after_folders,
        IndexerAction::EmptyLine,
        true,
    );
}

/// The option of the XML format.
fn render_xml_options(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    let attributes = ("s-ix-attributes", "indexer-attributes");
    render_check(
        ui,
        look,
        out,
        attributes,
        view.settings.use_attribute,
        IndexerAction::Attributes,
        true,
    );
}

/// The option of the JSON format.
fn render_json_options(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    let parseable = ("s-ix-parseable", "indexer-parseable");
    render_check(
        ui,
        look,
        out,
        parseable,
        view.settings.create_parseable_json,
        IndexerAction::Parseable,
        true,
    );
}

/// The CSS file: its box (monospace, `style.css` while empty) and a small Browse button, under the label.
fn render_css_file(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    let s = &view.settings;
    let label = look.i18n.tr("indexer-css-path");
    field(ui, look.theme, &label, None, |ui| {
        ui.horizontal(|ui| {
            let browse = look.i18n.tr("indexer-browse");
            let size = ButtonSpec {
                enabled: s.use_custom_css_file,
                ..get_spec("s-ix-css-browse", &browse, None, (ButtonVariant::Default, H_SM))
            };
            // The button keeps its own width; the box takes what is left of the row
            let room = ui.available_width() - sx_ui_kit::widgets::measure_button_ex(ui, &size);
            let spec = TextFieldSpec {
                id: "s-ix-css-path",
                label: &label,
                hint: "style.css",
                kind: TextKind::Single,
                invalid: false,
                enabled: s.use_custom_css_file,
                width: (room - FIELD_GAP).max(0.0),
            };
            let mut edited = s.custom_css_file_path.clone();
            // An edit reports the whole new text
            if text_field_mono(ui, look.theme, &spec, &mut edited).changed() {
                out.push(IndexerAction::CssPath(edited));
            }
            // A click asks for a CSS file
            if button_ex(ui, look.theme, &size).clicked() {
                out.push(IndexerAction::BrowseCss);
            }
        });
    });
}

/// The options of the HTML format.
fn render_html_options(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    // Three checkboxes, then the CSS file's box that follows them
    let s = &view.settings;
    let display = ("s-ix-display-path", "indexer-display-path");
    render_check(
        ui,
        look,
        out,
        display,
        s.display_path,
        IndexerAction::DisplayPath,
        true,
    );
    let limit = ("s-ix-limit-path", "indexer-limit-path");
    render_check(
        ui,
        look,
        out,
        limit,
        s.display_path_limited,
        IndexerAction::LimitPath,
        s.display_path,
    );
    let custom = ("s-ix-custom-css", "indexer-custom-css");
    render_check(
        ui,
        look,
        out,
        custom,
        s.use_custom_css_file,
        IndexerAction::CustomCss,
        true,
    );
    render_css_file(ui, look, view, out);
}

/// The card of the chosen format, titled after it.
fn render_format_card(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    // One card per format, named by the format
    match view.format {
        1 => render_section(
            ui,
            look,
            ("s-ix-card-txt", &look.i18n.tr("indexer-text-output"), None),
            |ui| {
                render_text_options(ui, look, view, out);
            },
        ),
        2 => render_section(
            ui,
            look,
            ("s-ix-card-xml", &look.i18n.tr("indexer-xml-output"), None),
            |ui| {
                render_xml_options(ui, look, view, out);
            },
        ),
        3 => render_section(
            ui,
            look,
            ("s-ix-card-json", &look.i18n.tr("indexer-json-output"), None),
            |ui| {
                render_json_options(ui, look, view, out);
            },
        ),
        _ => render_section(
            ui,
            look,
            ("s-ix-card-html", &look.i18n.tr("indexer-html-output"), None),
            |ui| {
                render_html_options(ui, look, view, out);
            },
        ),
    }
}

/// The left pane: the options card and the card of the chosen format.
fn render_options(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    let title = look.i18n.tr("indexer-options");
    let options = ("s-ix-options", title.as_str(), Some(Icon::ListTree));
    render_section(ui, look, options, |ui| render_common(ui, look, view, out));
    render_format_card(ui, look, view, out);
}

/// The heading of the output (`.heading`).
fn render_heading(ui: &mut Ui, look: Look<'_>, text: &str) {
    let words = RichText::new(text)
        .font(fonts::font(HEAD_FONT.0, 600))
        .line_height(Some(HEAD_FONT.1))
        .color(look.theme.palette().text);
    let label = ui.label(words);
    a11y::set_label(ui.ctx(), &label, text);
}

/// The state pill: green once the output is ready, grey while it is made.
fn render_state(ui: &mut Ui, look: Look<'_>, view: &IndexerView) {
    // A ready output has its own tone
    match view.ready {
        true => drop(badge_success(ui, look.theme, "s-ix-state", &view.state)),
        false => drop(badge(ui, look.theme, "s-ix-state", &view.state)),
    }
}

/// The height of the heading's row: the pill's while there is one.
fn get_head_height(view: &IndexerView) -> f32 {
    // Without a state there is no pill
    match view.state.is_empty() {
        true => HEAD_LINE,
        false => HEAD_ROW,
    }
}

/// The heading at the left of its row and the state pill at the right.
fn render_head(ui: &mut Ui, look: Look<'_>, view: &IndexerView) {
    let size = vec2(ui.available_width(), get_head_height(view));
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        render_heading(ui, look, &look.i18n.tr("indexer-output"));
        // The pill sits at the right end of the row
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            render_state_if_any(ui, look, view);
        });
    });
}

/// The pill, when there is a state to tell.
fn render_state_if_any(ui: &mut Ui, look: Look<'_>, view: &IndexerView) {
    // Nothing to say before a run
    if !view.state.is_empty() {
        render_state(ui, look, view);
    }
}

/// The note under the buttons (`.small.muted`); an empty one is no line at all, only the gap that comes before it.
fn render_notice(ui: &mut Ui, look: Look<'_>, text: &str) {
    // Nothing to say: the row of the note has no height
    match text.is_empty() {
        true => drop(ui.allocate_space(vec2(0.0, 0.0))),
        false => render_notice_line(ui, look, text),
    }
}

/// The line of the note under the buttons.
fn render_notice_line(ui: &mut Ui, look: Look<'_>, text: &str) {
    let words = RichText::new(text)
        .size(12.0)
        .line_height(Some(NOTE_LINE))
        .color(look.theme.palette().text_secondary);
    let label = ui.label(words);
    a11y::annotate(ui.ctx(), &label, "s-ix-notice");
    a11y::set_label(ui.ctx(), &label, text);
}

/// The height of the notice line: none while there is nothing to say.
fn get_notice_height(view: &IndexerView) -> f32 {
    // An empty note takes no room
    match view.notice.is_empty() {
        true => 0.0,
        false => NOTE_LINE,
    }
}

/// What the output area leaves under it: the two gaps, the buttons and the notice.
fn get_reserve(view: &IndexerView) -> f32 {
    2.0 * MAIN.gap + H_MD + get_notice_height(view)
}

/// The generated text in a box that fills the room.
fn render_source(ui: &mut Ui, look: Look<'_>, view: &IndexerView, height: f32) {
    let label = look.i18n.tr("indexer-output");
    let spec = TextAreaSpec {
        id: "s-ix-source",
        label: &label,
        hint: "",
        rows: 12,
        read_only: true,
        mono: true,
        enabled: true,
        width: ui.available_width(),
    };
    let mut shown = view.source.clone();
    text_area_filling(ui, look.theme, &spec, height, &mut shown);
}

/// What replaces the source of an HTML index.
fn render_html_note(ui: &mut Ui, look: Look<'_>) {
    let words = RichText::new(look.i18n.tr("indexer-html-note"))
        .size(12.0)
        .color(look.theme.palette().text_secondary);
    let label = ui.label(words);
    a11y::annotate(ui.ctx(), &label, "s-ix-note");
}

/// The output, or the note that stands for it.
fn render_ready(ui: &mut Ui, look: Look<'_>, view: &IndexerView, height: f32) {
    // HTML cannot be previewed, anything else is shown as text
    match view.html {
        true => render_html_note(ui, look),
        false => render_source(ui, look, view, height),
    }
}

/// The invitation, in the middle of the room the output has.
fn render_invitation(ui: &mut Ui, look: Look<'_>, height: f32) {
    // The block sits on the middle line of the room
    ui.add_space(((height - EMPTY_HEIGHT) / 2.0).max(0.0));
    let ids = ("s-ix-empty", "s-ix-hint");
    let text = (
        look.i18n.tr("indexer-hint-title"),
        look.i18n.tr("indexer-hint-body"),
    );
    empty_block_hinted(ui, look.theme, ids, Icon::FolderTree, (&text.0, &text.1));
}

/// The room of the output while there is none: the invitation, or nothing while a scan runs.
fn render_nothing_yet(ui: &mut Ui, look: Look<'_>, view: &IndexerView, height: f32) {
    // While scanning the bar above speaks instead
    if !view.generating {
        render_invitation(ui, look, height);
    }
}

/// The output area, `height` high: the output, or what stands in its place.
fn render_area(ui: &mut Ui, look: Look<'_>, view: &IndexerView, height: f32) {
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Center), |ui| {
        // The area keeps its height whatever it shows, so the buttons stay at the foot of the pane
        ui.set_min_height(height);
        // Without output nothing can be saved
        match view.ready {
            true => render_ready(ui, look, view, height),
            false => render_nothing_yet(ui, look, view, height),
        }
    });
}

/// The bar of a running scan.
fn render_progress_bar(ui: &mut Ui, look: Look<'_>, view: &IndexerView) {
    // The bar only moves while generating
    if view.generating {
        let width = ui.available_width();
        progress_bar(ui, look.theme, "s-ix-progress", None, width);
    }
}

/// The reason of a failure, in a box above the output area.
fn render_failure(ui: &mut Ui, look: Look<'_>, view: &IndexerView) {
    // Only a failed run has a reason
    if !view.error.is_empty() {
        banner(ui, look.theme, "s-ix-error", StatusKind::Error, &view.error);
    }
}

/// Save as and Upload at the right end of their row.
fn render_actions(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    let size = vec2(ui.available_width(), H_MD);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = ACTION_GAP;
        // From the right edge: Upload, then Save as
        let upload = (
            Some(Icon::CloudUpload),
            (ButtonVariant::Primary, H_MD),
            view.ready,
        );
        render_push(
            ui,
            look,
            out,
            ("s-ix-upload", "indexer-upload"),
            upload,
            IndexerAction::Upload,
        );
        let save = (Some(Icon::Save), (ButtonVariant::Default, H_MD), view.ready);
        render_push(
            ui,
            look,
            out,
            ("s-ix-save", "indexer-save-as"),
            save,
            IndexerAction::Save,
        );
    });
}

/// The right pane: heading, scan bar, failure, the output area filling the room, the buttons and the notice.
fn render_output(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    // Top to bottom: heading, scan bar, failure, the output, the buttons and the notice
    render_head(ui, look, view);
    render_progress_bar(ui, look, view);
    render_failure(ui, look, view);
    let height = (ui.available_height() - get_reserve(view)).max(0.0);
    render_area(ui, look, view, height);
    render_actions(ui, look, view, out);
    render_notice(ui, look, &view.notice);
}

/// One part of the frame.
fn render_part(
    ui: &mut Ui,
    look: Look<'_>,
    view: &IndexerView,
    out: &mut Vec<IndexerAction>,
    part: ToolPart,
) {
    // The window has a bar, a left pane and a middle
    match part {
        ToolPart::Toolbar => render_toolbar(ui, look, view, out),
        ToolPart::Left => render_options(ui, look, view, out),
        ToolPart::Centre => render_output(ui, look, view, out),
        ToolPart::Right | ToolPart::Footer => {}
    }
}

/// Draws the whole window and returns what the user asked for.
pub fn show_indexer(ui: &mut Ui, look: Look<'_>, view: &IndexerView) -> Vec<IndexerAction> {
    let mut out = Vec::new();
    // A bar over two panes
    let spec = ToolSpec {
        id: "s-ix",
        toolbar: Some(H_MD),
        left: Some(LEFT),
        right: None,
        footer: false,
        main: MAIN,
    };
    tool_frame(ui, look.theme, &spec, |ui, part| {
        render_part(ui, look, view, &mut out, part);
    });
    out
}
