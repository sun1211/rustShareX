//! Pieces the video windows share: small and icon buttons, the bordered stage, the position text and the timeline strip. Every
//! branch is one `render_*` call (convention §8).

use super::Look;
use egui::{
    Align, Color32, Id, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui,
    UiBuilder, WidgetInfo, pos2, vec2,
};
use sx_ui_kit::a11y;
use sx_ui_kit::fonts;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::{H_MD, H_SM, RADIUS_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, CardActionSpec, IconButtonSpec, TextFieldSpec, TextKind, button_ex,
    button_wide, caption_label, card_action, checker_cells, icon_button_sized, measure_button_ex,
    progress_bar, text_field, tool_row,
};

/// The height of the timeline strip (`.timeline`).
pub const TIMELINE_HEIGHT: f32 = 56.0;
/// The side of the selection's border (`.timeline .sel { border: 2px }`) and of the playhead.
const SEL_BORDER: f32 = 2.0;
/// The corner radius of the selection box.
const SEL_RADIUS: f32 = 4.0;
/// How dark the part outside the selection is (`rgba(0,0,0,.62)`).
const DIM: f32 = 0.62;
/// The size of the small texts (`.small`) and the line they sit on.
const SMALL_SIZE: f32 = 12.0;
const SMALL_LINE: f32 = 18.0;
/// The size of the monospace texts (`.mono`).
const MONO_SIZE: f32 = 11.0;

/// How a button looks and whether it reacts.
#[derive(Clone, Copy)]
pub struct How {
    /// The look.
    pub variant: ButtonVariant,
    /// The small size (`.btn.sm`), else the control one.
    pub small: bool,
    /// Whether it reacts.
    pub enabled: bool,
    /// Whether it shows its on state (a toggle that is on).
    pub active: bool,
}

impl How {
    /// A plain bordered button of the control size.
    pub const fn plain(enabled: bool) -> Self {
        Self {
            variant: ButtonVariant::Default,
            small: false,
            enabled,
            active: false,
        }
    }

    /// A plain bordered small button.
    pub const fn small(enabled: bool) -> Self {
        Self {
            variant: ButtonVariant::Default,
            small: true,
            enabled,
            active: false,
        }
    }

    /// A small button without fill or border until hovered (`.btn.ghost.sm`).
    pub const fn ghost(enabled: bool) -> Self {
        Self {
            variant: ButtonVariant::Ghost,
            small: true,
            enabled,
            active: false,
        }
    }

    /// The accent small button (`.btn.primary.sm`).
    pub const fn accent_small(enabled: bool) -> Self {
        Self {
            variant: ButtonVariant::Primary,
            small: true,
            enabled,
            active: false,
        }
    }

    /// The same button showing its on state.
    pub const fn on(self, active: bool) -> Self {
        Self { active, ..self }
    }

    /// The accent button (`.btn.primary`).
    pub const fn accent(enabled: bool) -> Self {
        Self {
            variant: ButtonVariant::Primary,
            small: false,
            enabled,
            active: false,
        }
    }
}

/// The height of a button of `how`.
fn get_height(how: How) -> f32 {
    // `.btn.sm` is the only shorter one
    match how.small {
        true => H_SM,
        false => H_MD,
    }
}

/// The kit spec of a button with a glyph before its words.
fn get_spec<'a>(id: &'a str, label: &'a str, icon: Option<Icon>, how: How) -> ButtonSpec<'a> {
    ButtonSpec {
        id,
        label,
        icon,
        hint: None,
        variant: how.variant,
        active: how.active,
        enabled: how.enabled,
        height: get_height(how),
    }
}

/// A button with a glyph and words; true when it was clicked.
pub fn render_push(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, key): (&str, &str),
    icon: Option<Icon>,
    how: How,
) -> bool {
    let label = look.i18n.tr(key);
    button_ex(ui, look.theme, &get_spec(id, &label, icon, how)).clicked()
}

/// A button as wide as the column, its glyph and words in the middle (`.btn` stretched by a column); true when it was clicked.
pub fn render_wide_push(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, key): (&str, &str),
    icon: Option<Icon>,
    how: How,
) -> bool {
    let label = look.i18n.tr(key);
    let width = ui.available_width();
    button_wide(ui, look.theme, &get_spec(id, &label, icon, how), width).clicked()
}

/// One card of a window, its glyph beside its title; returns what the body returned.
pub fn render_section<R>(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, key, icon): (&str, &str, Icon),
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    let title = look.i18n.tr(key);
    let head = CardActionSpec {
        id,
        title: &title,
        icon: Some(icon),
    };
    card_action(ui, look.theme, &head, |_| {}, body).inner.1
}

