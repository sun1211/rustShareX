//! Draws the settings window: the page list on the left, the cards of the chosen page on the right.
//!
//! Original: `ApplicationSettingsWindow`. Ported from: `$TS packages/ui-dom/src/settings/application/`. Every `if` and
//! `match` arm below is one `render_*` call; the rules are in `model`.

use super::events::Action;
use super::model::{
    Card, Choice, Control, ControlKind, ControlState, Ctx, Page, Support, check_shown, clamp_number,
    control_state, document_path, read_path, visible_controls,
};
use super::page_icons::{get_action_icon, get_page_icon};
use super::render_editors::{
    ChecklistHook, EditorsView, render_browse, render_checklist, render_clipboard_formats, render_hint_line,
    render_integrations, render_personal_folder, render_screenshots_folder, render_size,
};
use egui::{Color32, Ui};
use serde_json::Value as Json;
use sx_kernel::i18n::I18n;
use sx_sharex_json::Value;
use sx_ui_kit::a11y;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ColorInputSpec, NumberFieldSpec, SelectOption, SelectSpec, SettingsNavSpec,
    TextFieldSpec, TextKind, ToggleKind, TreeNode, button, button_ex, card, card_heading,
    card_heading_action, color_input, form_row, logic, number_field, page_title, select, settings_nav,
    settings_navigation, settings_page, text_field, text_field_mono, toggle,
};

/// Width of the path box of a folder row (`<TextField mono width="lg">`, `.w-lg`).
const FOLDER_BOX_W: f32 = 260.0;
/// The accent shown while no valid `#RRGGBB` is stored (`$TS control-view.tsx` `colorValue`).
const DEFAULT_ACCENT: Color32 = Color32::from_rgb(0x10, 0x74, 0xC1);

/// What one frame of the window reads.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// Every page, in order.
    pub pages: &'a [Page],
    /// The application configuration.
    pub config: &'a Value,
    /// Platform support by feature name.
    pub features: &'a dyn Fn(&str) -> Support,
    /// The platform name.
    pub platform: &'a str,
    /// The page on show.
    pub selected: &'a str,
    /// The restart banner is up.
    pub restart_required: bool,
    /// What the editors read beyond the configuration.
    pub editors: &'a EditorsView<'a>,
}

impl Draw<'_> {
    fn ctx(&self) -> Ctx<'_> {
        Ctx {
            config: self.config,
            features: self.features,
            platform: self.platform,
        }
    }
}

/// Draws the whole window body and returns what the user did.
pub fn show_settings(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    let mut actions = Vec::new();
    // The navigation column, then the page in its margins (the kit's settings frame)
    actions.extend(settings_nav(ui, draw.theme, "settings-nav", |ui| {
        render_navigation(ui, draw)
    }));
    actions.extend(settings_page(ui, draw.theme, |ui| render_page_area(ui, draw)));
    actions
}

/// The page list with its search box.
fn render_navigation(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    let nodes: Vec<TreeNode> = draw
        .pages
        .iter()
        .map(|page| TreeNode {
            icon: Some(get_page_icon(page.id)),
            ..TreeNode::leaf(page.id, &draw.i18n.tr(&page.title_key()))
        })
        .collect();
    let spec = SettingsNavSpec {
        id: &a11y::make_id(&["settings", "nav"]),
        search_label: &draw.i18n.tr("set-search"),
        tree_label: &draw.i18n.tr("set-nav"),
    };
    settings_navigation(ui, draw.theme, &spec, &nodes, Some(draw.selected)).map(Action::Navigate)
}

/// The banner (when up) and the cards of the chosen page.
fn render_page_area(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    let mut actions = Vec::new();
    // The banner sits above the page while a restart is pending
    actions.extend(draw.restart_required.then(|| render_banner(ui, draw)).flatten());
    // An unknown page id draws nothing
    for page in draw.pages.iter().filter(|p| p.id == draw.selected) {
        render_title(ui, draw, page);
        // Then its cards, top to bottom
        for page_card in &page.cards {
            actions.extend(render_card(ui, draw, page_card));
        }
    }
    actions
}

