//! Drawing of the pipeline dialogs. Each function draws one dialog and returns the answer the user gave this frame.
//!
//! Original: the `TaskSettingsForm`-family forms. Ported from: `$TS pipeline/*.tsx`. Decisions live in `logic`; each
//! branch here is one `render_*` call.

use super::chrome::{
    BODY_BOTTOM, BODY_GAP, BODY_TOP, HeadSpec, MARGIN, Panes, Tone, get_foot, get_panes, get_size_label,
    render_divider, render_dlg_foot, render_dlg_head, render_dlg_head_bold, render_in, render_size_badge,
    render_surface,
};
use super::events::{Answer, copy_only};
use super::logic::{
    Destination, EnterRule, QuickPreset, before_emphasis, before_prompt, can_use_new_name, destination_label,
    enter_rule, is_separator_preset, is_window_flag, join_flags, quick_task_label, size_mb,
};
use super::model::{
    AfterCaptureAnswer, AfterCaptureView, BeforeUploadView, EffectsView, FileExistsChoice, FileExistsView,
    PreviewImage, UploadConfirmKind, UploadConfirmView,
};
use super::state::{AfterCaptureState, BeforeUploadState, ConfirmState, EffectsState, FileExistsState};
use super::upload_windows::render_footer_button;
use egui::{Align, Key, Layout, Pos2, Rect, RichText, Ui, UiBuilder, Vec2};
use sx_contracts::flags::{AFTER_CAPTURE_NAMES, AFTER_UPLOAD_NAMES};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_shell::escape::{ESCAPE_QUESTION_HEIGHT, confirm_escape, is_escape_asked, is_escape_pressed};
use sx_shell::kinds::ViewportKind;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::thumb::decoded_cost;
use sx_ui_kit::widgets::{
    BigButtonSpec, ButtonSpec, ButtonVariant, IconButtonSpec, ListItem, MenuEntry, MenuItem, MenuKind,
    RadioOption, SegmentSpec, TextFieldSpec, TextKind, ToggleKind, big_button, button, button_ex, card,
    classic_scroll_area, context_menu, field, icon_button_sized, list_box, menu_card, menu_list,
    radio_group_sized, segmented_tabs, text_field_mono, toggle,
};

/// What a frame of any dialog reads.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// The id of a widget of dialog `dialog`: `s-pipe-<dialog>-<parts…>`.
fn wid(dialog: &str, parts: &[&str]) -> String {
    let mut all = vec!["pipe", dialog];
    all.extend_from_slice(parts);
    a11y::make_id(&all)
}

/// Cancel when Esc was pressed this frame.
fn escape_answer(ui: &Ui) -> Option<Answer> {
    ui.input(|i| i.key_pressed(Key::Escape)).then_some(Answer::Cancel)
}

/// Cancel when the user pressed Esc and answered Yes to the question: for the windows where the user picks what to run.
fn confirmed_escape(ui: &Ui, draw: &Draw<'_>) -> Option<Answer> {
    let pressed = is_escape_pressed(ui.ctx());
    confirm_escape(ui.ctx(), draw.theme, draw.i18n, pressed).then_some(Answer::Cancel)
}

/// Whether Enter ended the edit of `field` this frame.
fn enter_in(ui: &Ui, field: &egui::Response) -> bool {
    field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}

/// Gives `response` the focus while nothing else has it.
fn focus_if_idle(response: &egui::Response) {
    let idle = response.ctx.memory(|m| m.focused().is_none());
    idle.then(|| response.request_focus());
}

/// The first answer of a frame; every widget has been drawn already.
fn first_answer(answers: Vec<Option<Answer>>) -> Option<Answer> {
    answers.into_iter().flatten().next()
}

/// A bordered push button answering `answer` when pressed.
fn render_answer_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    id: &str,
    label: &str,
    primary: bool,
    enabled: bool,
    answer: Answer,
) -> Option<Answer> {
    let r = button(
        ui,
        draw.theme,
        id,
        label,
        ButtonVariant::Default,
        primary,
        enabled,
    );
    r.clicked().then_some(answer)
}

/// A heading and its subtitle.
pub(super) fn render_heading(ui: &mut Ui, draw: &Draw<'_>, title: &str, subtitle: &str) {
    let p = draw.theme.palette();
    ui.label(RichText::new(title).strong().size(16.0).color(p.text));
    ui.label(RichText::new(subtitle).color(p.text_secondary));
    ui.add_space(8.0);
}

/// The menu text of a flag: its translated name.
fn flag_text(draw: &Draw<'_>, prefix: &str, flag: &str) -> String {
    draw.i18n.tr(&format!("pipe.{prefix}.{flag}"))
}

// ---------------------------------------------------------------- quick task menu (S-SHELL-12)

/// The least width of the menu card (`.sx-quick-menu { min-width: 260px }`).
const QUICK_MIN_WIDTH: f32 = 260.0;
/// What a row adds to its label: 10 px of padding on each side, plus the card's 1 px border and 4 px padding on each side.
const QUICK_ROW_EXTRA: f32 = 20.0 + 10.0;

/// One entry of the quick task menu: a row that answers when pressed, or a divider.
enum QuickEntry {
    /// A row with its id, text, glyph, kind and the answer it gives.
    Row(String, String, Option<Icon>, MenuKind, Answer),
    /// A divider line.
    Rule,
}

/// The entries of the menu in order: Continue, a divider, the presets (a separator preset is a divider), a divider and Cancel.
fn get_quick_entries(draw: &Draw<'_>, presets: &[QuickPreset]) -> Vec<QuickEntry> {
    let humanize = |flag: &str| flag_text(draw, "capture", flag);
    let mut entries = vec![
        QuickEntry::Row(
            wid("quick", &["continue"]),
            draw.i18n.tr("pipe.quick.continue"),
            Some(Icon::Play),
            MenuKind::Primary,
            Answer::QuickContinue,
        ),
        QuickEntry::Rule,
    ];
    // Each preset is a row, or a divider when it has no after-capture tasks
    entries.extend(presets.iter().enumerate().map(|(i, preset)| {
        // A separator preset is a divider and answers nothing
        if is_separator_preset(preset) {
            return QuickEntry::Rule;
        }
        QuickEntry::Row(
            wid("quick", &["preset", &i.to_string()]),
            quick_task_label(preset, &humanize),
            None,
            MenuKind::Normal,
            Answer::QuickPreset(i),
        )
    }));
    entries.push(QuickEntry::Rule);
    entries.push(QuickEntry::Row(
        wid("quick", &["cancel"]),
        draw.i18n.tr("pipe.quick.cancel"),
        Some(Icon::X),
        MenuKind::Normal,
        Answer::Cancel,
    ));
    entries
}