/// The height of a hint's line (`.hint`: 12 px on a 16 px line).
const HINT_LINE: f32 = 16.0;

/// A hint (`.hint`: 12 px, tertiary, on a 16 px line) that may close a card: it takes its line and nothing after it.
pub fn render_hint(ui: &mut Ui, theme: &Theme, text: &str) {
    // The words sit on the middle of their line, as in a browser
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), HINT_LINE), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Label, true, text));
    let font = fonts::font(SMALL_SIZE, 400);
    ui.painter().text(
        rect.left_center(),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        theme.palette().text_tertiary,
    );
}

/// A heading (`.heading`: 15 px, 600, on a 20 px line); the words are the node's name.
pub fn render_heading(ui: &mut Ui, theme: &Theme, text: &str) {
    let words = RichText::new(text)
        .size(15.0)
        .family(fonts::weight_family(600))
        .color(theme.palette().text)
        .line_height(Some(20.0));
    let heading = ui.label(words);
    heading.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Heading, true, text));
}

/// How wide a button of the key's words is.
pub fn measure_push(ui: &Ui, look: &Look<'_>, (id, key): (&str, &str), icon: Option<Icon>, how: How) -> f32 {
    let label = look.i18n.tr(key);
    measure_button_ex(ui, &get_spec(id, &label, icon, how))
}

/// A button of a glyph alone, named `key`; true when it was clicked.
pub fn render_icon_push(ui: &mut Ui, look: &Look<'_>, (id, key): (&str, &str), icon: Icon, how: How) -> bool {
    let label = look.i18n.tr(key);
    let spec = IconButtonSpec {
        id,
        icon,
        label: &label,
        shortcut: None,
        variant: how.variant,
        active: how.active,
        enabled: how.enabled,
    };
    icon_button_sized(ui, look.theme, &spec, get_height(how)).clicked()
}

/// A word before a control (`.lbl`: 13 px, 500).
pub fn render_word(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(
        RichText::new(text)
            .font(fonts::font(13.0, 500))
            .color(theme.palette().text),
    );
}

/// A line of a small text in the given ink, named `id`; an empty text takes no room, as an empty `div` does.
pub fn render_small(ui: &mut Ui, id: &str, text: &str, ink: Color32) {
    // An empty line is a node of no size
    match text.is_empty() {
        true => render_blank(ui, id),
        false => render_line(ui, id, text, ink),
    }
}

/// The gap in the caption row (`.h.g8`).
const CAPTION_GAP: f32 = 8.0;

/// The opened file's path, as much of it as fits (`.mono.small.ellipsis.grow`), in a box `width` wide.
fn render_file(ui: &mut Ui, look: &Look<'_>, (id, path): (&str, &str), width: f32) {
    // The path is cut with an ellipsis where it does not fit, on the middle line of the row
    let ink = look.theme.palette().text;
    let size = vec2(width.max(0.0), H_SM);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        // The box keeps its width whatever the path is, so that the button stays at the right edge
        ui.set_min_width(size.x);
        let words = RichText::new(path).monospace().size(MONO_SIZE).color(ink);
        let label = ui.add(egui::Label::new(words).truncate());
        a11y::annotate(ui.ctx(), &label, id);
        a11y::set_label(ui.ctx(), &label, path);
    });
}

/// The caption row of a window over a file: the caption, the file's path and the small button that opens another; true when it
/// was clicked. `file` is the id and the path, `open` the id (also the key of the words) and the look of the button.
pub fn render_caption_row(
    ui: &mut Ui,
    look: &Look<'_>,
    caption: &str,
    file: (&str, &str),
    (open, how): (&str, How),
) -> bool {
    let button = (open, open);
    // The path takes what the button leaves
    let room = ui.available_width() - measure_push(ui, look, button, Some(Icon::FolderOpen), how);
    let mut clicked = false;
    render_row(ui, (H_SM, CAPTION_GAP), |ui| {
        caption_label(ui, look.theme, caption);
        // The caption, the path and the button are two gaps apart
        render_file(ui, look, file, room - ui.min_rect().width() - 2.0 * CAPTION_GAP);
        clicked = render_push(ui, look, button, Some(Icon::FolderOpen), how);
    });
    clicked
}

/// The progress bar of a running cut, as wide as the column, named `id`; `share` is 0..=1.
pub fn render_progress(ui: &mut Ui, theme: &Theme, id: &str, share: f32) {
    let width = ui.available_width();
    progress_bar(ui, theme, id, Some(share), width);
}

