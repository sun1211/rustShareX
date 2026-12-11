//! Draws the five tabs of the custom uploader editor (Overview, Request, Body, Response, Test). Every `if` and `match` arm below is
//! one `render_*` call; the rules are in `custom_logic`.
//!
//! Original: `CustomUploaderSettingsWindow.axaml` (the section panels). Ported from: `$TS custom-uploader-settings.tsx`
//! (`renderOverview` … `renderTest`).

use super::custom_kv::{ARGUMENTS, HEADERS, KvSpec, PARAMETERS, VarSpec, render_kv, render_variable_field};
use super::custom_logic::{
    BODIES, INPUT_VARIABLES, METHODS, RESPONSE_VARIABLES, Var, active_of, can_test, field_width, flag_icon,
    flag_key, flags, flags_patch, position_of, text_of, text_or, text_patch, titles_of, wid,
};
use super::custom_model::{Action, Draw, Local, Reformat, Section};
use egui::{RichText, Ui};
use sx_sxcu::DestinationFlag;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{
    ButtonVariant, CardActionSpec, SelectOption, SelectSpec, TextFieldSpec, TextKind, ToggleKind, button,
    card, card_action, empty_block, select, text_field, toggle,
};

/// Width of the label column of a labelled field, in points.
const LABEL_W: f32 = 140.0;

/// Space between two cards, in points.
const GAP: f32 = 12.0;

/// Width of the Test URL syntax button and its gap, in points.
const SYNTAX_BUTTON_W: f32 = 190.0;

/// Draws the tab on show and returns what the user did in it.
pub fn render_section(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local, section: Section) -> Vec<Action> {
    // The panel's root id, so a test can tell which tab is drawn
    a11y::describe_unnamed_ui(
        ui,
        egui::accesskit::Role::Group,
        &wid(&["section", section.key()]),
    );
    // One drawing function per tab
    match section {
        Section::Overview => render_overview(ui, draw),
        Section::Request => render_request(ui, draw, local),
        Section::Body => render_body(ui, draw, local),
        Section::Response => render_response(ui, draw),
        Section::Test => render_test(ui, draw),
    }
}

/// A card with a heading (and its glyph) around `body`.
fn render_titled<R>(
    ui: &mut Ui,
    draw: &Draw<'_>,
    name: &str,
    title_key: &str,
    icon: Option<Icon>,
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    let title = draw.i18n.tr(title_key);
    let spec = CardActionSpec {
        id: &wid(&["card", name]),
        title: &title,
        icon,
    };
    card_action(ui, draw.theme, &spec, |_slot| (), body).inner.1
}

/// A field with its visible label in a fixed column before it.
fn render_labelled<R>(ui: &mut Ui, draw: &Draw<'_>, label: &str, field: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.add_sized(
            [LABEL_W, 34.0],
            egui::Label::new(RichText::new(label).color(draw.theme.palette().text_secondary)).truncate(),
        );
        field(ui)
    })
    .inner
}

/// The patch that writes a text member, when the box changed.
fn text_action(changed: bool, member: &str, value: &str) -> Option<Action> {
    changed.then(|| Action::Patch(text_patch(member, value)))
}

/// The patch that writes the member a select picked, when it changed.
fn pick_action(changed: bool, picked: Option<usize>, known: &[&str], member: &str) -> Option<Action> {
    // Nothing changed: nothing to write
    if !changed {
        return None;
    }
    picked
        .and_then(|i| known.get(i))
        .map(|value| Action::Patch(text_patch(member, value)))
}

/// A plain text box over a member of the uploader; returns the patch when it was typed in.
fn render_text_member(
    ui: &mut Ui,
    draw: &Draw<'_>,
    parts: &[&str],
    label: &str,
    hint: &str,
    member: &str,
) -> Option<Action> {
    let mut value = text_of(draw.item, member);
    let changed = render_labelled(ui, draw, label, |ui| {
        text_field(
            ui,
            draw.theme,
            &TextFieldSpec {
                id: &wid(parts),
                label,
                hint,
                kind: TextKind::Single,
                invalid: false,
                enabled: true,
                width: field_width(ui.available_width(), 0.0, 0.0),
            },
            &mut value,
        )
        .changed()
    });
    text_action(changed, member, &value)
}