/// The kit menu entries for `entries`: a row is an item with its id and kind, a divider is a separator.
fn get_quick_menu(entries: &[QuickEntry]) -> Vec<MenuEntry<'_>> {
    entries
        .iter()
        // One kit entry per quick entry
        .map(|entry| match entry {
            QuickEntry::Row(id, label, icon, kind, _) => MenuEntry::Item(MenuItem {
                id,
                label,
                icon: *icon,
                shortcut: None,
                kind: *kind,
                enabled: true,
            }),
            QuickEntry::Rule => MenuEntry::Separator,
        })
        .collect()
}

/// The answer of the entry at `index`: a row gives its answer, a divider gives none.
fn get_quick_answer(entries: &[QuickEntry], index: usize) -> Option<Answer> {
    // Only a row answers
    if let Some(QuickEntry::Row(.., answer)) = entries.get(index) {
        Some(answer.clone())
    } else {
        None
    }
}

/// The width a row needs: its label, and 26 px for the glyph and its gap when it has one.
fn get_row_width(ui: &Ui, label: &str, has_icon: bool) -> f32 {
    let text = ui.painter().layout_no_wrap(
        label.to_owned(),
        sx_ui_kit::fonts::font(13.0, 600),
        egui::Color32::PLACEHOLDER,
    );
    // A row without a glyph is its text alone
    let glyph = if has_icon { 26.0 } else { 0.0 };
    text.size().x + glyph
}

/// The width of the card: the least width, or what the longest row needs, at most the window.
fn get_quick_width(ui: &Ui, entries: &[QuickEntry]) -> f32 {
    let widest = entries
        .iter()
        // Each entry's width: a row needs its text, and room for the glyph when it has one; a divider needs none
        .map(|entry| match entry {
            QuickEntry::Row(_, label, icon, _, _) => get_row_width(ui, label, icon.is_some()),
            QuickEntry::Rule => 0.0,
        })
        .fold(0.0, f32::max);
    (widest + QUICK_ROW_EXTRA)
        .max(QUICK_MIN_WIDTH)
        .min(ui.available_width())
}

/// Asks the window to be as high as the card (the old window is as high as its menu): only when it is not already.
fn render_fit_height(ui: &Ui, height: f32) {
    let ctx = ui.ctx();
    let size = ctx.content_rect().size();
    // A window of another height is resized, one that fits is left alone
    if (size.y - height).abs() <= 0.5 {
        return;
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(size.x, height)));
    // The card is drawn again once the window has its new size
    sx_ui_kit::repaint::for_change(ctx);
}

/// Draws the quick task menu: Continue, a row per preset (a divider for a separator) and Cancel, in a menu card.
pub fn show_quick_task(ui: &mut Ui, draw: &Draw<'_>, presets: &[QuickPreset]) -> Option<Answer> {
    // Escape cancels; then the card's rows, the first answer wins
    let escape = confirmed_escape(ui, draw);
    let entries = get_quick_entries(draw, presets);
    let menu = get_quick_menu(&entries);
    let width = get_quick_width(ui, &entries);
    let card = menu_card(ui, draw.theme, width, |ui| {
        menu_list(ui, draw.theme, &wid("quick", &["menu"]), &menu)
    });
    // The question needs more room than a short menu has
    let room = if is_escape_asked(ui.ctx()) {
        ESCAPE_QUESTION_HEIGHT
    } else {
        0.0
    };
    render_fit_height(ui, card.response.rect.height().max(room));
    // The picked entry's answer, when it is a row
    let picked = card.inner.and_then(|i| get_quick_answer(&entries, i));
    first_answer(vec![escape, picked])
}

// ---------------------------------------------------------------- preview

/// Draws the picture preview over the room the caller left (`.preview`): a checkerboard behind the picture, the size
/// badge in its bottom right corner, or the empty text; the context menu copies the picture.
pub fn show_preview(
    ui: &mut Ui,
    draw: &Draw<'_>,
    image: Option<&PreviewImage>,
    empty: &str,
) -> Option<Answer> {
    // The surface fills what is left of the caller's area
    let rect = ui.available_rect_before_wrap();
    let response = render_surface(ui, draw, rect, image.is_some());
    a11y::annotate(ui.ctx(), &response, &wid("preview", &[]));
    // The picture or the text, centred inside the border
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink(1.0))
            .layout(Layout::top_down(Align::Center).with_main_align(Align::Center)),
    );
    render_preview_body(&mut child, draw, image, empty);
    // The badge and the menu exist only for a picture
    image
        .and_then(get_size_label)
        .iter()
        .for_each(|text| render_size_badge(ui, rect, text));
    image.and_then(|img| render_preview_menu(&response, draw, img))
}

/// The picture, or the empty text.
fn render_preview_body(ui: &mut Ui, draw: &Draw<'_>, image: Option<&PreviewImage>, empty: &str) {
    let p = draw.theme.palette();
    // No picture: only the text
    let Some(img) = image else {
        ui.label(RichText::new(empty).color(p.text_secondary));
        return;
    };
    // egui loads the downscaled copy of the preview (at most 1024 px), never the whole capture; the kit's cache owns its URI
    let view = sx_ui_kit::thumb::file(
        ui.ctx(),
        "after-capture",
        &crate::pipeline::preview_view_of(&img.path),
        decoded_cost(crate::pipeline::PREVIEW_EDGE, crate::pipeline::PREVIEW_EDGE),
    );
    let picture = egui::Image::new(view);
    let area = ui.max_rect();
    // The picture scaled into the area (`object-fit: contain`), then put in its middle (`.preview { place-items: center }`)
    let source = picture
        .load_for_size(ui.ctx(), area.size())
        .ok()
        .and_then(|p| p.size());
    let size = picture.calc_size(area.size(), source);
    let response = ui.put(Rect::from_center_size(area.center(), size), picture);
    a11y::annotate(ui.ctx(), &response, &wid("preview", &["image"]));
}