/// A named node that takes no room and leaves no gap, as an element that is not there.
pub fn render_absent(ui: &mut Ui, id: &str) {
    render_blank(ui, id);
    // The gap the empty node would add to the column is taken back
    ui.add_space(-ui.spacing().item_spacing.y);
}

/// A named node that takes no room.
fn render_blank(ui: &mut Ui, id: &str) {
    let (_, response) = ui.allocate_exact_size(vec2(0.0, 0.0), Sense::hover());
    a11y::annotate(ui.ctx(), &response, id);
}

/// One line of small text on the 18 px body line.
fn render_line(ui: &mut Ui, id: &str, text: &str, ink: Color32) {
    let words = RichText::new(text)
        .size(SMALL_SIZE)
        .line_height(Some(SMALL_LINE))
        .color(ink);
    let label = ui.label(words);
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// The height of a note line (`.small` in the column of a tool window: 12 px on a 16 px line, measured on `s-tool-14`).
const NOTE_LINE: f32 = 16.0;

/// A note (`.small.muted`) on its own 16 px line, named `id`; an empty text takes no room, as an empty `div` does.
pub fn render_note(ui: &mut Ui, id: &str, text: &str, ink: Color32) {
    // An empty line is a node of no size
    match text.is_empty() {
        true => render_blank(ui, id),
        false => render_note_line(ui, id, text, (ink, false)),
    }
}

/// A path or another monospace note (`.mono.small.faint`) on its own line, named `id`; empty takes no room.
pub fn render_note_mono(ui: &mut Ui, theme: &Theme, id: &str, text: &str) {
    // An empty line is a node of no size
    match text.is_empty() {
        true => render_blank(ui, id),
        false => render_note_line(ui, id, text, (theme.palette().text_tertiary, true)),
    }
}

/// One note line: 16 px high, in `ink`, monospace when `mono`.
fn render_note_line(ui: &mut Ui, id: &str, text: &str, (ink, mono): (Color32, bool)) {
    let words = RichText::new(text).line_height(Some(NOTE_LINE)).color(ink);
    // A path is monospace at 11 px, the other notes are 12 px
    let words = match mono {
        true => words.monospace().size(MONO_SIZE),
        false => words.size(SMALL_SIZE),
    };
    let label = ui.label(words);
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// The size of the glyph of a failure line and the space between it and the words.
const FAILURE_GLYPH: f32 = 14.0;
/// The space between the glyph and the words of a failure line (`.err { gap: 6px }`).
const FAILURE_GAP: f32 = 6.0;

/// A failure line (`.err`): the error colour, a circle-x glyph and the words, named `id`.
pub fn render_failure(ui: &mut Ui, theme: &Theme, id: &str, text: &str) {
    let ink = theme.palette().error;
    render_row(ui, (SMALL_LINE, FAILURE_GAP), |ui| {
        ui.add(Icon::CircleX.image(FAILURE_GLYPH).tint(ink));
        render_line(ui, id, text, ink);
    });
}

/// A monospace text (`.mono`), named `id`.
pub fn render_mono(ui: &mut Ui, theme: &Theme, id: &str, text: &str) {
    let ink = theme.palette().text;
    let label = ui.label(RichText::new(text).monospace().size(MONO_SIZE).color(ink));
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// A row as high as `height` whose parts sit on the middle line, `gap` apart.
pub fn render_row(ui: &mut Ui, (height, gap): (f32, f32), add_parts: impl FnOnce(&mut Ui)) {
    let size = vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = gap;
        add_parts(ui);
    });
}

/// What the stage shows: a picture on the checker board, or words on the inset.
pub struct Stage<'a> {
    /// The id of the box.
    pub id: &'a str,
    /// The accessible name of the box.
    pub name: &'a str,
    /// The picture, when the video has one.
    pub picture: Option<&'a TextureHandle>,
    /// Whether a video is open (its board is drawn even before the first frame).
    pub opened: bool,
    /// The id and the words of the invitation, shown while no video is open.
    pub invitation: (&'a str, &'a str),
}

/// The 1 px bordered box of the preview, `height` high.
pub fn render_stage(ui: &mut Ui, theme: &Theme, stage: &Stage<'_>, height: f32) {
    // The inset fill, the content, then the 1 px border over it
    let p = theme.palette();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Image, true, stage.name));
    a11y::annotate(ui.ctx(), &response, stage.id);
    a11y::set_label(ui.ctx(), &response, stage.name);
    ui.painter().rect_filled(rect, RADIUS_SM, p.bg_inset);
    render_stage_content(ui, theme, stage, rect);
    let line = Stroke::new(1.0, p.border);
    ui.painter()
        .rect_stroke(rect, RADIUS_SM, line, StrokeKind::Inside);
}

