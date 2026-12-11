//! Drawing of the pipeline dialogs. Each function draws one dialog and returns the answer the user gave this frame.
//!
//! Original: the `TaskSettingsForm`-family forms. Ported from: `$TS pipeline/*.tsx`. Decisions live in `logic`; each
//! branch here is one `render_*` call.

use super::events::{Answer, copy_only};
use super::logic::{
    Destination, EnterRule, QuickPreset, before_prompt, can_use_new_name, destination_label, enter_rule,
    file_uri, is_separator_preset, is_window_flag, join_flags, quick_task_label, size_mb, size_text,
};
use super::model::{
    AfterCaptureAnswer, AfterCaptureView, BeforeUploadView, EffectsView, FileExistsChoice, FileExistsView,
    PreviewImage, UploadConfirmKind, UploadConfirmView,
};
use super::state::{AfterCaptureState, BeforeUploadState, ConfirmState, EffectsState, FileExistsState};
use egui::{Key, RichText, Sense, Ui, UiBuilder};
use sx_contracts::flags::{AFTER_CAPTURE_NAMES, AFTER_UPLOAD_NAMES};
use sx_contracts::message::MessageArg;
use sx_kernel::i18n::I18n;
use sx_shell::kinds::ViewportKind;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, ListItem, MenuEntry, MenuItem, MenuKind, RadioOption, TabSpec, TextFieldSpec, TextKind,
    ToggleKind, button, context_menu, list_box, radio_group, separator, tabs, text_field, toggle,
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

/// The default button of a window: it holds the focus while nothing else does, so Enter answers `answer`.
fn render_default_button(
    ui: &mut Ui,
    draw: &Draw<'_>,
    id: &str,
    label: &str,
    answer: Answer,
) -> Option<Answer> {
    let r = button(ui, draw.theme, id, label, ButtonVariant::Default, true, true);
    focus_if_idle(&r);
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

/// Draws the quick task menu: Continue, one button per preset (a rule for a separator) and Cancel.
pub fn show_quick_task(ui: &mut Ui, draw: &Draw<'_>, presets: &[QuickPreset]) -> Option<Answer> {
    // Escape cancels, then Continue, one row per preset and Cancel; the first answer wins
    let escape = escape_answer(ui);
    let mut answers = vec![escape];
    answers.push(render_quick_continue(ui, draw));
    answers.extend(
        presets
            .iter()
            .enumerate()
            .map(|(i, p)| render_quick_row(ui, draw, i, p)),
    );
    ui.add_space(8.0);
    answers.push(render_answer_button(
        ui,
        draw,
        &wid("quick", &["cancel"]),
        &draw.i18n.tr("pipe.quick.cancel"),
        false,
        true,
        Answer::Cancel,
    ));
    first_answer(answers)
}

/// The Continue button; it holds the focus while nothing else does.
fn render_quick_continue(ui: &mut Ui, draw: &Draw<'_>) -> Option<Answer> {
    let id = wid("quick", &["continue"]);
    let r = button(
        ui,
        draw.theme,
        &id,
        &draw.i18n.tr("pipe.quick.continue"),
        ButtonVariant::Default,
        true,
        true,
    );
    focus_if_idle(&r);
    r.clicked().then_some(Answer::QuickContinue)
}

/// One preset: a button, or a rule for a separator.
fn render_quick_row(ui: &mut Ui, draw: &Draw<'_>, index: usize, preset: &QuickPreset) -> Option<Answer> {
    // A separator preset is a divider and answers nothing
    if is_separator_preset(preset) {
        return render_quick_rule(ui, draw, index);
    }
    let humanize = |flag: &str| flag_text(draw, "capture", flag);
    let label = quick_task_label(preset, &humanize);
    let id = wid("quick", &["preset", &index.to_string()]);
    render_answer_button(ui, draw, &id, &label, false, true, Answer::QuickPreset(index))
}

/// The divider of a separator preset.
fn render_quick_rule(ui: &mut Ui, draw: &Draw<'_>, index: usize) -> Option<Answer> {
    separator(
        ui,
        draw.theme,
        &wid("quick", &["rule", &index.to_string()]),
        false,
    );
    None
}

// ---------------------------------------------------------------- preview

/// Draws the picture preview with its size badge, or the empty text; the context menu copies the picture.
pub fn show_preview(
    ui: &mut Ui,
    draw: &Draw<'_>,
    image: Option<&PreviewImage>,
    empty: &str,
) -> Option<Answer> {
    let size = egui::vec2(ui.available_width().min(480.0), 300.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    a11y::annotate(ui.ctx(), &response, &wid("preview", &[]));
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    render_preview_body(&mut child, draw, image, empty);
    // The menu exists only for a picture
    image.and_then(|img| render_preview_menu(&response, draw, img))
}

/// The picture and its size, or the empty text.
fn render_preview_body(ui: &mut Ui, draw: &Draw<'_>, image: Option<&PreviewImage>, empty: &str) {
    let p = draw.theme.palette();
    // No picture: only the text
    let Some(img) = image else {
        ui.label(RichText::new(empty).color(p.text_secondary));
        return;
    };
    let picture = egui::Image::new(file_uri(&img.path)).max_size(ui.max_rect().size());
    let response = ui.add(picture);
    a11y::annotate(ui.ctx(), &response, &wid("preview", &["image"]));
    size_text(img.width, img.height).iter().for_each(|text| {
        ui.label(RichText::new(text).color(p.text_secondary));
    });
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

/// Draws the after-capture window: preview on the left; name, tabs and buttons on the right.
pub fn show_after_capture(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterCaptureView,
    state: &mut AfterCaptureState,
) -> Option<Answer> {
    // Preview on the left, controls on the right; the first answer wins
    let escape = escape_answer(ui);
    let mut answers = vec![escape];
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            let empty = draw.i18n.tr("pipe.after.no.preview");
            answers.push(show_preview(ui, draw, view.image.as_ref(), &empty));
        });
        ui.vertical(|ui| answers.extend(render_after_controls(ui, draw, view, state)));
    });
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