/// The context menu of the preview.
fn render_preview_menu(response: &egui::Response, draw: &Draw<'_>, image: &PreviewImage) -> Option<Answer> {
    let label = draw.i18n.tr("pipe.preview.copy");
    let entries = [MenuEntry::Item(MenuItem {
        id: &wid("preview", &["copy"]),
        label: &label,
        icon: Some(Icon::Copy),
        shortcut: None,
        kind: MenuKind::Normal,
        enabled: true,
    })];
    context_menu(response, draw.theme, &wid("preview", &["menu"]), &entries)
        .map(|_| Answer::CopyPreview(image.path.clone()))
}

// ---------------------------------------------------------------- after capture (S-PIPE-01)

/// The width of the side pane of the after-capture window (`$TS` `SIDE_PANE_STYLE`): head, tabs, name and buttons.
const AFTER_SIDE_WIDTH: f32 = 440.0;

/// The height of the segmented tabs (`.seg`).
const TABS_HEIGHT: f32 = 34.0;

/// The height the file name block takes at the bottom of the body: its 24 px label line, the 34 px field and the 8 px
/// the field keeps under it.
const NAME_BLOCK: f32 = 66.0;

/// The height of the name block's label line, which is also where the field starts below the block's top.
const NAME_LABEL: f32 = 24.0;

/// The side of the copy button next to the name field, and its gap to the field.
const COPY_BUTTON: f32 = 34.0;

/// The space inside the scrolling list of flags (`padding: 2`).
const LIST_PAD: f32 = 2.0;

/// Where the blocks of the after-capture body go.
#[derive(Clone, Copy, Debug, PartialEq)]
struct AfterRows {
    /// The segmented tabs.
    tabs: Rect,
    /// The scrolling list of the selected tab.
    list: Rect,
    /// The label of the name field.
    label: Rect,
    /// The name field and the copy button.
    name: Rect,
}

/// The blocks of a body `body` big: the tabs on top, the name block at the bottom, the list taking what is between
/// them with the body's 14 px gap on both sides.
fn get_after_rows(body: Rect) -> AfterRows {
    let tabs = Rect::from_min_size(body.min, Vec2::new(body.width(), TABS_HEIGHT));
    let name_top = (body.bottom() - NAME_BLOCK).max(tabs.bottom() + 2.0 * BODY_GAP);
    AfterRows {
        tabs,
        list: Rect::from_min_max(
            Pos2::new(body.left(), tabs.bottom() + BODY_GAP),
            Pos2::new(body.right(), name_top - BODY_GAP),
        ),
        label: Rect::from_min_size(
            Pos2::new(body.left(), name_top),
            Vec2::new(body.width(), NAME_LABEL),
        ),
        name: Rect::from_min_size(
            Pos2::new(body.left(), name_top + NAME_LABEL),
            Vec2::new(body.width(), H_MD),
        ),
    }
}

/// Draws the after-capture window: the side pane (head, tabs, flags, name, buttons) on the left and the preview on the
/// right.
pub fn show_after_capture(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterCaptureView,
    state: &mut AfterCaptureState,
) -> Option<Answer> {
    // The panes are placed in the window's rectangle; the first answer wins
    let panes = get_panes(ui.max_rect(), AFTER_SIDE_WIDTH);
    let mut answers = vec![confirmed_escape(ui, draw)];
    answers.extend(render_after_side(ui, draw, view, state, &panes));
    render_divider(ui, draw, panes.divider);
    answers.push(render_after_preview(ui, draw, view, panes.preview));
    first_answer(answers)
}

/// The answer Continue gives for the current edits.
fn after_answer(view: &AfterCaptureView, state: &AfterCaptureState) -> AfterCaptureAnswer {
    // An emptied name keeps the generated one
    let name = Some(state.name.as_str()).filter(|n| !n.is_empty());
    AfterCaptureAnswer {
        file_name: name.map_or_else(|| view.file_name.clone(), |n| format!("{n}{}", state.extension)),
        after_capture: join_flags(&AFTER_CAPTURE_NAMES, &state.capture),
        after_upload: join_flags(&AFTER_UPLOAD_NAMES, &state.upload),
        // Only a changed pick travels
        destination: (state.destination != state.initial_destination)
            .then(|| view.destinations.get(state.destination).map(|d| d.id.clone()))
            .flatten(),
    }
}

/// The side pane: head, body and footer.
fn render_after_side(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterCaptureView,
    state: &mut AfterCaptureState,
    panes: &Panes,
) -> Vec<Option<Answer>> {
    // Steps: the head, the body under it, then the footer bar at the bottom
    let head = HeadSpec {
        icon: Icon::Image,
        tone: Tone::Accent,
        title: &draw.i18n.tr("pipe.after.heading"),
        subtitle: &draw.i18n.tr("pipe.after.subtitle"),
        mono: false,
        panel: true,
    };
    let bottom = render_dlg_head(ui, draw, panes.side, &head);
    let body = Rect::from_min_max(
        Pos2::new(panes.side.left() + MARGIN, bottom + BODY_TOP),
        Pos2::new(panes.side.right() - MARGIN, panes.foot.top() - BODY_BOTTOM),
    );
    let mut answers = render_after_body(ui, draw, view, state, get_after_rows(body));
    answers.push(render_after_foot(ui, draw, view, state, panes.foot));
    answers
}

/// The body: the tabs, the list of the selected tab, then the name field with the copy button.
fn render_after_body(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterCaptureView,
    state: &mut AfterCaptureState,
    rows: AfterRows,
) -> Vec<Option<Answer>> {
    // Steps: each block is drawn in its own rectangle
    render_in(ui, rows.tabs, "after-tabs", |ui| {
        render_after_tabs(ui, draw, state)
    });
    render_in(ui, rows.list, "after-list", |ui| {
        render_after_list(ui, draw, view, state, rows.list)
    });
    render_in(ui, rows.label, "after-label", |ui| render_name_label(ui, draw));
    render_in(ui, rows.name, "after-name", |ui| {
        render_after_name_row(ui, draw, view, state)
    })
}

/// The label "File name" over the field.
fn render_name_label(ui: &mut Ui, draw: &Draw<'_>) {
    let label = draw.i18n.tr("pipe.after.file.name");
    ui.label(RichText::new(label).size(13.0).color(draw.theme.palette().text));
}