/// The title of a page: its icon and its name, above the first card.
fn render_title(ui: &mut Ui, draw: &Draw<'_>, page: &Page) {
    page_title(
        ui,
        draw.theme,
        get_page_icon(page.id),
        &draw.i18n.tr(&page.title_key()),
    );
}

/// The restart banner with its button.
fn render_banner(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    let mut action = None;
    // The message and the button share a row
    ui.horizontal(|ui| {
        ui.label(draw.i18n.tr("set-restart-banner"));
        // The button's stable id
        let id = a11y::make_id(&["restart", "now"]);
        let pressed = button(
            ui,
            draw.theme,
            &id,
            &draw.i18n.tr("set-restart-now"),
            ButtonVariant::Default,
            true,
            true,
        );
        action = pressed.clicked().then_some(Action::RestartNow);
    });
    action
}

/// One card: its heading and its visible controls.
fn render_card(ui: &mut Ui, draw: &Draw<'_>, page_card: &Card) -> Vec<Action> {
    let mut actions = Vec::new();
    let shown = card(ui, draw.theme, |ui| {
        // The card spans the page, headed by its title
        ui.set_width(ui.available_width());
        actions.extend(render_card_head(ui, draw, page_card));
        // Only the controls the rules leave visible
        for control in visible_controls(page_card, &draw.ctx()) {
            actions.extend(render_control(ui, draw, control));
        }
    });
    publish_card(ui, draw, page_card, &shown.response);
    actions
}

/// Names the card's frame as a group of the window (`$TS` `card-<id>`), so a picture can be cut to it.
fn publish_card(ui: &Ui, draw: &Draw<'_>, page_card: &Card, frame: &egui::Response) {
    let title = draw.i18n.tr(&page_card.heading_key());
    frame.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Group, true, title.as_str()));
    a11y::annotate(ui.ctx(), frame, &a11y::make_id(&["card", page_card.id]));
}

/// The host panel whose button sits in the heading of `card`: only the Checklist card has one, and only when the host supplies the panel.
fn get_card_panel<'a>(draw: &'a Draw<'_>, card: &Card) -> Option<&'a ChecklistHook<'a>> {
    let has_checklist = card
        .controls
        .iter()
        .any(|c| matches!(&c.kind, ControlKind::Custom { editor } if *editor == "checklist"));
    // The other cards, and a Checklist card without a panel, keep a plain heading
    draw.editors.checklist.as_ref().filter(|_| has_checklist)
}

/// The heading of a card: its title and, for the Checklist card, the panel's action at the right end of the row.
fn render_card_head(ui: &mut Ui, draw: &Draw<'_>, card: &Card) -> Vec<Action> {
    let title = draw.i18n.tr(&card.heading_key());
    // A card with a panel action gets the row with the slot, every other card the plain title
    match get_card_panel(draw, card) {
        Some(hook) => render_card_head_action(ui, draw, &title, hook),
        None => render_card_head_plain(ui, draw, &title),
    }
}

/// The plain heading of a card: its title and nothing at the right end.
fn render_card_head_plain(ui: &mut Ui, draw: &Draw<'_>, title: &str) -> Vec<Action> {
    card_heading(ui, draw.theme, title);
    Vec::new()
}

/// The heading row of a card with the panel's action in its slot.
fn render_card_head_action(
    ui: &mut Ui,
    draw: &Draw<'_>,
    title: &str,
    hook: &ChecklistHook<'_>,
) -> Vec<Action> {
    card_heading_action(ui, draw.theme, title, |ui| {
        hook.panel
            .action(ui, draw.theme, draw.i18n, hook.view)
            .into_iter()
            .map(Action::Panel)
            .collect()
    })
    .inner
}