/// Heading, name, tabs and buttons.
fn render_after_controls(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterCaptureView,
    state: &mut AfterCaptureState,
) -> Vec<Option<Answer>> {
    // Steps: build the widgets in order and collect their answers
    render_heading(
        ui,
        draw,
        &draw.i18n.tr("pipe.after.heading"),
        &draw.i18n.tr("pipe.after.subtitle"),
    );
    let name = render_after_name(ui, draw, state);
    let enter = enter_in(ui, &name).then(|| Answer::AfterCapture(after_answer(view, state)));
    render_after_tabs(ui, draw, state);
    render_after_tab_body(ui, draw, view, state);
    let buttons = render_after_buttons(ui, draw, view, state);
    vec![enter, buttons]
}

/// The file name field (without the extension).
fn render_after_name(ui: &mut Ui, draw: &Draw<'_>, state: &mut AfterCaptureState) -> egui::Response {
    let label = draw.i18n.tr("pipe.after.file.name");
    let spec = TextFieldSpec {
        id: &wid("after", &["name"]),
        label: &label,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 320.0,
    };
    text_field(ui, draw.theme, &spec, &mut state.name)
}

/// The three tab headers.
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
    let specs: Vec<TabSpec<'_>> = ids
        .iter()
        .zip(&labels)
        .map(|(id, label)| TabSpec {
            id,
            label,
            enabled: true,
        })
        .collect();
    tabs(
        ui,
        draw.theme,
        &wid("after", &["tabs"]),
        "tabs",
        &specs,
        &mut state.tab,
    );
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

/// One check per after-capture flag the window lists, in two columns so the buttons stay on screen.
fn render_capture_flags(ui: &mut Ui, draw: &Draw<'_>, state: &mut AfterCaptureState) {
    // The two dialog-opening flags are not offered
    let mut listed: Vec<(&str, &mut bool)> = AFTER_CAPTURE_NAMES
        .iter()
        .copied()
        .zip(state.capture.iter_mut())
        .filter(|(flag, _)| is_window_flag(flag))
        .collect();
    let right = listed.split_off(listed.len().div_ceil(2));
    ui.columns(2, |columns| {
        render_flag_column(&mut columns[0], draw, listed);
        render_flag_column(&mut columns[1], draw, right);
    });
}