/// The file name field (without the extension) and the copy button after it; Enter in the field continues.
fn render_after_name_row(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterCaptureView,
    state: &mut AfterCaptureState,
) -> Vec<Option<Answer>> {
    // The field takes what the copy button and the 8 px gap leave
    let width = ui.max_rect().width() - COPY_BUTTON - 8.0;
    ui.spacing_mut().item_spacing.x = 8.0;
    ui.horizontal(|ui| {
        let name = render_after_name(ui, draw, state, width);
        let enter = enter_in(ui, &name).then(|| Answer::AfterCapture(after_answer(view, state)));
        let copy = render_copy_button(ui, draw, view, state);
        vec![enter, copy]
    })
    .inner
}

/// The file name field, `width` wide.
fn render_after_name(
    ui: &mut Ui,
    draw: &Draw<'_>,
    state: &mut AfterCaptureState,
    width: f32,
) -> egui::Response {
    let label = draw.i18n.tr("pipe.after.file.name");
    let spec = TextFieldSpec {
        id: &wid("after", &["name"]),
        label: &label,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width,
    };
    // `$TS` draws the name in monospace (`<TextField mono>`)
    text_field_mono(ui, draw.theme, &spec, &mut state.name)
}

/// The icon button that copies the picture and nothing else; it needs a picture.
fn render_copy_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterCaptureView,
    state: &AfterCaptureState,
) -> Option<Answer> {
    let label = draw.i18n.tr("pipe.after.copy");
    let spec = IconButtonSpec {
        id: &wid("after", &["copy"]),
        icon: Icon::Copy,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: view.image.is_some(),
    };
    let response = icon_button_sized(ui, draw.theme, &spec, COPY_BUTTON);
    response
        .clicked()
        .then(|| Answer::AfterCapture(copy_only(after_answer(view, state))))
}

/// The three segments of the tabs.
fn render_after_tabs(ui: &mut Ui, draw: &Draw<'_>, state: &mut AfterCaptureState) {
    let labels = [
        draw.i18n.tr("pipe.after.tab.capture"),
        draw.i18n.tr("pipe.after.tab.destinations"),
        draw.i18n.tr("pipe.after.tab.upload"),
    ];
    let ids = [
        wid("after", &["tab", "capture"]),
        wid("after", &["tab", "destinations"]),
        wid("after", &["tab", "upload"]),
    ];
    // The glyphs of the original's tabs: the picture, the upload and the list
    let icons = [Icon::Image, Icon::Upload, Icon::ClipboardList];
    let specs: Vec<SegmentSpec<'_>> = ids
        .iter()
        .zip(&labels)
        .zip(icons)
        .map(|((id, label), icon)| SegmentSpec {
            id,
            label,
            icon: Some(icon),
            enabled: true,
        })
        .collect();
    segmented_tabs(
        ui,
        draw.theme,
        &wid("after", &["tabs"]),
        &draw.i18n.tr("pipe.after.heading"),
        &specs,
        &mut state.tab,
    );
}

/// The list of the selected tab, scrolling inside `rect` with the 2 px the list keeps around its rows.
fn render_after_list(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterCaptureView,
    state: &mut AfterCaptureState,
    rect: Rect,
) {
    // The old list shows Chromium's bar whenever it overflows
    classic_scroll_area(ui, draw.theme, rect.height(), |ui| {
        // Rows are 18 px high, 8 px apart, 2 px from the list's edge
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.add_space(LIST_PAD);
        ui.horizontal_top(|ui| {
            ui.add_space(LIST_PAD);
            ui.vertical(|ui| render_after_tab_body(ui, draw, view, state));
        });
    });
}

/// The body of the selected tab.
fn render_after_tab_body(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterCaptureView,
    state: &mut AfterCaptureState,
) {
    match state.tab {
        0 => render_capture_flags(ui, draw, state),
        1 => render_destinations(ui, draw, &view.destinations, &mut state.destination, "after"),
        _ => render_upload_flags(ui, draw, state),
    }
}

/// One check per after-capture flag the window lists, in one column.
fn render_capture_flags(ui: &mut Ui, draw: &Draw<'_>, state: &mut AfterCaptureState) {
    // The two dialog-opening flags are not offered
    let listed = AFTER_CAPTURE_NAMES
        .iter()
        .copied()
        .zip(state.capture.iter_mut())
        .filter(|(flag, _)| is_window_flag(flag));
    // One check per flag, top to bottom
    for (flag, on) in listed {
        render_flag(ui, draw, "capture", &wid("after", &["flag", flag]), flag, on);
    }
}

/// One check per after-upload flag.
fn render_upload_flags(ui: &mut Ui, draw: &Draw<'_>, state: &mut AfterCaptureState) {
    for (flag, on) in AFTER_UPLOAD_NAMES.iter().zip(state.upload.iter_mut()) {
        render_flag(ui, draw, "upload", &wid("after", &["upload", flag]), flag, on);
    }
}

/// A check for one flag.
fn render_flag(ui: &mut Ui, draw: &Draw<'_>, prefix: &str, id: &str, flag: &str, on: &mut bool) {
    let label = flag_text(draw, prefix, flag);
    toggle(ui, draw.theme, id, &label, on, ToggleKind::Checkbox, true);
}

/// The height of a radio row of the destination lists (`.radio { line-height: 18px }`).
const RADIO_ROW: f32 = 18.0;

/// The destination radios, or the note that none are set up.
fn render_destinations(
    ui: &mut Ui,
    draw: &Draw<'_>,
    destinations: &[Destination],
    selected: &mut usize,
    dialog: &str,
) {
    // Nothing to pick: say so
    if destinations.is_empty() {
        return render_note(ui, draw, &draw.i18n.tr("pipe.after.no.destinations"));
    }
    let labels: Vec<String> = destinations
        .iter()
        .map(|d| destination_label(draw.i18n, d))
        .collect();
    let ids: Vec<String> = destinations
        .iter()
        .map(|d| wid(dialog, &["dest", &d.id]))
        .collect();
    let options: Vec<RadioOption<'_>> = ids
        .iter()
        .zip(&labels)
        .map(|(id, label)| RadioOption {
            id,
            label,
            enabled: true,
        })
        .collect();
    radio_group_sized(
        ui,
        draw.theme,
        &wid(dialog, &["destinations"]),
        &draw.i18n.tr("pipe.after.tab.destinations"),
        &options,
        selected,
        RADIO_ROW,
    );
}

