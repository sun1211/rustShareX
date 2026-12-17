//! Drawing of the hash checker window (S-TOOL-20). Every branch is one `render_*` call (convention §8).

use super::model::{HashAction, HashView, Match};
use crate::data_tools::ui::kit::{Look, render_check};
use egui::{Align, Color32, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, CardActionSpec, SelectOption, SelectSpec, TextFieldSpec, TextKind, button_ex,
    card_action, measure_button_ex, progress_bar, select, text_field_mono, tool_row,
};

/// The window's padding and the gap between its cards (`.p20 .v.g12`).
const PAD: i8 = 20;
const GAP: f32 = 12.0;
/// The gap between a box and its button, and between a verdict's glyph and words (`.g8`).
const INNER_GAP: f32 = 8.0;
/// The height of the small Browse button and of Check.
const SMALL: f32 = 28.0;
const BUTTON: f32 = 34.0;
/// The width of the algorithm box (`.w-md`).
const TYPE_WIDTH: f32 = 170.0;

/// The translation key of the second/first box label by mode.
fn pick<'a>(compare: bool, when_on: &'a str, when_off: &'a str) -> &'a str {
    // Compare mode relabels the boxes
    match compare {
        true => when_on,
        false => when_off,
    }
}

/// One file row of the window.
struct Row<'a> {
    id: &'a str,
    browse_id: &'a str,
    label: &'a str,
    hint: &'a str,
    path: &'a str,
    edit: fn(String) -> HashAction,
    browse: HashAction,
    enabled: bool,
}

/// What a box of this window shows: every one of them is monospaced (`.input.mono`).
struct Entry<'a> {
    id: &'a str,
    label: &'a str,
    hint: &'a str,
    enabled: bool,
    width: f32,
}

/// A monospaced box over a copy of `value`; a change is reported through `make`.
fn render_entry(
    ui: &mut Ui,
    look: Look<'_>,
    out: &mut Vec<HashAction>,
    entry: &Entry<'_>,
    value: &str,
    make: fn(String) -> HashAction,
) -> Rect {
    let spec = TextFieldSpec {
        id: entry.id,
        label: entry.label,
        hint: entry.hint,
        kind: TextKind::Single,
        invalid: false,
        enabled: entry.enabled,
        width: entry.width,
    };
    let mut edited = value.to_owned();
    let field = text_field_mono(ui, look.theme, &spec, &mut edited);
    // An edit reports the whole new text
    if field.changed() {
        out.push(make(edited));
    }
    field.rect
}

/// One file row: the label, the path box and its Browse button.
fn render_file_row(ui: &mut Ui, look: Look<'_>, out: &mut Vec<HashAction>, row: Row<'_>) {
    let label = look.i18n.tr(row.label);
    let hint = look.i18n.tr(row.hint);
    let words = look.i18n.tr("hash-browse");
    let browse = ButtonSpec {
        id: row.browse_id,
        label: &words,
        icon: None,
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: row.enabled,
        height: SMALL,
    };
    tool_row(ui, look.theme, &label, |ui| {
        // The box takes what the button leaves
        let width = ui.available_width() - measure_button_ex(ui, &browse) - INNER_GAP;
        let entry = Entry {
            id: row.id,
            label: &label,
            hint: &hint,
            enabled: row.enabled,
            width,
        };
        render_entry(ui, look, out, &entry, row.path, row.edit);
        render_push(ui, look, out, &browse, row.browse);
    });
}

/// A button; a click reports `action`.
fn render_push(
    ui: &mut Ui,
    look: Look<'_>,
    out: &mut Vec<HashAction>,
    spec: &ButtonSpec<'_>,
    action: HashAction,
) {
    // Only a click reports
    if button_ex(ui, look.theme, spec).clicked() {
        out.push(action);
    }
}