/// One column of capture flag checks.
fn render_flag_column(ui: &mut Ui, draw: &Draw<'_>, flags: Vec<(&str, &mut bool)>) {
    for (flag, on) in flags {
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
    radio_group(
        ui,
        draw.theme,
        &wid(dialog, &["destinations"]),
        &draw.i18n.tr("pipe.after.tab.destinations"),
        &options,
        selected,
    );
}

/// A muted note.
fn render_note(ui: &mut Ui, draw: &Draw<'_>, text: &str) {
    ui.label(RichText::new(text).color(draw.theme.palette().text_secondary));
}

/// Copy, Cancel and Continue.
fn render_after_buttons(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &AfterCaptureView,
    state: &AfterCaptureState,
) -> Option<Answer> {
    // Steps: build the widgets in order and collect their answers
    let answer = after_answer(view, state);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let copy = render_answer_button(
            ui,
            draw,
            &wid("after", &["copy"]),
            &draw.i18n.tr("pipe.after.copy"),
            false,
            view.image.is_some(),
            Answer::AfterCapture(copy_only(answer.clone())),
        );
        let cancel = render_answer_button(
            ui,
            draw,
            &wid("after", &["cancel"]),
            &draw.i18n.tr("pipe.cancel"),
            false,
            true,
            Answer::Cancel,
        );
        let go = render_answer_button(
            ui,
            draw,
            &wid("after", &["continue"]),
            &draw.i18n.tr("pipe.continue"),
            true,
            true,
            Answer::AfterCapture(answer),
        );
        first_answer(vec![copy, cancel, go])
    })
    .inner
}

// ---------------------------------------------------------------- file exists (S-PIPE-04)

/// Draws the file-exists window: the taken path, a new name and the three ways out.
pub fn show_file_exists(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &FileExistsView,
    state: &mut FileExistsState,
) -> Option<Answer> {
    // Steps: build the widgets in order and collect their answers
    let escape = escape_answer(ui);
    render_heading(ui, draw, &draw.i18n.tr("pipe.exists.heading"), &view.path);
    let name = render_exists_name(ui, draw, state);
    let enter = enter_in(ui, &name)
        .then(|| exists_enter_answer(view, state))
        .flatten();
    let rename_file = format!("{}{}", state.name, view.extension);
    let overwrite_file = format!("{}{}", view.stem, view.extension);
    let usable = can_use_new_name(&state.name, &view.stem);
    let cards = [
        render_exists_card(
            ui,
            draw,
            "rename",
            usable,
            &rename_file,
            Answer::FileExists(FileExistsChoice::Rename(rename_file.clone())),
        ),
        render_exists_card(
            ui,
            draw,
            "overwrite",
            true,
            &overwrite_file,
            Answer::FileExists(FileExistsChoice::Overwrite),
        ),
        render_exists_card(
            ui,
            draw,
            "unique",
            true,
            &view.unique_name,
            Answer::FileExists(FileExistsChoice::Unique),
        ),
    ];
    let cancel = render_answer_button(
        ui,
        draw,
        &wid("exists", &["cancel"]),
        &draw.i18n.tr("pipe.cancel"),
        false,
        true,
        Answer::Cancel,
    );
    first_answer(vec![
        escape,
        enter,
        cards[0].clone(),
        cards[1].clone(),
        cards[2].clone(),
        cancel,
    ])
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

/// The new name field.
fn render_exists_name(ui: &mut Ui, draw: &Draw<'_>, state: &mut FileExistsState) -> egui::Response {
    let label = draw.i18n.tr("pipe.exists.name");
    let spec = TextFieldSpec {
        id: &wid("exists", &["name"]),
        label: &label,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 360.0,
    };
    text_field(ui, draw.theme, &spec, &mut state.name)
}

/// One way out: its button and the file it ends with.
fn render_exists_card(
    ui: &mut Ui,
    draw: &Draw<'_>,
    which: &str,
    enabled: bool,
    resulting: &str,
    answer: Answer,
) -> Option<Answer> {
    ui.horizontal(|ui| {
        let r = render_answer_button(
            ui,
            draw,
            &wid("exists", &[which]),
            &draw.i18n.tr(&format!("pipe.exists.{which}")),
            false,
            enabled,
            answer,
        );
        render_note(ui, draw, resulting);
        r
    })
    .inner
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
    let escape = escape_answer(ui);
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
    let mut answers = vec![escape_answer(ui)];
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(BEFORE_SIDE_WIDTH);
            answers.extend(render_before_side(ui, draw, view, state));
        });
        ui.vertical(|ui| answers.push(render_before_preview(ui, draw, view)));
    });
    first_answer(answers)
}