/// A muted note.
fn render_note(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    ui.label(RichText::new(text).color(draw.theme.palette().text_secondary));
}

/// The footer bar: Cancel and Continue (with the Enter key cap) at the right end.
fn render_after_foot(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterCaptureView,
    state: &AfterCaptureState,
    bar: Rect,
) -> Option<Answer> {
    render_dlg_foot(ui, draw, bar, |row| {
        // Right to left: the main button is the right-most
        let go = render_main_button(
            row,
            draw,
            &wid("after", &["continue"]),
            &draw.i18n.tr("pipe.continue"),
            MainButton {
                icon: None,
                hint: Some("Enter"),
            },
            Answer::AfterCapture(after_answer(view, state)),
        );
        let cancel = render_answer_button(
            row,
            draw,
            &wid("after", &["cancel"]),
            &draw.i18n.tr("pipe.cancel"),
            false,
            true,
            Answer::Cancel,
        );
        first_answer(vec![go, cancel])
    })
}

/// What a footer's main button carries besides its label.
#[derive(Clone, Copy)]
struct MainButton<'a> {
    /// The glyph in front of the label.
    icon: Option<Icon>,
    /// The key cap after the label.
    hint: Option<&'a str>,
}

/// The primary button of a footer, answering `answer` when pressed.
fn render_main_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    id: &str,
    label: &str,
    extra: MainButton<'_>,
    answer: Answer,
) -> Option<Answer> {
    let spec = ButtonSpec {
        id,
        label,
        icon: extra.icon,
        hint: extra.hint,
        variant: ButtonVariant::Default,
        active: true,
        enabled: true,
        height: H_MD,
    };
    button_ex(ui, draw.theme, &spec).clicked().then_some(answer)
}

/// The preview of the picture in `rect`, or the empty text.
fn render_after_preview(ui: &mut Ui, draw: &Draw<'_>, view: &AfterCaptureView, rect: Rect) -> Option<Answer> {
    let empty = draw.i18n.tr("pipe.after.no.preview");
    render_in(ui, rect, "after-preview", |ui| {
        show_preview(ui, draw, view.image.as_ref(), &empty)
    })
}

// ---------------------------------------------------------------- file exists (S-PIPE-04)

/// Draws the file-exists window: the head with the amber tile, the taken path, the new name and the four ways out as big action rows.
pub fn show_file_exists(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &FileExistsView,
    state: &mut FileExistsState,
) -> Option<Answer> {
    // Steps: the head, then the body in its rectangle (there is no footer: the rows are the buttons)
    let escape = escape_answer(ui);
    let window = ui.max_rect();
    let head = HeadSpec {
        icon: Icon::TriangleAlert,
        tone: Tone::Warning,
        title: &draw.i18n.tr("pipe.exists.heading"),
        subtitle: &draw.i18n.tr("pipe.exists.subtitle"),
        mono: false,
        panel: false,
    };
    let bottom = render_dlg_head(ui, draw, window, &head);
    let body = Rect::from_min_max(
        Pos2::new(window.left() + MARGIN, bottom + BODY_TOP),
        Pos2::new(window.right() - MARGIN, window.bottom() - BODY_BOTTOM),
    );
    let (enter, answers) = render_in(ui, body, "exists-body", |ui| {
        // The path chip, the field and the rows are a body gap apart
        ui.spacing_mut().item_spacing.y = BODY_GAP;
        render_exists_path(ui, draw, &view.path);
        let name = render_exists_name(ui, draw, state);
        let enter = enter_in(ui, &name)
            .then(|| exists_enter_answer(view, state))
            .flatten();
        (enter, render_exists_rows(ui, draw, view, state))
    });
    // The first answer wins: Esc, Enter in the field, then the rows in order
    let mut all = vec![escape, enter];
    all.extend(answers);
    first_answer(all)
}

/// The chip with the taken path (`.h.g8.mono-box`): a file icon and the path in monospace, which breaks anywhere to fit.
fn render_exists_path(ui: &mut Ui, draw: &Draw<'_>, path: &str) {
    let p = draw.theme.palette();
    let chip = egui::Frame::new()
        .fill(p.bg_inset)
        .stroke(egui::Stroke::new(1.0, p.border))
        .corner_radius(sx_ui_kit::theme::generated::RADIUS_SM)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            // The chip fills the body; its content is the icon and the path, 8 px apart
            ui.set_width(ui.available_width());
            // A row is as high as its line (18 px), not as high as a control
            ui.spacing_mut().interact_size.y = 18.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.add(Icon::File.image(16.0).tint(p.text_secondary));
                // `word-break: break-all`: the path breaks wherever the line is full, not at a hyphen
                let format = egui::TextFormat {
                    font_id: egui::FontId::monospace(12.0),
                    color: p.text_secondary,
                    line_height: Some(18.0),
                    ..egui::TextFormat::default()
                };
                let mut job = egui::text::LayoutJob::single_section(path.to_owned(), format);
                job.wrap.break_anywhere = true;
                ui.add(egui::Label::new(job).wrap());
            });
        });
    // The chip as a whole carries the id: a hover-only widget over its rectangle
    let whole = ui.interact(
        chip.response.rect,
        ui.scope_id().with("exists-path"),
        egui::Sense::hover(),
    );
    // A node needs a role to be published; the chip groups the icon and the path, whose label is its own node
    whole.widget_info(|| egui::WidgetInfo::new(egui::Role::GenericContainer));
    a11y::annotate(ui.ctx(), &whole, &wid("exists", &["path"]));
}

