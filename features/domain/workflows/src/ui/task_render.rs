//! Draws the task settings window: the page tree on the left, the cards of the chosen page on the right.
//!
//! Original: `TaskSettingsForm`. Ported from: `$TS packages/ui-dom/src/settings/task/task.tsx`. Every `if` and `match`
//! arm below is one `render_*` call; the rules are in `task::pages`, `task::values` and `sx_settings_model`.

use super::page_icons::get_page_icon;
use super::task_editors::{render_custom_editor, render_overlay};
use super::task_state::{TaskAction, TaskState};
use crate::task::values::{ListEntry, argb_of, list_choices, number_value, region_of, to_argb_hex};
use egui::{Color32, Ui};
use sx_kernel::i18n::I18n;
use sx_settings_model::{
    Card, Choice, Control, ControlKind, ControlState, Ctx, Page, Support, check_shown, clamp_number,
    control_state, document_path, read_path, visible_controls,
};
use sx_sharex_json::{Object, Value};
use sx_ui_kit::a11y::make_id;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ColorInputSpec, NumberFieldSpec, SelectOption, SelectSpec, SettingsNavSpec,
    TextFieldSpec, TextKind, ToggleKind, TreeNode, button, button_ex, card, card_heading, color_input, field,
    form_row, hint_label, number_field, page_title, select, settings_nav, settings_navigation, settings_page,
    text_field, text_field_mono, toggle,
};

/// What one frame of the window reads.
pub struct TaskDraw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The pages of the mode.
    pub pages: &'a [Page],
    /// The task settings on show (a workflow's effective settings, or the defaults).
    pub config: &'a Value,
    /// Platform support by feature name.
    pub features: &'a dyn Fn(&str) -> Support,
    /// The platform name.
    pub platform: &'a str,
    /// The host's device, language and time zone lists by source.
    pub lists: &'a dyn Fn(&str) -> Vec<ListEntry>,
}

impl TaskDraw<'_> {
    /// The evaluation context of the rules.
    pub fn ctx(&self) -> Ctx<'_> {
        Ctx {
            config: self.config,
            features: self.features,
            platform: self.platform,
        }
    }

    /// The stored value of a control.
    pub fn stored(&self, control: &Control) -> Option<&Value> {
        control.path.and_then(|path| read_path(self.config, path))
    }
}

/// The widget id of a control.
pub fn control_id(control: &Control) -> String {
    make_id(&["control", control.id])
}

/// A `Set` action for the control's path.
pub fn set_action(control: &Control, value: Value) -> Option<TaskAction> {
    control.path.map(|path| TaskAction::Set {
        path: document_path(path),
        value,
    })
}

/// An optional action as the list the page collects.
pub fn listed(action: Option<TaskAction>) -> Vec<TaskAction> {
    action.into_iter().collect()
}

/// Draws the whole window body and returns what the user did.
pub fn show_task(ui: &mut Ui, draw: &TaskDraw<'_>, state: &mut TaskState) -> Vec<TaskAction> {
    let mut actions = Vec::new();
    // The navigation column, then the page in its margins (the kit's settings frame)
    settings_nav(ui, draw.theme, "task-nav", |ui| {
        render_navigation(ui, draw, state)
    });
    actions.extend(settings_page(ui, draw.theme, |ui| {
        render_page_area(ui, draw, state)
    }));
    // The overlay of the page editor sits above everything
    actions.extend(render_overlay(ui, draw, state));
    actions
}

/// The nodes of the page tree: a page with its children.
fn get_nodes(draw: &TaskDraw<'_>) -> Vec<TreeNode> {
    draw.pages
        .iter()
        .filter(|page| page.parent.is_none())
        .map(|page| {
            let children: Vec<TreeNode> = draw
                .pages
                .iter()
                .filter(|child| child.parent == Some(page.id))
                .map(|child| TreeNode {
                    icon: Some(get_page_icon(child.id)),
                    ..TreeNode::leaf(child.id, &draw.i18n.tr(&child.title_key()))
                })
                .collect();
            TreeNode {
                icon: Some(get_page_icon(page.id)),
                // A group is a page with its own cards (the override card, Upload result, Screen color picker)
                own_page: true,
                ..TreeNode::parent(page.id, &draw.i18n.tr(&page.title_key()), children)
            }
        })
        .collect()
}