/// The files card: compare box, the files, the algorithm and how far the check is.
fn render_files(ui: &mut Ui, look: Look<'_>, view: &HashView, out: &mut Vec<HashAction>) {
    let s = &view.state;
    let idle = !s.is_working;
    let compare = ("s-hc-compare", "hash-compare");
    render_check(
        ui,
        look,
        out,
        compare,
        s.compare_two_files,
        HashAction::Compare,
        idle,
    );
    let first = Row {
        id: "s-hc-first",
        browse_id: "s-hc-browse-first",
        label: "hash-file",
        hint: "hash-file-placeholder",
        path: &s.first_file_path,
        edit: HashAction::First,
        browse: HashAction::BrowseFirst,
        enabled: idle,
    };
    render_file_row(ui, look, out, first);
    render_second(ui, look, view, out);
    // The algorithm has its own row
    let label = look.i18n.tr("hash-type");
    tool_row(ui, look.theme, &label, |ui| {
        render_type(ui, look, view, out);
    });
    // The bar spans the card
    let width = ui.available_width();
    let fraction = Some((view.state.progress / 100.0) as f32);
    progress_bar(ui, look.theme, "s-hc-progress", fraction, width);
}

/// The algorithm box.
fn render_type(ui: &mut Ui, look: Look<'_>, view: &HashView, out: &mut Vec<HashAction>) {
    let label = look.i18n.tr("hash-type");
    let options: Vec<SelectOption<'_>> = view
        .algorithms
        .iter()
        .map(|name| SelectOption {
            label: name,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: "s-hc-type",
        label: &label,
        options: &options,
        placeholder: "",
        enabled: !view.state.is_working,
        width: TYPE_WIDTH,
    };
    let mut chosen = Some(view.algorithm);
    // A pick reports the new index
    if select(ui, look.theme, &spec, &mut chosen).changed() {
        out.push(HashAction::Type(chosen.unwrap_or(view.algorithm)));
    }
}

/// The second file row, only in compare mode.
fn render_second(ui: &mut Ui, look: Look<'_>, view: &HashView, out: &mut Vec<HashAction>) {
    // Without compare mode there is no second file
    if !view.state.compare_two_files {
        return;
    }
    let s = &view.state;
    let row = Row {
        id: "s-hc-second",
        browse_id: "s-hc-browse-second",
        label: "hash-second",
        hint: "hash-second-placeholder",
        path: &s.second_file_path,
        edit: HashAction::Second,
        browse: HashAction::BrowseSecond,
        enabled: !s.is_working,
    };
    render_file_row(ui, look, out, row);
}

/// What one of the two hash rows shows.
struct HashRow<'a> {
    id: &'a str,
    label: &'a str,
    hint: &'a str,
    value: &'a str,
    enabled: bool,
}

/// A labelled hash box; the result's box is never edited, so its changes go where the target's do.
fn render_hash_row(ui: &mut Ui, look: Look<'_>, out: &mut Vec<HashAction>, row: HashRow<'_>) -> Rect {
    let label = look.i18n.tr(row.label);
    let hint = look.i18n.tr(row.hint);
    // The box takes the whole control column
    tool_row(ui, look.theme, &label, |ui| {
        let entry = Entry {
            id: row.id,
            label: &label,
            hint: &hint,
            enabled: row.enabled,
            width: ui.available_width(),
        };
        render_entry(ui, look, out, &entry, row.value, HashAction::Target)
    })
}

/// The result box (read-only), the target box and what the check says.
fn render_hashes(ui: &mut Ui, look: Look<'_>, view: &HashView, out: &mut Vec<HashAction>) {
    let s = &view.state;
    let compare = s.compare_two_files;
    let result = HashRow {
        id: "s-hc-result",
        label: pick(compare, "hash-first-hash", "hash-result"),
        hint: "hash-result-placeholder",
        value: &s.result_hash,
        enabled: false,
    };
    render_hash_row(ui, look, out, result);
    // The target is typed only against a single file and while idle
    let target = HashRow {
        id: "s-hc-target",
        label: pick(compare, "hash-second-hash", "hash-target"),
        hint: "hash-target-placeholder",
        value: &s.target_hash,
        enabled: !compare && !s.is_working,
    };
    let field = render_hash_row(ui, look, out, target);
    render_marker(ui, look, field, view.matching);
    render_status(ui, look, view);
}

/// Publishes how the hashes compare on the target box, and colours its border.
fn render_marker(ui: &mut Ui, look: Look<'_>, field: Rect, matching: Match) {
    let id = ui.scope_id().with("s-hc-target-box");
    let node = ui.interact(field, id, Sense::hover());
    node.widget_info(|| egui::WidgetInfo::new(egui::Role::GenericContainer));
    a11y::annotate(ui.ctx(), &node, "s-hc-target-box");
    a11y::set_value(ui.ctx(), &node, matching.marker());
    let palette = look.theme.palette();
    // Only a decided comparison has a colour
    let ink = match matching {
        Match::Same => Some(palette.success),
        Match::Differ => Some(palette.error),
        Match::None => None,
    };
    render_border(ui, field, ink);
}