/// The four ways out, one under the other 8 px apart: *Use new name* (the accent row, with the Enter key cap, off while the name cannot be used),
/// *Overwrite*, *Use unique name* and *Cancel* (the Esc key cap and "Do not save"), each with the file it ends with.
fn render_exists_rows(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &FileExistsView,
    state: &FileExistsState,
) -> Vec<Option<Answer>> {
    // What the new name would be
    let rename_file = format!("{}{}", state.name, view.extension);
    let rename_line = get_rename_line(&state.name, &rename_file);
    let overwrite_file = format!("{}{}", view.stem, view.extension);
    let usable = can_use_new_name(&state.name, &view.stem);
    let width = ui.available_width();
    ui.spacing_mut().item_spacing.y = 8.0;
    // One row per way out, in the old order
    vec![
        render_exists_row(
            ui,
            draw,
            ExistsRow {
                which: "rename",
                icon: Icon::Pencil,
                line: &rename_line,
                key: Some("Enter"),
                primary: true,
                enabled: usable,
                width,
            },
            Answer::FileExists(FileExistsChoice::Rename(rename_file)),
        ),
        render_exists_row(
            ui,
            draw,
            ExistsRow {
                which: "overwrite",
                icon: Icon::File,
                line: &overwrite_file,
                key: None,
                primary: false,
                enabled: true,
                width,
            },
            Answer::FileExists(FileExistsChoice::Overwrite),
        ),
        render_exists_row(
            ui,
            draw,
            ExistsRow {
                which: "unique",
                icon: Icon::CopyPlus,
                line: &view.unique_name,
                key: None,
                primary: false,
                enabled: true,
                width,
            },
            Answer::FileExists(FileExistsChoice::Unique),
        ),
        render_exists_row(
            ui,
            draw,
            ExistsRow {
                which: "cancel",
                icon: Icon::X,
                line: &draw.i18n.tr("pipe.exists.donotsave"),
                key: Some("Esc"),
                primary: false,
                enabled: true,
                width,
            },
            Answer::Cancel,
        ),
    ]
}

/// The second line of the *Use new name* row: the file it would save, or a dash while no name is typed.
fn get_rename_line(name: &str, file: &str) -> String {
    // Nothing typed shows a dash
    if name.is_empty() {
        return "—".to_owned();
    }
    file.to_owned()
}

/// What one row of the file-exists window shows.
struct ExistsRow<'a> {
    /// The row's name in its id and in its title's text key (`rename`, `overwrite`, `unique`, `cancel`).
    which: &'a str,
    /// The glyph of the row's tile.
    icon: Icon,
    /// The second line: the file the row ends with.
    line: &'a str,
    /// The key cap at the right edge.
    key: Option<&'a str>,
    /// The accent row.
    primary: bool,
    /// Whether the row can be pressed.
    enabled: bool,
    /// The row's width.
    width: f32,
}

/// One big action row; returns `answer` when it was pressed.
fn render_exists_row(ui: &mut Ui, draw: &Draw<'_>, row: ExistsRow<'_>, answer: Answer) -> Option<Answer> {
    // The cancel row is titled with the plain Cancel, the others with their own text
    let title = if row.which == "cancel" {
        draw.i18n.tr("pipe.cancel")
    } else {
        draw.i18n.tr(&format!("pipe.exists.{}", row.which))
    };
    let spec = BigButtonSpec {
        id: &wid("exists", &[row.which]),
        title: &title,
        line: Some(row.line),
        icon: row.icon,
        hint: row.key,
        primary: row.primary,
        enabled: row.enabled,
        width: row.width,
    };
    big_button(ui, draw.theme, &spec).clicked().then_some(answer)
}

/// What Enter in the name field answers.
fn exists_enter_answer(view: &FileExistsView, state: &FileExistsState) -> Option<Answer> {
    match enter_rule(&state.name, &view.stem) {
        EnterRule::Nothing => None,
        EnterRule::Overwrite => Some(Answer::FileExists(FileExistsChoice::Overwrite)),
        EnterRule::Rename => Some(Answer::FileExists(FileExistsChoice::Rename(format!(
            "{}{}",
            state.name, view.extension
        )))),
    }
}

/// The new name field: the label above it, the name in monospace, flagged when it is empty.
fn render_exists_name(ui: &mut Ui, draw: &Draw<'_>, state: &mut FileExistsState) -> egui::Response {
    let label = draw.i18n.tr("pipe.exists.name");
    field(ui, draw.theme, &label, None, |ui| {
        let spec = TextFieldSpec {
            id: &wid("exists", &["name"]),
            label: &label,
            hint: "",
            kind: TextKind::Single,
            invalid: state.name.is_empty(),
            enabled: true,
            width: ui.available_width(),
        };
        text_field_mono(ui, draw.theme, &spec, &mut state.name)
    })
}

// ---------------------------------------------------------------- image effects choice

/// Draws the image effects choice: the presets, Continue and Cancel.
pub fn show_effects_choice(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &EffectsView,
    state: &mut EffectsState,
) -> Option<Answer> {
    // Steps: build the widgets in order and collect their answers
    let escape = confirmed_escape(ui, draw);
    render_heading(ui, draw, &draw.i18n.tr("pipe.effects.heading"), "");
    render_effects_list(ui, draw, view, state);
    let go = render_answer_button(
        ui,
        draw,
        &wid("effects", &["continue"]),
        &draw.i18n.tr("pipe.continue"),
        true,
        true,
        Answer::Effects(state.selected),
    );
    let cancel = render_answer_button(
        ui,
        draw,
        &wid("effects", &["cancel"]),
        &draw.i18n.tr("pipe.cancel"),
        false,
        true,
        Answer::Cancel,
    );
    first_answer(vec![escape, go, cancel])
}

/// The preset list, or the note that there are none.
fn render_effects_list(ui: &mut Ui, draw: &Draw<'_>, view: &EffectsView, state: &mut EffectsState) {
    // No presets: say so
    if view.presets.is_empty() {
        return render_note(ui, draw, &draw.i18n.tr("pipe.effects.none"));
    }
    let labels: Vec<String> = view
        .presets
        .iter()
        .enumerate()
        .map(|(i, name)| effects_label(draw.i18n, i, name))
        .collect();
    let ids: Vec<String> = (0..labels.len())
        .map(|i| wid("effects", &["item", &i.to_string()]))
        .collect();
    let items: Vec<ListItem<'_>> = ids
        .iter()
        .zip(&labels)
        .map(|(id, label)| ListItem { id, label })
        .collect();
    let picked = list_box(
        ui,
        draw.theme,
        &wid("effects", &["list"]),
        &draw.i18n.tr("pipe.effects.heading"),
        &items,
        Some(state.selected),
    );
    picked.iter().for_each(|i| state.selected = *i);
}

/// The text of a preset: its name, or `#n` when it has none.
fn effects_label(i18n: &I18n, index: usize, name: &str) -> String {
    match name.is_empty() {
        true => i18n.tr_args(
            "pipe.effects.number",
            &[("number", MessageArg::Int(i64::try_from(index + 1).unwrap_or(0)))],
            None,
        ),
        false => name.to_owned(),
    }
}