/// One control, by kind.
fn render_control(ui: &mut Ui, draw: &Draw<'_>, control: &Control) -> Vec<Action> {
    let enabled = control_state(control, &draw.ctx()) == ControlState::Enabled;
    // One drawing function per kind
    let actions = match &control.kind {
        ControlKind::Check { invert } => listed(render_check(ui, draw, control, *invert, enabled)),
        ControlKind::Number { min, max } => listed(render_number(ui, draw, control, (*min, *max), enabled)),
        ControlKind::Text { secret } => listed(render_text(ui, draw, control, *secret, enabled)),
        ControlKind::Folder => render_folder(ui, draw, control, enabled),
        ControlKind::Color => listed(render_color(ui, draw, control, enabled)),
        ControlKind::Select { options, numeric } => {
            listed(render_select(ui, draw, control, options, *numeric, enabled))
        }
        ControlKind::Note => listed(render_note(ui, draw, control)),
        ControlKind::Action { command } => listed(render_action(ui, draw, control, command, enabled)),
        ControlKind::Size => listed(render_size(ui, draw, control)),
        ControlKind::Custom { editor } => render_custom(ui, draw, control, editor),
        ControlKind::Job => listed(render_job(ui, draw, control, enabled)),
    };
    render_hint(ui, draw, control);
    actions
}

/// An optional action as the list the page collects.
fn listed(action: Option<Action>) -> Vec<Action> {
    action.into_iter().collect()
}

/// A control another editor draws, by editor name.
fn render_custom(ui: &mut Ui, draw: &Draw<'_>, control: &Control, editor: &str) -> Vec<Action> {
    // One drawing function per editor; an unknown name is a page-model bug and draws the pending note
    match editor {
        "personal-folder" => listed(render_personal_folder(ui, draw, control)),
        "screenshots-folder" => listed(render_screenshots_folder(ui, draw, control)),
        "checklist" => render_checklist(ui, draw, control),
        "clipboard-formats" => render_clipboard_formats(ui, draw, control),
        "integrations" => render_integrations(ui, draw, control),
        _ => listed(render_pending(ui, draw, control)),
    }
}

/// The widget id of a control.
fn control_id(control: &Control) -> String {
    a11y::make_id(&["control", control.id])
}

/// The stored value of a control.
fn stored<'a>(draw: &'a Draw<'_>, control: &Control) -> Option<&'a Value> {
    control.path.and_then(|path| read_path(draw.config, path))
}

/// A `Set` action for the control's path.
fn set_action(control: &Control, value: Json) -> Option<Action> {
    control.path.map(|path| Action::Set {
        path: document_path(path),
        value,
    })
}

fn render_check(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    invert: bool,
    enabled: bool,
) -> Option<Action> {
    let before = stored(draw, control).is_some_and(|v| check_shown(invert, v));
    let mut shown = before;
    toggle(
        ui,
        draw.theme,
        &control_id(control),
        &draw.i18n.tr(&control.label_key()),
        &mut shown,
        ToggleKind::Checkbox,
        enabled,
    );
    // The stored flag is the opposite of an inverted check
    let flag = shown != invert;
    (shown != before)
        .then(|| set_action(control, Json::Bool(flag)))
        .flatten()
}

fn render_number(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    (min, max): (f64, f64),
    enabled: bool,
) -> Option<Action> {
    let before = stored(draw, control).and_then(Value::as_f64).unwrap_or(min);
    let mut value = before;
    let label = draw.i18n.tr(&control.label_key());
    let spec = NumberFieldSpec {
        id: &control_id(control),
        label: &label,
        min,
        max,
        step: 1.0,
        enabled,
        width: 120.0,
        suffix: None,
    };
    // The label column, then the box
    form_row(ui, draw.theme, &label, |ui| {
        number_field(ui, draw.theme, &spec, &mut value)
    });
    let clamped = clamp_number(min, max, value);
    // Whole numbers are stored as integers
    (clamped != before)
        .then(|| set_action(control, Json::from(clamped as i64)))
        .flatten()
}