/// The page tree; choosing a page forgets the row and the boxes of the previous editor.
fn render_navigation(ui: &mut Ui, draw: &TaskDraw<'_>, state: &mut TaskState) {
    let nodes = get_nodes(draw);
    let spec = SettingsNavSpec {
        id: &make_id(&["task", "nav"]),
        search_label: &draw.i18n.tr("wf-task-search"),
        tree_label: &draw.i18n.tr("wf-task-nav"),
    };
    let chosen = settings_navigation(ui, draw.theme, &spec, &nodes, Some(&state.selected));
    // A new page starts with a clean list selection
    if let Some(id) = chosen {
        state.go_to(id);
    }
}

/// The cards of the chosen page, under its title.
fn render_page_area(ui: &mut Ui, draw: &TaskDraw<'_>, state: &mut TaskState) -> Vec<TaskAction> {
    let mut actions = Vec::new();
    let selected = state.selected.clone();
    // An unknown page id draws nothing
    for page in draw.pages.iter().filter(|p| p.id == selected) {
        render_title(ui, draw, page);
        actions.extend(render_page_cards(ui, draw, state, page));
    }
    actions
}

/// The cards of one page, top to bottom (the form `$TS` `TaskPageControls` draws inside other windows).
fn render_page_cards(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    page: &Page,
) -> Vec<TaskAction> {
    let mut actions = Vec::new();
    // One card after the other
    for page_card in &page.cards {
        actions.extend(render_card(ui, draw, state, page_card));
    }
    actions
}

/// Draws the cards of the page `page` alone, with no title and no navigation, and returns what the user did.
pub fn show_page_cards(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    page: &str,
) -> Vec<TaskAction> {
    let mut actions = Vec::new();
    // An unknown page id draws nothing
    for found in draw.pages.iter().filter(|p| p.id == page) {
        actions.extend(render_page_cards(ui, draw, state, found));
    }
    actions
}

/// The title of a page: its icon and its name, above the first card.
fn render_title(ui: &mut Ui, draw: &TaskDraw<'_>, page: &Page) {
    page_title(
        ui,
        draw.theme,
        get_page_icon(page.id),
        &draw.i18n.tr(&page.title_key()),
    );
}

/// One card: its heading and its visible controls.
fn render_card(ui: &mut Ui, draw: &TaskDraw<'_>, state: &mut TaskState, page_card: &Card) -> Vec<TaskAction> {
    let mut actions = Vec::new();
    card(ui, draw.theme, |ui| {
        // The card spans the page, headed by its title
        ui.set_width(ui.available_width());
        card_heading(ui, draw.theme, &draw.i18n.tr(&page_card.heading_key()));
        // Only the controls the rules leave visible
        for control in visible_controls(page_card, &draw.ctx()) {
            actions.extend(render_control(ui, draw, state, control));
        }
    });
    actions
}

/// One control, by kind.
fn render_control(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    control: &Control,
) -> Vec<TaskAction> {
    let enabled = control_state(control, &draw.ctx()) == ControlState::Enabled;
    // One drawing function per kind
    let actions = match &control.kind {
        ControlKind::Check { invert } => listed(render_check(ui, draw, control, *invert, enabled)),
        ControlKind::Number { min, max } => listed(render_number(ui, draw, control, (*min, *max), enabled)),
        ControlKind::Text { .. } | ControlKind::Folder => listed(render_text(ui, draw, control, enabled)),
        ControlKind::Select { options, .. } => listed(render_select(ui, draw, control, options, enabled)),
        ControlKind::Note => listed(render_note(ui, draw, control)),
        ControlKind::Action { command } => listed(render_action(ui, draw, state, control, command, enabled)),
        ControlKind::Job => listed(render_job(ui, draw, control, enabled)),
        ControlKind::Color | ControlKind::Size => listed(render_pending(ui, draw, control)),
        ControlKind::Custom { editor } => render_custom_editor(ui, draw, state, control, editor, enabled),
    };
    render_hint(ui, draw, control);
    actions
}

fn render_check(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    control: &Control,
    invert: bool,
    enabled: bool,
) -> Option<TaskAction> {
    let before = draw.stored(control).is_some_and(|v| check_shown(invert, v));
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
        .then(|| set_action(control, Value::from(flag)))
        .flatten()
}

fn render_number(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    control: &Control,
    (min, max): (f64, f64),
    enabled: bool,
) -> Option<TaskAction> {
    // The stored number, or the minimum when none is stored yet
    let before = draw.stored(control).and_then(Value::as_f64).unwrap_or(min);
    let mut value = before;
    let label = draw.i18n.tr(&control.label_key());
    let spec = NumberFieldSpec {
        id: &control_id(control),
        label: &label,
        min,
        max,
        step: control.step.unwrap_or(1.0),
        enabled,
        // The `sm` width of the old number field (`.w-sm`, 110 px)
        width: 110.0,
        suffix: None,
    };
    // The label column, then the box
    form_row(ui, draw.theme, &label, |ui| {
        number_field(ui, draw.theme, &spec, &mut value)
    });
    // The box may hold anything typed: only the clamped value is written
    let clamped = clamp_number(min, max, value);
    (clamped != before)
        .then(|| set_action(control, number_value(clamped)))
        .flatten()
}