/// A text box with a variable menu over a member of the uploader; `extra` points are left for a button after it.
fn render_variable_member(
    ui: &mut Ui,
    draw: &Draw<'_>,
    parts: &[&str],
    label: &str,
    member: &str,
    vars: &[Var],
) -> Option<Action> {
    let current = text_of(draw.item, member);
    let edited = render_labelled(ui, draw, label, |ui| {
        render_variable_box(ui, draw, parts, label, vars, &current, 0.0)
    });
    edited.map(|value| Action::Patch(text_patch(member, &value)))
}

/// The variable field itself, `extra` points narrower than the row.
fn render_variable_box(
    ui: &mut Ui,
    draw: &Draw<'_>,
    parts: &[&str],
    label: &str,
    vars: &[Var],
    current: &str,
    extra: f32,
) -> Option<String> {
    let spec = VarSpec {
        parts,
        label,
        vars,
        multiline: false,
        width: field_width(ui.available_width(), 0.0, extra),
    };
    render_variable_field(ui, draw, &spec, current)
}

// ---- Overview ----

/// Name, capabilities and the endpoint summary.
fn render_overview(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    // Three cards: identity, capabilities, endpoint
    let mut actions = Vec::new();
    actions.extend(render_titled(
        ui,
        draw,
        "identity",
        "cu-identity",
        Some(Icon::IdCard),
        |ui| render_name(ui, draw),
    ));
    ui.add_space(GAP);
    actions.extend(render_titled(
        ui,
        draw,
        "capabilities",
        "cu-capabilities",
        Some(Icon::Layers),
        |ui| render_capabilities(ui, draw),
    ));
    ui.add_space(GAP);
    render_titled(ui, draw, "endpoint", "cu-endpoint", Some(Icon::Route), |ui| {
        render_endpoint_summary(ui, draw);
    });
    actions
}

/// The Name box.
fn render_name(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    render_text_member(
        ui,
        draw,
        &["name"],
        &draw.i18n.tr("cu-name"),
        &draw.i18n.tr("cu-name-placeholder"),
        "Name",
    )
}

/// The five capability check boxes.
fn render_capabilities(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    let current = draw.summary.map(|s| s.destinations.clone()).unwrap_or_default();
    flags()
        .into_iter()
        .filter_map(|flag| render_flag(ui, draw, &current, flag))
        .collect()
}

/// One capability check box; returns the patch when it was ticked or cleared.
fn render_flag(
    ui: &mut Ui,
    draw: &Draw<'_>,
    current: &[DestinationFlag],
    flag: DestinationFlag,
) -> Option<Action> {
    let before = current.contains(&flag);
    let mut on = before;
    toggle(
        ui,
        draw.theme,
        &wid(&["flag", flag.name()]),
        &draw.i18n.tr(flag_key(flag)),
        &mut on,
        ToggleKind::Checkbox,
        true,
    );
    flag_action(current, flag, before, on)
}

/// The patch that ticks or clears a capability, when its box changed.
fn flag_action(current: &[DestinationFlag], flag: DestinationFlag, before: bool, on: bool) -> Option<Action> {
    (on != before).then(|| Action::Patch(flags_patch(current, flag, on)))
}

/// "METHOD url" of the uploader.
fn render_endpoint_summary(ui: &mut Ui, draw: &Draw<'_>) {
    // The method and URL as the library holds them, on one monospace line
    let text = format!(
        "{} {}",
        text_of(draw.item, "RequestMethod"),
        text_of(draw.item, "RequestURL")
    );
    ui.horizontal(|ui| {
        ui.add(Icon::Route.image(16.0).tint(draw.theme.accent.start));
        let line = ui.label(RichText::new(text).monospace());
        a11y::annotate(ui.ctx(), &line, &wid(&["endpoint", "summary"]));
    });
}

// ---- Request ----

/// Method, request URL, parameters and headers.
fn render_request(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    // The endpoint card, then the card of the two dictionaries
    let mut actions = Vec::new();
    actions.extend(render_titled(
        ui,
        draw,
        "request",
        "cu-endpoint",
        Some(Icon::Send),
        |ui| render_request_endpoint(ui, draw),
    ));
    ui.add_space(GAP);
    actions.extend(card(ui, draw.theme, |ui| render_request_dicts(ui, draw, local)).inner);
    actions
}