fn render_text(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    secret: bool,
    enabled: bool,
) -> Option<Action> {
    let label = draw.i18n.tr(&control.label_key());
    let draft = draft_id(ui, control);
    // The label column, then the box that fills the rest of the row (`<TextField row>` has no width of its own)
    form_row(ui, draw.theme, &label, |ui| {
        let width = ui.available_width();
        render_text_box(ui, draw, (control, draft), (secret, enabled), (width, false))
    })
    .inner
}

/// The box of a text row: the typed text lives in memory until the field loses focus, which commits it.
fn render_text_box(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (control, draft): (&Control, egui::Id),
    (secret, enabled): (bool, bool),
    (width, mono): (f32, bool),
) -> Option<Action> {
    let before = stored(draw, control)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    // The typed text lives in memory until the field loses focus
    let mut text = ui
        .data(|d| d.get_temp::<String>(draft))
        .unwrap_or_else(|| before.clone());
    let label = draw.i18n.tr(&control.label_key());
    // A secret hides its characters
    let kind = if secret {
        TextKind::Password
    } else {
        TextKind::Single
    };
    let spec = TextFieldSpec {
        id: &control_id(control),
        label: &label,
        hint: "",
        kind,
        invalid: false,
        enabled,
        width,
    };
    // A path is shown in the monospace font
    let response = if mono {
        text_field_mono(ui, draw.theme, &spec, &mut text)
    } else {
        text_field(ui, draw.theme, &spec, &mut text)
    };
    ui.data_mut(|d| d.insert_temp(draft, text.clone()));
    // Leaving the field commits the text
    let committed = response.lost_focus() && text != before;
    committed
        .then(|| set_action(control, Json::String(text)))
        .flatten()
}

/// Where a text row keeps the text typed into its box.
pub(super) fn draft_id(ui: &Ui, control: &Control) -> egui::Id {
    ui.make_persistent_id((control.id, "draft"))
}

/// A folder row: the label column, then the 260 px monospace path box with its small Browse… button (off with the row, `$TS` `isPickLocked`).
fn render_folder(ui: &mut Ui, draw: &Draw<'_>, control: &Control, enabled: bool) -> Vec<Action> {
    let label = draw.i18n.tr(&control.label_key());
    let draft = draft_id(ui, control);
    // The box and the button share the row; the box's commit and the button's request are both reported
    form_row(ui, draw.theme, &label, |ui| {
        let typed = render_text_box(ui, draw, (control, draft), (false, enabled), (FOLDER_BOX_W, true));
        let browse = render_browse(ui, draw, (control, draft), enabled);
        typed.into_iter().chain(browse).collect()
    })
    .inner
}