/// How a committing text box looks: whether it can be edited, how wide it is, and whether its text is monospace (a path).
#[derive(Debug, Clone, Copy)]
pub struct BoxLook {
    /// Whether it can be edited.
    pub enabled: bool,
    /// Outer width in points.
    pub width: f32,
    /// 12 px monospace text (`.input.mono`).
    pub mono: bool,
}

/// A text box that commits when it loses the focus; `None` when nothing changed.
pub fn text_commit(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    id: &str,
    label: &str,
    before: &str,
    look: BoxLook,
) -> Option<String> {
    // The typed text lives in memory until the field loses focus
    let draft_id = ui.make_persistent_id((id, "draft"));
    let mut text = ui
        .data(|d| d.get_temp::<String>(draft_id))
        .unwrap_or_else(|| before.to_owned());
    let spec = TextFieldSpec {
        id,
        label,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled: look.enabled,
        width: look.width,
    };
    // A path is drawn in the monospace font, the other texts in the proportional one
    let response = if look.mono {
        text_field_mono(ui, draw.theme, &spec, &mut text)
    } else {
        text_field(ui, draw.theme, &spec, &mut text)
    };
    ui.data_mut(|d| d.insert_temp(draft_id, text.clone()));
    // Leaving the field commits the text
    let committed = response.lost_focus() && text != before;
    committed.then_some(text)
}

fn render_text(ui: &mut Ui, draw: &TaskDraw<'_>, control: &Control, enabled: bool) -> Option<TaskAction> {
    let before = draw
        .stored(control)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let label = draw.i18n.tr(&control.label_key());
    // The label column, then the box, which fills the rest of the row (`.row .ctl`)
    let text = form_row(ui, draw.theme, &label, |ui| {
        let width = ui.available_width();
        text_commit(
            ui,
            draw,
            &control_id(control),
            &label,
            &before,
            BoxLook {
                enabled,
                width,
                mono: false,
            },
        )
    })
    .inner;
    text.and_then(|t| set_action(control, Value::from(t)))
}

/// The position of the stored value among the options.
fn get_chosen(stored: Option<&Value>, options: &[Choice]) -> Option<usize> {
    let text = stored.and_then(Value::as_str)?;
    options.iter().position(|o| o.value == text)
}