/// The inside of the stage.
fn render_stage_content(ui: &mut Ui, theme: &Theme, stage: &Stage<'_>, rect: Rect) {
    // A video has the board; without one the stage invites opening it
    match stage.opened {
        true => render_board(ui, theme, stage.picture, rect),
        false => render_invitation(ui, theme, stage.invitation, rect),
    }
}

/// The words in the middle of an empty stage (`.muted.small`).
fn render_invitation(ui: &mut Ui, theme: &Theme, (id, text): (&str, &str), rect: Rect) {
    let ink = theme.palette().text_secondary;
    let label = ui.put(
        rect,
        egui::Label::new(RichText::new(text).size(SMALL_SIZE).color(ink)),
    );
    a11y::annotate(ui.ctx(), &label, id);
    a11y::set_label(ui.ctx(), &label, text);
}

/// The checker board with the picture in its middle, shrunk when it does not fit and never enlarged.
fn render_board(ui: &mut Ui, theme: &Theme, picture: Option<&TextureHandle>, rect: Rect) {
    let p = theme.palette();
    // Two colours in turn, starting inside the border
    for (cell, second) in checker_cells(rect.shrink(1.0)) {
        let fill = [p.checker_a, p.checker_b][usize::from(second)];
        ui.painter().rect_filled(cell, 0.0, fill);
    }
    // Nothing more until the first frame is there
    let Some(texture) = picture else {
        return;
    };
    let full = texture.size_vec2();
    let share = (rect.width() / full.x).min(rect.height() / full.y).min(1.0);
    let target = Rect::from_center_size(rect.center(), full * share);
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture.id(), target, whole, Color32::WHITE);
}

/// Where a time lies on the strip, 0..=1 (0 when the length is unknown).
pub fn get_timeline_share(time: f64, length: f64) -> f32 {
    // Without a length nothing can be placed
    match length > 0.0 {
        true => (time / length).clamp(0.0, 1.0) as f32,
        false => 0.0,
    }
}

/// The selection and the playhead of a timeline, in seconds.
#[derive(Clone, Copy)]
pub struct Spans {
    /// Selected start.
    pub start: f64,
    /// Selected end.
    pub end: f64,
    /// The playhead.
    pub position: f64,
    /// The whole length.
    pub length: f64,
}

/// The timeline strip (`.timeline`): the parts outside the selection dimmed, the selection in an accent frame, the playhead.
pub fn render_timeline(ui: &mut Ui, theme: &Theme, (id, name): (&str, &str), spans: Spans) {
    // The strip's parts from the back to the front: the inset, the dimmed ends, the selection, the playhead, the border
    let p = theme.palette();
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), TIMELINE_HEIGHT), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Group, true, name));
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_label(ui.ctx(), &response, name);
    ui.painter().rect_filled(rect, RADIUS_SM, p.bg_inset);
    let inside = rect.shrink(1.0);
    let at = |time: f64| inside.left() + inside.width() * get_timeline_share(time, spans.length);
    // The two ends outside the selection are dimmed
    render_dim(ui, inside, (inside.left(), at(spans.start)));
    render_dim(ui, inside, (at(spans.end), inside.right()));
    render_selection(ui, theme, inside, (at(spans.start), at(spans.end)));
    render_playhead(ui, inside, at(spans.position));
    let line = Stroke::new(1.0, p.border);
    ui.painter()
        .rect_stroke(rect, RADIUS_SM, line, StrokeKind::Inside);
}

/// A dimmed part of the strip between the two x positions.
fn render_dim(ui: &Ui, inside: Rect, (from, to): (f32, f32)) {
    let part = Rect::from_min_max(pos2(from, inside.top()), pos2(to.max(from), inside.bottom()));
    ui.painter()
        .rect_filled(part, 0.0, Color32::BLACK.gamma_multiply(DIM));
}

/// The accent frame of the selection: its borders take 2 px each, so an empty selection is still 4 px wide.
fn render_selection(ui: &Ui, theme: &Theme, inside: Rect, (from, to): (f32, f32)) {
    let wide = to.max(from + 2.0 * SEL_BORDER);
    let frame = Rect::from_min_max(pos2(from, inside.top()), pos2(wide, inside.bottom()));
    let line = Stroke::new(SEL_BORDER, theme.accent.start);
    ui.painter()
        .rect_stroke(frame, SEL_RADIUS, line, StrokeKind::Inside);
}

