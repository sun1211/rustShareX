//! Draws the destination settings window: the category and page tree on the left, the cards of the chosen page on the right, and
//! the controls every card shares (check, text, number, combo, string list, status line, note, Remote Storage Browser button).
//! Every `if` and `match` arm below is one `render_*` call; the rules are in `logic` and `page_model`.
//!
//! Original: `DestinationSettingsWindow.axaml` + `DestinationSettingsPageBuilder`. Ported from: `$TS destination-settings.tsx`.

use super::logic::{
    card_icon, cid, draft_text, heading_text, lines_text, lines_value, nav_nodes, node_id, page_of_node,
    read_at, remote_enabled, secret_hint, shown_text, status_key, text_kind,
};
use super::model::{Action, Draw, Local};
use super::render_account::render_account;
use super::render_lists::{render_folder, render_list};
use super::render_service::{render_service, render_two_factor};
use crate::page_model::{Card, Control, ControlKind, Heading};
use egui::Ui;
use serde_json::{Value, json};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::SPACE_8;
use sx_ui_kit::widgets::{
    ButtonVariant, CardActionSpec, NumberFieldSpec, SelectOption, SelectSpec, SettingsNavSpec, TextAreaSpec,
    TextFieldSpec, ToggleKind, button, card_action, form_row, number_field, page_title, select, settings_nav,
    settings_navigation, settings_page, text_area, text_field, toggle,
};

/// Width of a text box in points.
const FIELD_W: f32 = 320.0;

/// An optional action as the list the page collects.
fn listed(action: Option<Action>) -> Vec<Action> {
    action.into_iter().collect()
}

/// A labelled row (`.row`): the label in its column at the left, then the field.
pub fn render_row<R>(ui: &mut Ui, draw: &Draw<'_>, label: &str, field: impl FnOnce(&mut Ui) -> R) -> R {
    form_row(ui, draw.theme, label, field).inner
}

/// The root marker of the window: `s-dest-01` (the root id of the design, the kind's `root` in the shell).
fn render_root_id(ui: &Ui) {
    // The screen root of S-DEST-01, so a test can tell the window is drawn
    a11y::describe_unnamed_ui(ui, egui::accesskit::Role::Group, "s-dest-01");
}

/// Draws the whole window body and returns what the user did.
pub fn show_destinations(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    render_root_id(ui);
    let mut actions = Vec::new();
    // The tree and the cards read the page; the cards may change the window's own state
    let page = local.page.clone();
    // The settings frame of the kit: the navigation column, then the page in its margins
    actions.extend(settings_nav(ui, draw.theme, "dest-nav", |ui| {
        render_tree(ui, draw, &page)
    }));
    actions.extend(settings_page(ui, draw.theme, |ui| {
        render_page_area(ui, draw, local)
    }));
    actions.extend(render_two_factor(ui, draw, local));
    actions
}

/// The category tree with its search box.
fn render_tree(ui: &mut Ui, draw: &Draw<'_>, page: &str) -> Option<Action> {
    let nodes = nav_nodes(draw.i18n, page);
    let spec = SettingsNavSpec {
        id: &sx_ui_kit::a11y::make_id(&["dest", "nav"]),
        search_label: &draw.i18n.tr("dest-search"),
        tree_label: &draw.i18n.tr("dest-nav"),
    };
    let chosen = settings_navigation(ui, draw.theme, &spec, &nodes, Some(&node_id(page)));
    // A tree click names a node; a category resolves to its first page
    chosen
        .and_then(|node| page_of_node(&node))
        .map(|id| Action::Go(id.to_owned()))
}

/// The cards of the chosen page.
fn render_page_area(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    let mut actions = Vec::new();
    let page = local.page.clone();
    // The page's name over its cards, then the cards in the original's order
    render_title(ui, draw, &page, local.busy);
    // Each card of the page
    for page_card in draw.cards {
        actions.extend(render_card(ui, draw, local, &page, page_card));
    }
    actions
}

/// The title of a destination page: the service cloud and its name (`$TS` `getTitleIcon`: a "dot" page shows `cloud-cog`).
fn render_title(ui: &mut Ui, draw: &Draw<'_>, page: &str, busy: bool) {
    // An unknown page id has no title
    for found in crate::pages::PAGES.iter().filter(|p| p.id == page) {
        let title = page_title(ui, draw.theme, Icon::CloudCog, found.title);
        // While the server is asked, the end of the title line says so
        if busy {
            render_busy(ui, draw, title.rect);
        }
    }
}

/// A spinner and "Contacting the service…" at the right end of the title line; it takes no room, so nothing below it moves.
fn render_busy(ui: &mut Ui, draw: &Draw<'_>, line: egui::Rect) {
    // From the right end: the words, then the spinner before them
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    let place = egui::UiBuilder::new().max_rect(line).layout(layout);
    ui.scope_builder(place, |ui| {
        let words = egui::RichText::new(draw.i18n.tr("dest-busy")).color(draw.theme.palette().text_secondary);
        let text = ui.label(words);
        sx_ui_kit::a11y::annotate(ui.ctx(), &text, &sx_ui_kit::a11y::make_id(&["dest", "busy"]));
        ui.add(egui::Spinner::new().size(14.0));
    });
}