/// The left pane: the heading with the prompt, the destinations and the buttons.
fn render_before_side(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &BeforeUploadView,
    state: &mut BeforeUploadState,
) -> Vec<Option<Answer>> {
    // Steps: heading and prompt, the radios, then the footer
    render_heading(
        ui,
        draw,
        &draw.i18n.tr("pipe.before.heading"),
        &before_prompt(draw.i18n, view),
    );
    render_destinations(ui, draw, &view.destinations, &mut state.selected, "before");
    ui.add_space(8.0);
    ui.horizontal(|ui| render_before_buttons(ui, draw, view, state))
        .inner
}

/// Cancel and Upload; Upload sends to the selected destination.
fn render_before_buttons(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &BeforeUploadView,
    state: &BeforeUploadState,
) -> Vec<Option<Answer>> {
    let cancel = render_answer_button(
        ui,
        draw,
        &wid("before", &["cancel"]),
        &draw.i18n.tr("pipe.cancel"),
        false,
        true,
        Answer::Cancel,
    );
    // Nothing to choose from: Upload answers nothing
    let upload = view
        .destinations
        .get(state.selected)
        .map(|d| Answer::BeforeUpload(d.id.clone()))
        .and_then(|answer| {
            render_default_button(
                ui,
                draw,
                &wid("before", &["upload"]),
                &draw.i18n.tr("pipe.before.upload"),
                answer,
            )
        });
    vec![cancel, upload]
}

/// The right pane: the picture with its size, or the empty text over the file's name.
fn render_before_preview(ui: &mut Ui, draw: &Draw<'_>, view: &BeforeUploadView) -> Option<Answer> {
    let empty = draw.i18n.tr("pipe.before.no.preview");
    // A picture previews; anything else shows its name under the empty text
    match &view.image {
        Some(_) => show_preview(ui, draw, view.image.as_ref(), &empty),
        None => render_no_preview(ui, draw, &empty, &view.file_name),
    }
}

/// The empty text with the file's name under it; it answers nothing.
fn render_no_preview(ui: &mut Ui, draw: &Draw<'_>, empty: &str, name: &str) -> Option<Answer> {
    render_heading(ui, draw, empty, name);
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

/// Draws an upload confirmation: the question, "don't show again", proceed and cancel.
pub fn show_upload_confirm(
    ui: &mut Ui,
    draw: &Draw<'_>,
    view: &UploadConfirmView,
    state: &mut ConfirmState,
) -> Option<Answer> {
    // Steps: mark the window's root, build the widgets in order and collect their answers
    // The root marker of the window (S-PIPE-05, also the multi-file question S-PIPE-06), so a test can tell it is on screen
    a11y::describe_unnamed_ui(
        ui,
        egui::accesskit::Role::Group,
        ViewportKind::UploadConfirm.root_a11y_id(),
    );
    let escape = escape_answer(ui);
    let (message, extra) = confirm_texts(draw.i18n, view);
    ui.label(RichText::new(message).color(draw.theme.palette().text));
    extra.iter().for_each(|line| render_note(ui, draw, line));
    toggle(
        ui,
        draw.theme,
        &wid("confirm", &["dontshow"]),
        &draw.i18n.tr("pipe.confirm.dont.show"),
        &mut state.dont_show,
        ToggleKind::Checkbox,
        true,
    );
    let dont_show_again = state.dont_show;
    let ok = render_answer_button(
        ui,
        draw,
        &wid("confirm", &["ok"]),
        &draw.i18n.tr(confirm_ok_key(view.kind)),
        true,
        true,
        Answer::Confirm {
            proceed: true,
            dont_show_again,
        },
    );
    let cancel = render_answer_button(
        ui,
        draw,
        &wid("confirm", &["cancel"]),
        &draw.i18n.tr("pipe.cancel"),
        false,
        true,
        Answer::Confirm {
            proceed: false,
            dont_show_again,
        },
    );
    first_answer(vec![escape, ok, cancel])
}