/// The white playhead, 2 px wide.
fn render_playhead(ui: &Ui, inside: Rect, x: f32) {
    let head = Rect::from_min_max(pos2(x, inside.top()), pos2(x + SEL_BORDER, inside.bottom()));
    ui.painter().rect_filled(head, 0.0, Color32::WHITE);
}

/// A box with its Browse button: the ids, the label's key and the hint of the empty box.
pub struct Browse {
    /// The id of the box.
    pub id: &'static str,
    /// The id of the button.
    pub button: &'static str,
    /// The key of the button's words.
    pub button_key: &'static str,
    /// The key of the hint of the empty box, if it has one.
    pub hint_key: Option<&'static str>,
}

/// A row of a label, a box that takes the room and a small Browse button; true when the button was clicked.
pub fn render_browse(
    ui: &mut Ui,
    look: &Look<'_>,
    browse: &Browse,
    (text, enabled): (&mut String, bool),
) -> bool {
    let label = look.i18n.tr(browse.id);
    let hint = browse.hint_key.map(|key| look.i18n.tr(key)).unwrap_or_default();
    tool_row(ui, look.theme, &label, |ui| {
        ui.horizontal(|ui| {
            // The button keeps its own width; the box takes what is left of the row
            let button = (browse.button, browse.button_key);
            let room = ui.available_width() - measure_push(ui, look, button, None, How::small(enabled));
            let spec = TextFieldSpec {
                id: browse.id,
                label: &label,
                hint: &hint,
                kind: TextKind::Single,
                invalid: false,
                enabled,
                width: (room - ui.spacing().item_spacing.x).max(0.0),
            };
            text_field(ui, look.theme, &spec, text);
            render_push(ui, look, button, None, How::small(enabled))
        })
        .inner
    })
}

/// Two cells side by side, each half of the row less the gap between them (`.grid.cols2`).
pub struct Columns {
    /// Where the row starts.
    origin: Pos2,
    /// The width of one cell.
    width: f32,
    /// The space between the cells.
    gap: f32,
    /// Where the row keeps what it learns about its cells, if it does.
    memory: Option<Id>,
}

impl Columns {
    /// The two cells of the row that starts at the cursor.
    pub fn new(ui: &Ui, gap: f32) -> Self {
        Self {
            origin: ui.cursor().min,
            width: ((ui.available_width() - gap) / 2.0).max(0.0),
            gap,
            memory: None,
        }
    }

    /// The two cells of the row that starts at the cursor, remembering from frame to frame how high the contents of its cells
    /// are under the name `key` (see [`Columns::known`]).
    pub fn remembering(ui: &Ui, gap: f32, key: &str) -> Self {
        let mut columns = Self::new(ui, gap);
        columns.memory = Some(ui.scope_id().with(("columns", key)));
        columns
    }

    /// How high the higher contents were in the last frame; 0 before the first one. A cell that grows to this height is as high
    /// as its neighbour (a grid row stretches its cells) without knowing it before it is drawn.
    pub fn known(&self, ui: &Ui) -> f32 {
        self.memory
            .and_then(|id| ui.data(|d| d.get_temp::<f32>(id)))
            .unwrap_or(0.0)
    }

    /// Keeps `high`, the natural height of the higher contents of this frame; another frame is asked for when it is not what
    /// the cells grew to.
    pub fn remember(&self, ui: &Ui, high: f32) {
        // A row that remembers nothing has nothing to settle
        let Some(id) = self.memory else {
            return;
        };
        // A new height needs one more frame for the cells to take it
        if (self.known(ui) - high).abs() > 0.5 {
            sx_ui_kit::repaint::for_change(ui.ctx());
        }
        ui.data_mut(|d| d.insert_temp(id, high));
    }

    /// Draws `add` in the cell `index` (0 or 1); returns what it returned and how high it is.
    pub fn cell<R>(&self, ui: &mut Ui, index: usize, add: impl FnOnce(&mut Ui) -> R) -> (R, f32) {
        // The cell starts after the cells before it and their gaps
        let left = self.origin.x + index as f32 * (self.width + self.gap);
        let area = Rect::from_min_size(Pos2::new(left, self.origin.y), vec2(self.width, 0.0));
        let builder = UiBuilder::new()
            .id_salt(("cell", index))
            .max_rect(area)
            .layout(Layout::top_down(Align::Min));
        let mut cell = ui.new_child(builder);
        let result = add(&mut cell);
        (result, cell.min_rect().height())
    }

    /// Takes the room of the row, as high as its higher cell.
    pub fn finish(&self, ui: &mut Ui, high: f32) {
        let size = vec2(2.0 * self.width + self.gap, high);
        ui.allocate_rect(Rect::from_min_size(self.origin, size), Sense::hover());
    }
}