// ---------------------------------------------------------------- before upload (S-PIPE-02)

/// The width of the left pane of the before-upload window (`$TS` `SIDE_PANE_STYLE`): prompt, destinations and buttons.
const BEFORE_SIDE_WIDTH: f32 = 400.0;

/// What a card adds around its content on each side: its border and its 16 px of padding.
const CARD_INSET: f32 = 17.0;

/// The height of the card's heading line (`.card-h { line-height: 20px }`).
const CARD_HEADING: f32 = 20.0;

/// The room under the card's heading that the radios do not use: the heading's 2 px margin and the list's 2 px padding.
const CARD_LIST_TOP: f32 = 4.0;

/// The most the list of radios inside a card may be high when the card has `card` of room: the card less its border and
/// padding, the heading, the card's 12 px gap and the space over the list.
fn get_card_list_height(card: Rect) -> f32 {
    (card.height() - 2.0 * CARD_INSET - CARD_HEADING - 12.0 - CARD_LIST_TOP).max(RADIO_ROW)
}

/// Draws the before-upload window: the prompt, the destination radios and Cancel / Upload on the left, the picture (or
/// the file's name) on the right.
pub fn show_before_upload(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &BeforeUploadView,
    state: &mut BeforeUploadState,
) -> Option<Answer> {
    // Steps: mark the window's root, then draw the two panes and collect their answers
    // The root marker of the window (S-PIPE-02), so a test can tell the question is on screen
    a11y::describe_unnamed_ui(
        ui,
        egui::accesskit::Role::Group,
        ViewportKind::BeforeUpload.root_a11y_id(),
    );
    let panes = get_panes(ui.max_rect(), BEFORE_SIDE_WIDTH);
    let mut answers = vec![confirmed_escape(ui, draw)];
    answers.extend(render_before_side(ui, draw, view, state, &panes));
    render_divider(ui, draw, panes.divider);
    answers.push(render_before_preview(ui, draw, view, panes.preview));
    first_answer(answers)
}

/// The left pane: the heading with the prompt, the destinations card and the footer.
fn render_before_side(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &BeforeUploadView,
    state: &mut BeforeUploadState,
    panes: &Panes,
) -> Vec<Option<Answer>> {
    // Steps: heading and prompt, the card with the radios, then the footer
    let head = HeadSpec {
        icon: Icon::Upload,
        tone: Tone::Accent,
        title: &draw.i18n.tr("pipe.before.heading"),
        subtitle: &before_prompt(draw.i18n, view),
        mono: false,
        panel: true,
    };
    // The file name and the destination are bold in the prompt
    let bold = before_emphasis(draw.i18n, view);
    let bottom = render_dlg_head_bold(ui, draw, panes.side, &head, &bold);
    let body = Rect::from_min_max(
        Pos2::new(panes.side.left() + MARGIN, bottom + BODY_TOP),
        Pos2::new(panes.side.right() - MARGIN, panes.foot.top() - BODY_BOTTOM),
    );
    render_in(ui, body, "before-card", |ui| {
        render_before_card(ui, draw, view, state, body)
    });
    vec![render_before_foot(ui, draw, view, state, panes.foot)]
}

/// The card "Destination": its heading with the server icon, then the radios in one column.
fn render_before_card(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &BeforeUploadView,
    state: &mut BeforeUploadState,
    body: Rect,
) {
    card(ui, draw.theme, |ui| {
        // The card is as wide as the body, whatever its content
        ui.set_min_width(body.width() - 2.0 * CARD_INSET);
        render_card_heading(ui, draw, Icon::Server, &draw.i18n.tr("pipe.before.destination"));
        render_before_radios(ui, draw, view, state, get_card_list_height(body));
    });
}

/// The heading of a card: a 16 px icon and the title, 8 px apart on a 20 px line.
fn render_card_heading(ui: &mut Ui, draw: &Draw<'_>, icon: Icon, title: &str) {
    let p = draw.theme.palette();
    ui.scope(|ui| {
        // The row is the heading's 20 px line, not the theme's control height
        ui.spacing_mut().interact_size.y = CARD_HEADING;
        // The icon and the title are 8 px apart
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.horizontal(|ui| {
            // `.card-h`: the accent glyph and a 15 px semibold title
            ui.add(icon.image(16.0).tint(draw.theme.accent.start));
            ui.label(
                RichText::new(title)
                    .font(sx_ui_kit::fonts::font(15.0, 600))
                    .color(p.text),
            );
        });
    });
}

/// The radios of the card in a list that scrolls when it is taller than `height`, 2 px from the card's content edge.
fn render_before_radios(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &BeforeUploadView,
    state: &mut BeforeUploadState,
    height: f32,
) {
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 2,
            right: 2,
            top: 4,
            bottom: 2,
        })
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("before-radios")
                .max_height(height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    // Rows are 18 px high and 8 px apart
                    ui.spacing_mut().item_spacing.y = 8.0;
                    render_destinations(ui, draw, &view.destinations, &mut state.selected, "before");
                });
        });
}

/// The footer bar: Cancel and Upload at the right end; Upload sends to the selected destination and holds the focus
/// while nothing else does, so Enter answers it.
fn render_before_foot(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &BeforeUploadView,
    state: &BeforeUploadState,
    bar: Rect,
) -> Option<Answer> {
    render_dlg_foot(ui, draw, bar, |row| {
        // Right to left: the main button is the right-most
        let upload = render_before_upload(row, draw, view, state);
        let cancel = render_answer_button(
            row,
            draw,
            &wid("before", &["cancel"]),
            &draw.i18n.tr("pipe.cancel"),
            false,
            true,
            Answer::Cancel,
        );
        first_answer(vec![upload, cancel])
    })
}

/// The Upload button; with nothing to choose from it answers nothing.
fn render_before_upload(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &BeforeUploadView,
    state: &BeforeUploadState,
) -> Option<Answer> {
    let spec = ButtonSpec {
        id: &wid("before", &["upload"]),
        label: &draw.i18n.tr("pipe.before.upload"),
        icon: Some(Icon::CloudUpload),
        hint: None,
        variant: ButtonVariant::Default,
        active: true,
        enabled: true,
        height: H_MD,
    };
    let response = button_ex(ui, draw.theme, &spec);
    focus_if_idle(&response);
    // The answer needs a destination to send to
    let picked = view.destinations.get(state.selected);
    picked
        .filter(|_| response.clicked())
        .map(|d| Answer::BeforeUpload(d.id.clone()))
}