/// The Method select and the Request URL.
fn render_request_endpoint(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    let mut actions = Vec::new();
    actions.extend(render_method(ui, draw));
    actions.extend(render_variable_member(
        ui,
        draw,
        &["request", "url"],
        &draw.i18n.tr("cu-request-url"),
        "RequestURL",
        &INPUT_VARIABLES,
    ));
    actions
}

/// The Method select (POST while the member is empty).
fn render_method(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    // The select shows the stored method, POST while there is none
    let current = text_or(draw.item, "RequestMethod", "POST");
    let mut picked = position_of(&METHODS, &current);
    let options: Vec<SelectOption<'_>> = METHODS
        .iter()
        .map(|m| SelectOption {
            label: m,
            enabled: true,
        })
        .collect();
    let label = draw.i18n.tr("cu-method");
    let changed = render_labelled(ui, draw, &label, |ui| {
        select(
            ui,
            draw.theme,
            &SelectSpec {
                id: &wid(&["method"]),
                label: &label,
                options: &options,
                placeholder: "",
                enabled: true,
                width: 140.0,
            },
            &mut picked,
        )
        .changed()
    });
    pick_action(changed, picked, &METHODS, "RequestMethod")
}

/// The Parameters and Headers editors.
fn render_request_dicts(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    // Parameters, then Headers
    let mut actions = Vec::new();
    actions.extend(render_dict(ui, draw, local, &PARAMETERS));
    ui.add_space(GAP);
    actions.extend(render_dict(ui, draw, local, &HEADERS));
    actions
}

/// One key-value editor over its state in the window.
fn render_dict(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local, spec: &KvSpec) -> Option<Action> {
    render_kv(ui, draw, spec, local.kv.entry(spec.name).or_default())
}

// ---- Body ----

/// Body type and the editors of that type.
fn render_body(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    // The body type card, then the editors that belong to the type
    let mut actions = Vec::new();
    let body = text_or(draw.item, "Body", "None");
    actions.extend(render_titled(
        ui,
        draw,
        "body",
        "cu-body",
        Some(Icon::Braces),
        |ui| render_body_type(ui, draw, &body),
    ));
    ui.add_space(GAP);
    actions.extend(render_body_editors(ui, draw, local, &body));
    actions
}

/// The Body type select.
fn render_body_type(ui: &mut Ui, draw: &Draw<'_>, body: &str) -> Option<Action> {
    // The labels are translated; the names written are the schema names
    let names: Vec<&str> = BODIES.iter().map(|(name, _)| *name).collect();
    let labels: Vec<String> = BODIES.iter().map(|(_, key)| draw.i18n.tr(key)).collect();
    let options: Vec<SelectOption<'_>> = labels
        .iter()
        .map(|label| SelectOption { label, enabled: true })
        .collect();
    let mut picked = position_of(&names, body);
    let label = draw.i18n.tr("cu-body-type");
    let changed = render_labelled(ui, draw, &label, |ui| {
        select(
            ui,
            draw.theme,
            &SelectSpec {
                id: &wid(&["body", "type"]),
                label: &label,
                options: &options,
                placeholder: "",
                enabled: true,
                width: 380.0,
            },
            &mut picked,
        )
        .changed()
    });
    pick_action(changed, picked, &names, "Body")
}

/// The editors of the body type (Original: IsArgumentsBody / IsMultipartBody / IsDataBody / HasNoBodyEditor).
fn render_body_editors(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local, body: &str) -> Vec<Action> {
    // One editor per kind of body
    match body {
        "MultipartFormData" => render_multipart(ui, draw, local),
        "FormURLEncoded" => render_arguments(ui, draw, local),
        "JSON" => render_data(ui, draw, true),
        "XML" => render_data(ui, draw, false),
        _ => render_no_body(ui, draw),
    }
}

/// The Arguments editor in its card.
fn render_arguments(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    card(ui, draw.theme, |ui| render_dict(ui, draw, local, &ARGUMENTS))
        .inner
        .into_iter()
        .collect()
}