/// The coloured border of a decided comparison.
fn render_border(ui: &Ui, field: Rect, ink: Option<Color32>) {
    // An undecided box keeps its own border
    if let Some(ink) = ink {
        let radius = sx_ui_kit::widgets::look::get_radius();
        ui.painter()
            .rect_stroke(field, radius, Stroke::new(1.0, ink), StrokeKind::Inside);
    }
}

/// The status line: green with a check on matching hashes, red on different ones, quiet otherwise.
fn render_status(ui: &mut Ui, look: Look<'_>, view: &HashView) {
    let palette = look.theme.palette();
    // Nothing to say keeps only the gap of its line
    match (view.status.is_empty(), view.matching) {
        (true, _) => render_silence(ui),
        (false, Match::Same) => render_verdict(ui, view, (Icon::CircleCheck, 16.0), palette.success),
        (false, Match::Differ) => render_verdict(ui, view, (Icon::CircleX, 14.0), palette.error),
        (false, Match::None) => {
            render_words(ui, view, palette.text_secondary);
        }
    }
}

/// The empty status line: no height, but still a row of the card.
fn render_silence(ui: &mut Ui) {
    ui.allocate_exact_size(Vec2::ZERO, Sense::hover());
}

/// A verdict: its glyph and the status in its colour.
fn render_verdict(ui: &mut Ui, view: &HashView, (icon, side): (Icon, f32), ink: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = INNER_GAP;
        ui.add(icon.image(side).tint(ink));
        render_words(ui, view, ink);
    });
}

/// The status words.
fn render_words(ui: &mut Ui, view: &HashView, ink: Color32) {
    let label = ui.label(RichText::new(&view.status).color(ink));
    a11y::annotate(ui.ctx(), &label, "s-hc-status");
    a11y::set_label(ui.ctx(), &label, &view.status);
}

/// The Check button, or Stop while a check runs.
fn render_run(ui: &mut Ui, look: Look<'_>, view: &HashView, out: &mut Vec<HashAction>) {
    // While working the button stops the check
    let (id, key, icon, action) = match view.state.is_working {
        true => ("s-hc-stop", "hash-stop", Icon::Square, HashAction::Stop),
        false => ("s-hc-check", "hash-check", Icon::Play, HashAction::Check),
    };
    let words = look.i18n.tr(key);
    let run = ButtonSpec {
        id,
        label: &words,
        icon: Some(icon),
        hint: None,
        variant: ButtonVariant::Primary,
        active: true,
        enabled: true,
        height: BUTTON,
    };
    render_push(ui, look, out, &run, action);
}

/// One card of the window, its glyph beside its title.
fn render_section(
    ui: &mut Ui,
    look: Look<'_>,
    (id, key, icon): (&str, &str, Icon),
    body: impl FnOnce(&mut Ui),
) {
    let title = look.i18n.tr(key);
    let head = CardActionSpec {
        id,
        title: &title,
        icon: Some(icon),
    };
    card_action(ui, look.theme, &head, |_| {}, body);
}

/// The two cards and the button under them.
fn render_page(ui: &mut Ui, look: Look<'_>, view: &HashView, out: &mut Vec<HashAction>) {
    ui.spacing_mut().item_spacing.y = GAP;
    let files = ("s-hc-files", "hash-files", Icon::Files);
    render_section(ui, look, files, |ui| render_files(ui, look, view, out));
    let results = ("s-hc-results", "hash-results", Icon::Hash);
    render_section(ui, look, results, |ui| render_hashes(ui, look, view, out));
    // Check sits at the right end
    let right = Layout::right_to_left(Align::Min);
    ui.with_layout(right, |ui| render_run(ui, look, view, out));
}

/// Draws the whole window and returns what the user asked for.
pub fn show_hash(ui: &mut Ui, look: Look<'_>, view: &HashView) -> Vec<HashAction> {
    let mut out = Vec::new();
    // Compare mode adds a row, so a small window scrolls
    let area = egui::ScrollArea::vertical().auto_shrink(false);
    area.show(ui, |ui| {
        let page = egui::Frame::new().inner_margin(PAD);
        page.show(ui, |ui| render_page(ui, look, view, &mut out));
    });
    out
}