/// A combo over `options`; the chosen option's value when the user picked another.
pub fn pick_option(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    (id, label): (&str, &str),
    options: &[Choice],
    before: Option<usize>,
    (placeholder, enabled): (&str, bool),
) -> Option<String> {
    let mut chosen = before;
    // The ui-kit combo takes the labels only
    let shown: Vec<SelectOption<'_>> = options
        .iter()
        .map(|o| SelectOption {
            label: &o.label,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id,
        label,
        options: &shown,
        placeholder,
        enabled,
        width: 260.0,
    };
    select(ui, draw.theme, &spec, &mut chosen);
    chosen
        .filter(|_| chosen != before)
        .and_then(|i| options.get(i))
        .map(|o| o.value.clone())
}

fn render_select(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    control: &Control,
    options: &[Choice],
    enabled: bool,
) -> Option<TaskAction> {
    let before = get_chosen(draw.stored(control), options);
    let label = draw.i18n.tr(&control.label_key());
    // The label column, then the combo
    let picked = form_row(ui, draw.theme, &label, |ui| {
        pick_option(
            ui,
            draw,
            (&control_id(control), &label),
            options,
            before,
            ("", enabled),
        )
    })
    .inner;
    picked.and_then(|v| set_action(control, Value::from(v)))
}

fn render_note(ui: &mut Ui, draw: &TaskDraw<'_>, control: &Control) -> Option<TaskAction> {
    // A note is a `.hint` line (`$TS control-view.tsx` `case "note"`)
    hint_label(ui, draw.theme, &draw.i18n.tr(&control.label_key()));
    None
}

/// What a button of the page does: `navigate:<page>` switches the page, anything else asks the host.
fn render_action(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    state: &mut TaskState,
    control: &Control,
    command: &'static str,
    enabled: bool,
) -> Option<TaskAction> {
    let pressed = button(
        ui,
        draw.theme,
        &control_id(control),
        &draw.i18n.tr(&control.label_key()),
        ButtonVariant::Default,
        false,
        enabled,
    );
    let target = command.strip_prefix("navigate:");
    // A link to another page is memory only; anything else asks the host
    match target {
        Some(page) => navigate(state, page, pressed.clicked()),
        None => pressed.clicked().then_some(TaskAction::Run(command)),
    }
}

/// Switches to a linked page when its button was pressed; the host is not asked.
fn navigate(state: &mut TaskState, page: &str, pressed: bool) -> Option<TaskAction> {
    // Nothing happens until the button is pressed
    if pressed {
        state.go_to(format!("t-{page}"));
    }
    None
}

/// A control whose editor is not built yet: its label and a note saying so.
pub fn render_pending(ui: &mut Ui, draw: &TaskDraw<'_>, control: &Control) -> Option<TaskAction> {
    ui.label(draw.i18n.tr(&control.label_key()));
    ui.weak(draw.i18n.tr("wf-task-editor-pending"));
    None
}

/// The fixed hint under a control, when it has one.
fn render_hint(ui: &mut Ui, draw: &TaskDraw<'_>, control: &Control) {
    // Only controls flagged with a hint have a message
    if control.hint {
        hint_label(ui, draw.theme, &draw.i18n.tr(&format!("set-h-{}", control.id)));
    }
}

/// A run-time combo (devices, OCR languages, time zones).
pub fn render_list(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    control: &Control,
    source: &str,
    enabled: bool,
) -> Option<TaskAction> {
    // The stored value and the entries the host lists now
    let stored = draw.stored(control).cloned().unwrap_or(Value::Null);
    let entries = (draw.lists)(source);
    let choices = list_choices(source, &entries, &stored);
    // The stored entry is the chosen one, even when the host no longer lists it
    let before = get_chosen(
        Some(&Value::from(crate::task::values::list_value_of(&stored))),
        &choices.options,
    );
    let label = draw.i18n.tr(&control.label_key());
    // An empty list greys the combo and says why
    let usable = enabled && !choices.empty;
    let placeholder = choices.placeholder.unwrap_or("");
    // The label column, then the combo
    let picked = form_row(ui, draw.theme, &label, |ui| {
        pick_option(
            ui,
            draw,
            (&control_id(control), &label),
            &choices.options,
            before,
            (placeholder, usable),
        )
    })
    .inner;
    picked.and_then(|v| set_action(control, Value::from(v)))
}

/// `Color32` of `#RRGGBB`.
fn color_of(hex: &str) -> Color32 {
    let digits = hex.trim_start_matches('#');
    let byte = |i: usize| {
        digits
            .get(i..i + 2)
            .and_then(|p| u8::from_str_radix(p, 16).ok())
            .unwrap_or(0)
    };
    Color32::from_rgb(byte(0), byte(2), byte(4))
}

/// `#RRGGBB` of a `Color32`.
fn hex_of(color: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
}

/// A colour with its alpha (the stored form is `#AARRGGBB`).
pub fn render_color(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    control: &Control,
    fallback: &str,
    enabled: bool,
) -> Option<TaskAction> {
    // The stored colour split into its RGB and alpha
    let stored = draw.stored(control).cloned().unwrap_or(Value::Null);
    let (rgb, alpha) = argb_of(&stored, fallback);
    let mut color = color_of(&rgb);
    let label = draw.i18n.tr(&control.label_key());
    let spec = ColorInputSpec {
        id: &control_id(control),
        label: &label,
        enabled,
    };
    let mut opacity = f64::from(alpha);
    let alpha_label = draw.i18n.tr("wf-task-alpha");
    // One row (`$TS` `renderColor`): the label column, the picker, and 8 px to its right the alpha spinner (`xs`, 72 px)
    form_row(ui, draw.theme, &label, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        color_input(ui, draw.theme, &spec, &mut color);
        let alpha_spec = NumberFieldSpec {
            id: &make_id(&[control.id, "alpha"]),
            label: &alpha_label,
            min: 0.0,
            max: 255.0,
            step: 1.0,
            enabled,
            width: 72.0,
            suffix: None,
        };
        number_field(ui, draw.theme, &alpha_spec, &mut opacity);
    });
    // Written back only when the colour or the alpha moved
    let next = to_argb_hex(&hex_of(color), opacity);
    let before = to_argb_hex(&rgb, f64::from(alpha));
    (next != before)
        .then(|| set_action(control, Value::from(next)))
        .flatten()
}