/// The right pane: the picture with its size, or the empty text over the file's name.
fn render_before_preview(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &BeforeUploadView,
    rect: Rect,
) -> Option<Answer> {
    let empty = draw.i18n.tr("pipe.before.no.preview");
    // A picture previews; anything else shows its name under the empty text
    render_in(ui, rect, "before-preview", |ui| match &view.image {
        Some(_) => show_preview(ui, draw, view.image.as_ref(), &empty),
        None => render_no_preview(ui, draw, &empty, &view.file_name),
    })
}

/// The empty text with the file's name under it, centred on the plain surface; it answers nothing.
fn render_no_preview(ui: &mut Ui, draw: &Draw<'_>, empty: &str, name: &str) -> Option<Answer> {
    // The plain surface over the room there is, then the two lines centred in it
    let rect = ui.available_rect_before_wrap();
    render_surface(ui, draw, rect, false);
    let mut inside = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink(1.0))
            .layout(Layout::top_down(Align::Center).with_main_align(Align::Center)),
    );
    render_heading(&mut inside, draw, empty, name);
    None
}

// ---------------------------------------------------------------- upload confirmations (S-PIPE-05/06)

/// The question text and the extra line of a confirmation.
fn confirm_texts(i18n: &I18n, view: &UploadConfirmView) -> (String, Option<String>) {
    match view.kind {
        UploadConfirmKind::LargeFile => (
            i18n.tr("pipe.confirm.large.message"),
            Some(i18n.tr_args(
                "pipe.confirm.large.size",
                &[
                    ("size", MessageArg::Text(size_mb(view.size_bytes.unwrap_or(0)))),
                    (
                        "limit",
                        MessageArg::Int(i64::try_from(view.limit_mb.unwrap_or(0)).unwrap_or(0)),
                    ),
                ],
                None,
            )),
        ),
        UploadConfirmKind::MultiUpload => (
            i18n.tr_args(
                "pipe.confirm.multi.message",
                &[(
                    "count",
                    MessageArg::Int(i64::try_from(view.count.unwrap_or(0)).unwrap_or(0)),
                )],
                None,
            ),
            None,
        ),
    }
}

/// The label of the proceed button.
fn confirm_ok_key(kind: UploadConfirmKind) -> &'static str {
    match kind {
        UploadConfirmKind::LargeFile => "pipe.confirm.large.continue",
        UploadConfirmKind::MultiUpload => "pipe.confirm.multi.upload",
    }
}

/// Draws an upload confirmation as the old window: the head (the question, and the size line of the large-file warning), the "don't show again"
/// box and the footer band with *Cancel* and the main button.
pub fn show_upload_confirm(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &UploadConfirmView,
    state: &mut ConfirmState,
) -> Option<Answer> {
    // Steps: mark the window's root, the head, the body in its rectangle, then the footer bar at the bottom
    // The root marker of the window (S-PIPE-05, also the multi-file question S-PIPE-06), so a test can tell it is on screen
    a11y::describe_unnamed_ui(
        ui,
        egui::accesskit::Role::Group,
        ViewportKind::UploadConfirm.root_a11y_id(),
    );
    let escape = escape_answer(ui);
    let (message, extra) = confirm_texts(draw.i18n, view);
    let window = ui.max_rect();
    let bar = get_foot(window);
    let head = HeadSpec {
        icon: get_confirm_icon(view.kind),
        tone: get_confirm_tone(view.kind),
        title: &message,
        subtitle: extra.as_deref().unwrap_or(""),
        mono: false,
        panel: false,
    };
    let bottom = render_dlg_head(ui, draw, window, &head);
    let body = Rect::from_min_max(
        Pos2::new(window.left() + MARGIN, bottom + BODY_TOP),
        Pos2::new(window.right() - MARGIN, bar.top() - BODY_BOTTOM),
    );
    render_in(ui, body, "confirm-body", |ui| {
        toggle(
            ui,
            draw.theme,
            &wid("confirm", &["dontshow"]),
            &draw.i18n.tr("pipe.confirm.dont.show"),
            &mut state.dont_show,
            ToggleKind::Checkbox,
            true,
        );
    });
    let dont_show_again = state.dont_show;
    // The answers carry the box as it is when the button is pressed
    let answer = |proceed: bool| Answer::Confirm {
        proceed,
        dont_show_again,
    };
    let (cancel, ok) = render_dlg_foot(ui, draw, bar, |row| {
        // Right to left: the main button is the right-most
        let ok = render_footer_button(
            row,
            draw,
            (&wid("confirm", &["ok"]), &draw.i18n.tr(confirm_ok_key(view.kind))),
            (get_confirm_ok_icon(view.kind), true, true),
        );
        let cancel = render_footer_button(
            row,
            draw,
            (&wid("confirm", &["cancel"]), &draw.i18n.tr("pipe.cancel")),
            (None, false, true),
        );
        (cancel, ok)
    });
    first_answer(vec![
        escape,
        ok.then(|| answer(true)),
        cancel.then(|| answer(false)),
    ])
}

/// The glyph of the head's tile: a warning for the large file, the files for the multi-file question.
fn get_confirm_icon(kind: UploadConfirmKind) -> Icon {
    // One glyph per question
    match kind {
        UploadConfirmKind::LargeFile => Icon::TriangleAlert,
        UploadConfirmKind::MultiUpload => Icon::Files,
    }
}

/// The tint of the head's tile: the warning colour for the large file, the accent for the multi-file question.
fn get_confirm_tone(kind: UploadConfirmKind) -> Tone {
    // One tint per question
    match kind {
        UploadConfirmKind::LargeFile => Tone::Warning,
        UploadConfirmKind::MultiUpload => Tone::Accent,
    }
}

/// The glyph of the main button: the multi-file question's *Upload* has the cloud-upload icon, *Continue* has none.
fn get_confirm_ok_icon(kind: UploadConfirmKind) -> Option<Icon> {
    // Only the multi-file question has one
    match kind {
        UploadConfirmKind::LargeFile => None,
        UploadConfirmKind::MultiUpload => Some(Icon::CloudUpload),
    }
}