fn render_select(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    options: &[Choice],
    numeric: bool,
    enabled: bool,
) -> Option<Action> {
    // The stored value (text or number) names the chosen option
    let current = stored(draw, control).and_then(|v| {
        v.as_str()
            .map(str::to_owned)
            .or_else(|| v.as_f64().map(|n| format!("{n}")))
    });
    let before = current.and_then(|c| options.iter().position(|o| o.value == c));
    let mut chosen = before;
    let label = draw.i18n.tr(&control.label_key());
    let shown: Vec<SelectOption<'_>> = options
        .iter()
        .map(|o| SelectOption {
            label: &o.label,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: &control_id(control),
        label: &label,
        options: &shown,
        placeholder: "",
        enabled,
        // The old selects are 260 px wide (`<Select row width="lg">`, `.w-lg`)
        width: 260.0,
    };
    // The label column, then the combo
    form_row(ui, draw.theme, &label, |ui| {
        select(ui, draw.theme, &spec, &mut chosen)
    });
    let picked = chosen.filter(|_| chosen != before).and_then(|i| options.get(i));
    picked.and_then(|o| set_action(control, choice_value(o, numeric)))
}

/// The colour a stored accent text shows: its first seven characters when they are `#RRGGBB`, else the default blue.
fn accent_of(stored: Option<&Value>) -> Color32 {
    let text = stored.and_then(Value::as_str).unwrap_or_default();
    // A longer `#AARRGGBB` is cut to its first seven characters, as the original does
    let head = text.get(..7).filter(|head| head.starts_with('#'));
    head.and_then(logic::parse_hex_color).unwrap_or(DEFAULT_ACCENT)
}

/// The accent colour: a swatch and a hex box. Only text that parses changes the colour, and it is stored as
/// `#RRGGBB` in upper case (`$TS misc.tsx` `onChange(value.toUpperCase())`).
fn render_color(ui: &mut Ui, draw: &Draw<'_>, control: &Control, enabled: bool) -> Option<Action> {
    let before = accent_of(stored(draw, control));
    let mut color = before;
    let label = draw.i18n.tr(&control.label_key());
    let spec = ColorInputSpec {
        id: &control_id(control),
        label: &label,
        enabled,
    };
    // The label column, then the swatch and the box
    form_row(ui, draw.theme, &label, |ui| {
        color_input(ui, draw.theme, &spec, &mut color)
    });
    // The stored form has no alpha: drop it, then write the whole colour
    let [r, g, b, _] = color.to_srgba_unmultiplied();
    let canonical = logic::format_hex_color(Color32::from_rgb(r, g, b));
    (color != before)
        .then(|| set_action(control, Json::String(canonical)))
        .flatten()
}

/// A tray click job: a combo over every `HotkeyType` member, in the order of the original's enum.
fn render_job(ui: &mut Ui, draw: &Draw<'_>, control: &Control, enabled: bool) -> Option<Action> {
    // The members of the enum are the options; the stored member name is the chosen one
    let options: Vec<Choice> = sx_config::enum_def("HotkeyType")
        .map(|def| def.members)
        .unwrap_or_default()
        .iter()
        .map(|member| Choice {
            value: (*member).to_owned(),
            // The name the catalog gives the job, as the main window and the hotkeys show it (`job-<Name>`)
            label: draw.i18n.tr(&format!("job.{member}")),
        })
        .collect();
    render_select(ui, draw, control, &options, false, enabled)
}

/// The JSON of a chosen option: a number for a numeric combo, its text otherwise.
fn choice_value(choice: &Choice, numeric: bool) -> Json {
    // A numeric combo stores its option as an integer
    match (numeric, choice.value.parse::<i64>()) {
        (true, Ok(number)) => Json::from(number),
        _ => Json::String(choice.value.clone()),
    }
}

fn render_note(ui: &mut Ui, draw: &Draw<'_>, control: &Control) -> Option<Action> {
    // A note is a `.hint` line (`$TS control-view.tsx` `case "note"`)
    render_hint_line(ui, draw, &draw.i18n.tr(&control.label_key()));
    None
}

fn render_action(
    ui: &mut Ui,
    draw: &Draw<'_>,
    control: &Control,
    command: &'static str,
    enabled: bool,
) -> Option<Action> {
    let label = draw.i18n.tr(&control.label_key());
    // The design's icon in front of the label, for the buttons that have one
    let spec = ButtonSpec {
        id: &control_id(control),
        label: &label,
        icon: get_action_icon(control.id),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled,
        height: H_MD,
    };
    button_ex(ui, draw.theme, &spec)
        .clicked()
        .then_some(Action::Run(command))
}

/// A control whose editor is not built yet: its label and a note saying so.
fn render_pending(ui: &mut Ui, draw: &Draw<'_>, control: &Control) -> Option<Action> {
    ui.label(draw.i18n.tr(&control.label_key()));
    ui.weak(draw.i18n.tr("set-editor-pending"));
    None
}

/// The fixed hint under a control, when it has one.
fn render_hint(ui: &mut Ui, draw: &Draw<'_>, control: &Control) {
    // Only controls flagged with a hint have a message
    if control.hint {
        render_hint_line(ui, draw, &draw.i18n.tr(&format!("set-h-{}", control.id)));
    }
}