/// Two number boxes named by `keys` over an object value (size and region editors).
pub fn render_pair(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    control: &Control,
    fields: &[(&str, f64, f64)],
    enabled: bool,
) -> Option<TaskAction> {
    // The stored members, then the object the boxes build
    let stored = draw.stored(control).cloned().unwrap_or(Value::Null);
    let before = region_of(&stored);
    let mut now = Object::new();
    let mut changed = false;
    // One number box per member, in the order of the table
    for (key, min, max) in fields {
        let slot = ["X", "Y", "Width", "Height"]
            .iter()
            .position(|k| k == key)
            .unwrap_or(0);
        let mut value = before[slot];
        let label = draw.i18n.tr(&format!("wf-task-field-{key}"));
        let spec = NumberFieldSpec {
            id: &make_id(&[control.id, key]),
            label: &label,
            min: *min,
            max: *max,
            step: 1.0,
            enabled,
            width: 110.0,
            suffix: None,
        };
        // One row per member: its name, then the box
        form_row(ui, draw.theme, &label, |ui| {
            number_field(ui, draw.theme, &spec, &mut value)
        });
        changed |= value != before[slot];
        now.insert(*key, number_value(value));
    }
    changed.then(|| set_action(control, Value::Object(now))).flatten()
}

/// The preconfigured region (`$TS` `renderRegion`): the boxes `fields` in one row of equal columns 8 px apart, each with its label above, then the
/// *Select region…* button 8 px under them. The host cannot pick a region yet, so the button stays disabled.
pub fn render_region(
    ui: &mut Ui,
    draw: &TaskDraw<'_>,
    control: &Control,
    fields: &[(&str, f64, f64)],
    enabled: bool,
) -> Option<TaskAction> {
    // The stored members, then the object the boxes build
    let stored = draw.stored(control).cloned().unwrap_or(Value::Null);
    let before = region_of(&stored);
    let mut now = Object::new();
    let mut changed = false;
    ui.scope(|ui| {
        // Columns and lines are 8 px apart (`.grid.cols4`, `.v`)
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        ui.columns(fields.len(), |columns| {
            // One labelled number box per member, in the order of the table
            for (column, (key, min, max)) in columns.iter_mut().zip(fields) {
                let slot = ["X", "Y", "Width", "Height"]
                    .iter()
                    .position(|k| k == key)
                    .unwrap_or(0);
                let mut value = before[slot];
                let label = draw.i18n.tr(&format!("wf-task-region-{key}"));
                field(column, draw.theme, &label, None, |ui| {
                    let spec = NumberFieldSpec {
                        id: &make_id(&[control.id, key]),
                        label: &label,
                        min: *min,
                        max: *max,
                        step: 1.0,
                        enabled,
                        width: ui.available_width(),
                        suffix: None,
                    };
                    number_field(ui, draw.theme, &spec, &mut value)
                });
                changed |= value != before[slot];
                now.insert(*key, number_value(value));
            }
        });
        render_select_region(ui, draw, control);
    });
    changed.then(|| set_action(control, Value::Object(now))).flatten()
}

/// The *Select region…* button of a region editor: disabled, because the host has no region picker for this window.
fn render_select_region(ui: &mut Ui, draw: &TaskDraw<'_>, control: &Control) {
    let label = draw.i18n.tr("wf-task-region-select");
    let spec = ButtonSpec {
        id: &make_id(&["control", control.id, "select"]),
        label: &label,
        icon: Some(Icon::Scan),
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: false,
        height: H_MD,
    };
    button_ex(ui, draw.theme, &spec);
}

/// The job of a workflow as a combo over every job of the picker.
fn render_job(ui: &mut Ui, draw: &TaskDraw<'_>, control: &Control, enabled: bool) -> Option<TaskAction> {
    // Every job of every category of the picker
    let options: Vec<Choice> = crate::ui::job_picker::job_categories()
        .into_iter()
        .flat_map(|c| c.jobs)
        .map(|job| Choice {
            // The old app's name of the job (`$TS en.ts` `job.*`); a job without one reads as its member name
            label: draw.i18n.tr_or(
                &format!("set-c-t-job-{job}"),
                &sx_settings_model::build::words(&job),
            ),
            value: job,
        })
        .collect();
    // The stored job is the chosen one
    let before = get_chosen(draw.stored(control), &options);
    let label = draw.i18n.tr(&control.label_key());
    // The label column, then the combo
    let picked = form_row(ui, draw.theme, &label, |ui| {
        pick_option(
            ui,
            draw,
            (&control_id(control), &label),
            &options,
            before,
            ("", enabled),
        )
    })
    .inner;
    picked.and_then(|v| set_action(control, Value::from(v)))
}