/// The Arguments editor and the name of the file's form field.
fn render_multipart(ui: &mut Ui, draw: &Draw<'_>, local: &mut Local) -> Vec<Action> {
    // The arguments, then the card of the file field
    let mut actions = render_arguments(ui, draw, local);
    ui.add_space(GAP);
    actions.extend(render_titled(
        ui,
        draw,
        "uploaded-file",
        "cu-uploaded-file",
        None,
        |ui| render_file_form_name(ui, draw),
    ));
    actions
}

/// The File form name box with its hint under it.
fn render_file_form_name(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    let action = render_text_member(
        ui,
        draw,
        &["file", "form", "name"],
        &draw.i18n.tr("cu-file-form-name"),
        "",
        "FileFormName",
    );
    let hint = ui.label(
        RichText::new(draw.i18n.tr("cu-file-form-name-hint"))
            .size(12.0)
            .color(draw.theme.palette().text_secondary),
    );
    a11y::annotate(ui.ctx(), &hint, &wid(&["file", "form", "name", "hint"]));
    action
}

/// The Request data editor with Beautify (and Minify for JSON).
fn render_data(ui: &mut Ui, draw: &Draw<'_>, json: bool) -> Vec<Action> {
    render_titled(ui, draw, "data", "cu-request-data", Some(Icon::Braces), |ui| {
        let mut actions = render_data_buttons(ui, draw, json);
        actions.extend(render_data_box(ui, draw));
        actions
    })
}

/// Beautify, and Minify where the body is JSON.
fn render_data_buttons(ui: &mut Ui, draw: &Draw<'_>, json: bool) -> Vec<Action> {
    ui.horizontal(|ui| {
        let mut actions = Vec::new();
        actions.extend(render_reformat(
            ui,
            draw,
            "beautify",
            "cu-beautify",
            Reformat::Beautify,
        ));
        // Minify exists for JSON only
        if json {
            actions.extend(render_reformat(ui, draw, "minify", "cu-minify", Reformat::Minify));
        }
        actions
    })
    .inner
}