/// One card: its heading and its controls.
fn render_card(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local, page: &str, page_card: &Card) -> Vec<Action> {
    let mut actions = Vec::new();
    let title = heading_text(draw.i18n, &page_card.heading);
    let spec = CardActionSpec {
        id: &cid(&["card"], &page_card.id),
        title: &title,
        icon: heading_icon(&page_card.heading),
    };
    card_action(
        ui,
        draw.theme,
        &spec,
        |_slot| (),
        |ui| {
            // Each control of the card in order
            for control in &page_card.controls {
                actions.extend(render_control(ui, draw, local, page, control));
            }
        },
    );
    actions
}

/// The glyph of a card by its heading.
fn heading_icon(heading: &Heading) -> Option<Icon> {
    // Only fixed headings have glyphs; a nested object's card has none
    match heading {
        Heading::Key(key) => card_icon(key),
        Heading::Text(_) => None,
    }
}

/// One control, by kind.
fn render_control(
    ui: &mut Ui,
    draw: &Draw<'_>,
    local: &mut Local,
    page: &str,
    control: &Control,
) -> Vec<Action> {
    // One drawing function per kind
    match &control.kind {
        ControlKind::Check
        | ControlKind::Text { .. }
        | ControlKind::Number { .. }
        | ControlKind::Select { .. }
        | ControlKind::StringList => listed(render_member(ui, draw, control)),
        ControlKind::Status => listed(render_status(ui, draw, page)),
        ControlKind::Account { .. } => render_editor(ui, |ui| render_account(ui, draw, local, control)),
        ControlKind::ObjectList { class } => {
            render_editor(ui, |ui| render_list(ui, draw, local, control, class))
        }
        ControlKind::SelectedFolder { class } => {
            render_editor(ui, |ui| render_folder(ui, draw, local, control, class))
        }
        ControlKind::Service => render_editor(ui, |ui| render_service(ui, draw, local, page)),
        ControlKind::Note => listed(render_note(ui, draw)),
        ControlKind::Action { ready_only, .. } => listed(render_remote(ui, draw, page, control, *ready_only)),
    }
}

/// A page editor is a column of its own (`.v`): its rows are 8 px apart, whatever the card's gap is.
fn render_editor<R>(ui: &mut Ui, add_editor: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = SPACE_8;
        add_editor(ui)
    })
    .inner
}

/// A field of the page: drawn over its stored value, a change becomes a `Set` of its path.
fn render_member(ui: &mut Ui, draw: &Draw<'_>, control: &Control) -> Option<Action> {
    let value = control.path.as_deref().and_then(|p| read_at(draw.config, p));
    let changed = render_field(ui, draw, control, value)?;
    control.path.clone().map(|path| Action::Set(path, changed))
}

/// A field control by kind over its stored value; returns the new value when the user changed it (the list editor draws the
/// fields of the selected item with this too).
pub fn render_field(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    stored: Option<&Value>,
) -> Option<Value> {
    // One drawing function per kind; the kinds of a list item that are no fields draw nothing
    match &control.kind {
        ControlKind::Check => render_check(ui, draw, control, stored),
        ControlKind::Text { secret } => render_text(ui, draw, control, stored, *secret),
        ControlKind::Number { max } => render_number(ui, draw, control, stored, *max),
        ControlKind::Select { options } => render_select(ui, draw, control, stored, options),
        ControlKind::StringList => render_string_list(ui, draw, control, stored),
        ControlKind::Status
        | ControlKind::Service
        | ControlKind::Account { .. }
        | ControlKind::ObjectList { .. }
        | ControlKind::SelectedFolder { .. }
        | ControlKind::Note
        | ControlKind::Action { .. } => None,
    }
}

/// A check box over a bool member.
fn render_check(ui: &mut Ui, draw: &Draw<'_>, control: &Control, stored: Option<&Value>) -> Option<Value> {
    let before = stored.and_then(Value::as_bool).unwrap_or(false);
    let mut shown = before;
    toggle(
        ui,
        draw.theme,
        &cid(&["control"], &control.id),
        &control.label,
        &mut shown,
        ToggleKind::Checkbox,
        true,
    );
    // Only a change writes
    (shown != before).then_some(Value::Bool(shown))
}