/// One reformat button.
fn render_reformat(ui: &mut Ui, draw: &Draw<'_>, name: &str, label: &str, mode: Reformat) -> Option<Action> {
    let pressed = button(
        ui,
        draw.theme,
        &wid(&[name]),
        &draw.i18n.tr(label),
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked();
    pressed.then_some(Action::Reformat(mode))
}

/// The editor of the request data, with the input variables in its menu.
fn render_data_box(ui: &mut Ui, draw: &Draw<'_>) -> Option<Action> {
    let current = text_of(draw.item, "Data");
    let label = draw.i18n.tr("cu-request-data");
    let spec = VarSpec {
        parts: &["data"],
        label: &label,
        vars: &INPUT_VARIABLES,
        multiline: true,
        width: ui.available_width(),
    };
    render_variable_field(ui, draw, &spec, &current).map(|value| Action::Patch(text_patch("Data", &value)))
}

/// "This body type has no additional fields."
fn render_no_body(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    empty_block(
        ui,
        draw.theme,
        &wid(&["no", "body", "fields"]),
        Icon::CodeXml,
        &draw.i18n.tr("cu-no-body-fields"),
        "",
    );
    Vec::new()
}

// ---- Response ----

/// Result URL, thumbnail URL, deletion URL and error message.
fn render_response(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    // The four members of the response side, each with the response variables in its menu
    render_titled(ui, draw, "response", "cu-response", Some(Icon::Reply), |ui| {
        let mut actions = render_result_url(ui, draw);
        actions.extend(render_response_member(
            ui,
            draw,
            &["thumbnail", "url"],
            "cu-thumbnail-url",
            "ThumbnailURL",
        ));
        actions.extend(render_response_member(
            ui,
            draw,
            &["deletion", "url"],
            "cu-deletion-url",
            "DeletionURL",
        ));
        actions.extend(render_response_member(
            ui,
            draw,
            &["error", "message"],
            "cu-error-message",
            "ErrorMessage",
        ));
        actions
    })
}

/// A member of the response side, with the response variables in its menu.
fn render_response_member(
    ui: &mut Ui,
    draw: &Draw<'_>,
    parts: &[&str],
    label_key: &str,
    member: &str,
) -> Option<Action> {
    render_variable_member(
        ui,
        draw,
        parts,
        &draw.i18n.tr(label_key),
        member,
        &RESPONSE_VARIABLES,
    )
}

/// The Result URL with the Test URL syntax button after it.
fn render_result_url(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    // The Result URL has the Test URL syntax button after it
    let label = draw.i18n.tr("cu-result-url");
    let current = text_of(draw.item, "URL");
    let (edited, open) = render_labelled(ui, draw, &label, |ui| {
        let edited = render_variable_box(
            ui,
            draw,
            &["result", "url"],
            &label,
            &RESPONSE_VARIABLES,
            &current,
            SYNTAX_BUTTON_W,
        );
        (edited, render_syntax_button(ui, draw))
    });
    let mut actions = Vec::new();
    actions.extend(edited.map(|value| Action::Patch(text_patch("URL", &value))));
    actions.extend(open.then_some(Action::SyntaxOpen));
    actions
}

/// "Test URL syntax..."
fn render_syntax_button(ui: &mut Ui, draw: &Draw<'_>) -> bool {
    button(
        ui,
        draw.theme,
        &wid(&["test", "syntax"]),
        &draw.i18n.tr("cu-test-syntax"),
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
}

// ---- Test ----

/// The active uploader of each type, with its Test button; nothing can be pressed while a test runs.
fn render_test(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    render_titled(
        ui,
        draw,
        "active",
        "cu-active-per-type",
        Some(Icon::FlaskConical),
        |ui| {
            ui.add_enabled_ui(!draw.testing, |ui| render_test_rows(ui, draw))
                .inner
        },
    )
}

/// One row per destination type.
fn render_test_rows(ui: &mut Ui, draw: &Draw<'_>) -> Vec<Action> {
    flags()
        .into_iter()
        .flat_map(|flag| render_test_row(ui, draw, flag))
        .collect()
}

/// Glyph, label, select and Test button of one destination type.
fn render_test_row(ui: &mut Ui, draw: &Draw<'_>, flag: DestinationFlag) -> Vec<Action> {
    // Glyph and label, the select of the active uploader, then the Test button
    ui.horizontal(|ui| {
        ui.add(flag_icon(flag).image(16.0).tint(draw.theme.accent.start));
        ui.add_sized([150.0, 30.0], egui::Label::new(draw.i18n.tr(flag_key(flag))));
        let picked = render_test_select(ui, draw, flag);
        let run = render_test_button(ui, draw, flag);
        picked.into_iter().chain(run).collect()
    })
    .inner
}

/// The select that makes an uploader the active one of the type.
fn render_test_select(ui: &mut Ui, draw: &Draw<'_>, flag: DestinationFlag) -> Option<Action> {
    // Every uploader of the library is an option; the active one of the type is selected
    let titles = titles_of(draw.library);
    let options: Vec<SelectOption<'_>> = titles
        .iter()
        .map(|title| SelectOption {
            label: title,
            enabled: true,
        })
        .collect();
    let mut picked = active_of(draw.library, flag);
    let label = draw.i18n.tr(flag_key(flag));
    let changed = select(
        ui,
        draw.theme,
        &SelectSpec {
            id: &wid(&["test", "select", flag.name()]),
            label: &label,
            options: &options,
            placeholder: "",
            enabled: !titles.is_empty(),
            width: 240.0,
        },
        &mut picked,
    )
    .changed();
    kind_action(changed, flag, picked)
}

/// The action that makes the picked uploader the active one, when the select changed.
fn kind_action(changed: bool, flag: DestinationFlag, picked: Option<usize>) -> Option<Action> {
    // Nothing changed: nothing to write
    if !changed {
        return None;
    }
    picked.map(|index| Action::SelectKind(flag, index))
}

/// The Test button of a type.
fn render_test_button(ui: &mut Ui, draw: &Draw<'_>, flag: DestinationFlag) -> Option<Action> {
    let pressed = button(
        ui,
        draw.theme,
        &wid(&["test", flag.name()]),
        &draw.i18n.tr("cu-test"),
        ButtonVariant::Default,
        false,
        can_test(draw.testing, draw.library),
    )
    .clicked();
    pressed.then_some(Action::Test(flag))
}