/// A text box over a string member; a stored secret shows an empty box with the "stored securely" hint.
fn render_text(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    stored: Option<&Value>,
    secret: bool,
) -> Option<Value> {
    let stored_text = stored.and_then(Value::as_str).unwrap_or("");
    let before = shown_text(stored_text, secret);
    // The typed text lives in memory until the field loses focus
    let draft_id = ui.make_persistent_id((control.id.as_str(), "draft"));
    let mut text = draft_text(ui.data(|d| d.get_temp::<(String, String)>(draft_id)), &before);
    let hint = draw.i18n.tr("dest-secret-hint");
    let spec = TextFieldSpec {
        id: &cid(&["control"], &control.id),
        label: &control.label,
        // A stored secret says so in the empty box
        hint: secret_hint(secret, stored_text, &hint),
        kind: text_kind(secret),
        invalid: false,
        enabled: true,
        width: FIELD_W,
    };
    let response = render_row(ui, draw, &control.label, |ui| {
        text_field(ui, draw.theme, &spec, &mut text)
    });
    ui.data_mut(|d| d.insert_temp(draft_id, (before.clone(), text.clone())));
    // Leaving the field commits a changed text
    let committed = response.lost_focus() && text != before;
    committed.then_some(Value::String(text))
}

/// A numeric box over a number member.
fn render_number(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    stored: Option<&Value>,
    max: f64,
) -> Option<Value> {
    let before = stored.and_then(Value::as_f64).unwrap_or(0.0);
    let mut value = before;
    let spec = NumberFieldSpec {
        id: &cid(&["control"], &control.id),
        label: &control.label,
        min: 0.0,
        max,
        step: 1.0,
        enabled: true,
        width: 140.0,
        suffix: None,
    };
    render_row(ui, draw, &control.label, |ui| {
        number_field(ui, draw.theme, &spec, &mut value)
    });
    let clamped = value.clamp(0.0, max);
    // Whole numbers are stored as integers
    (clamped != before).then(|| json!(clamped as i64))
}

/// A combo over an enum member.
fn render_select(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    stored: Option<&Value>,
    options: &[crate::page_model::Choice],
) -> Option<Value> {
    // The stored member names the chosen option
    let current = stored.and_then(Value::as_str).unwrap_or("");
    let before = options.iter().position(|o| o.value == current);
    let mut chosen = before;
    let shown: Vec<SelectOption<'_>> = options
        .iter()
        .map(|o| SelectOption {
            label: &o.label,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: &cid(&["control"], &control.id),
        label: &control.label,
        options: &shown,
        placeholder: "",
        enabled: true,
        width: 280.0,
    };
    render_row(ui, draw, &control.label, |ui| {
        select(ui, draw.theme, &spec, &mut chosen)
    });
    let picked = chosen.filter(|_| chosen != before).and_then(|i| options.get(i));
    picked.map(|o| Value::String(o.value.clone()))
}

/// A string list member: one entry per line.
fn render_string_list(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    stored: Option<&Value>,
) -> Option<Value> {
    let before = stored.map(lines_text).unwrap_or_default();
    let draft_id = ui.make_persistent_id((control.id.as_str(), "lines"));
    let mut text = draft_text(ui.data(|d| d.get_temp::<(String, String)>(draft_id)), &before);
    let hint = draw.i18n.tr("dest-string-list");
    let spec = TextAreaSpec {
        id: &cid(&["strings"], &control.id),
        label: &control.label,
        hint: &hint,
        rows: 4,
        read_only: false,
        mono: false,
        enabled: true,
        width: FIELD_W,
    };
    let response = render_row(ui, draw, &control.label, |ui| {
        text_area(ui, draw.theme, &spec, &mut text)
    });
    ui.data_mut(|d| d.insert_temp(draft_id, (before.clone(), text.clone())));
    // Leaving the box commits the changed lines
    let committed = response.lost_focus() && text != before;
    committed.then(|| lines_value(&text))
}

/// The page readiness line: "Ready to upload" or "Not configured yet".
fn render_status(ui: &mut Ui, draw: &Draw<'_>, page: &str) -> Option<Action> {
    let ready = read_at(draw.config, &format!("$status.{page}")).and_then(Value::as_bool) == Some(true);
    super::render_service::render_state(ui, draw, &cid(&["status"], page), ready, status_key(ready));
    None
}

/// The note of a page with nothing to configure.
fn render_note(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    ui.label(draw.i18n.tr("dest-note-none"));
    None
}

/// The Remote Storage Browser button (FTP and Amazon S3), enabled once the page is ready.
fn render_remote(
    ui: &mut Ui,
    draw: &Draw<'_>,
    page: &str,
    control: &Control,
    ready_only: bool,
) -> Option<Action> {
    let ready = read_at(draw.config, &format!("$status.{page}")).and_then(Value::as_bool) == Some(true);
    let pressed = button(
        ui,
        draw.theme,
        &cid(&["control"], &control.id),
        &draw.i18n.tr("dest-remote-browser"),
        ButtonVariant::Default,
        false,
        remote_enabled(ready, ready_only),
    );
    // The browser opens its own window
    pressed
        .clicked()
        .then(|| Action::Run("remote_storage.open_window", json!({ "open": true })))
}
