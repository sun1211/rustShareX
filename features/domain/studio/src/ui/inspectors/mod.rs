//! The inspectors (S-STU-13 to S-STU-17): the controls of the picked tool, or those of the selected block.
//!
//! Original: none (deviation X19, plan v8 U-34).

mod background;
mod blocks;
mod captions;
mod settings;
mod speech;

use super::crop::CropState;
use super::{Look, StudioCmd};
use crate::controls::{Control, ControlKind, get_controls, get_patch};
use crate::edit::EditOp;
use crate::{StudioState, Tool};
use egui::{Color32, Ui};
use serde_json::{Map, Value, json};
use std::sync::Arc;
use sx_studio_model::Project;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, SPACE_4, SPACE_12};
use sx_ui_kit::widgets::logic::{format_hex_color, parse_hex_color};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, ColorInputSpec, SelectOption, SelectSpec, SliderSpec, button_wide,
    classic_scroll_area, color_input, field, panel_head, select, slider_row, switch_row,
};

/// What the inspectors keep between frames.
#[derive(Debug, Default)]
pub struct InspectorState {
    /// The advanced controls are shown.
    pub advanced: bool,
    /// The values of the project below, as they are stored.
    values: Value,
    of: Option<Arc<Project>>,
    /// The text field that is being written in, and its text.
    typing: Option<(String, String)>,
    /// The name for the look that is about to be saved.
    look_name: String,
    /// The crop editor.
    pub crop: CropState,
}

impl InspectorState {
    /// The text of a field: what is being written there, or else what is stored.
    fn text_of(&self, id: &str, stored: &str) -> String {
        let typing = self.typing.as_ref().filter(|(field, _)| field == id);
        typing.map_or_else(|| stored.to_owned(), |(_, text)| text.clone())
    }

    /// Follows a text field. Answers whether this change goes on with the one before.
    fn keep_text(&mut self, id: &str, response: &egui::Response, text: &str) -> bool {
        let goes_on = self.typing.as_ref().is_some_and(|(field, _)| field == id);
        // A field that was left shows the stored text again
        if response.has_focus() && (goes_on || response.changed()) {
            self.typing = Some((id.to_owned(), text.to_owned()));
        } else if goes_on {
            self.typing = None;
        }
        goes_on
    }

    /// The stored values of the open project; they are read again only after a change.
    fn follow(&mut self, project: &Arc<Project>) {
        // The same project as in the last frame
        if self.of.as_ref().is_some_and(|known| Arc::ptr_eq(known, project)) {
            return;
        }
        self.values = serde_json::to_value(&project.editor).unwrap_or_default();
        self.of = Some(Arc::clone(project));
    }
}

/// The command of an operation; `joined` makes it one step of the history with the one before.
fn edit(op: &EditOp, joined: bool) -> StudioCmd {
    let mut params = serde_json::to_value(op).unwrap_or_default();
    // Every operation is an object
    if let Some(map) = params.as_object_mut() {
        map.insert("joined".to_owned(), json!(joined));
    }
    StudioCmd::new("studio.edit", params)
}

/// The change of some values of the look.
fn set_look(values: Map<String, Value>, joined: bool) -> StudioCmd {
    edit(&EditOp::SetLook { values }, joined)
}

/// Whether the pointer is in the middle of a drag, so that all its changes are one step.
fn is_dragging(ui: &Ui) -> bool {
    ui.input(|input| input.pointer.primary_down() && !input.pointer.primary_pressed())
}

/// A slider under its name.
fn render_slider(ui: &mut Ui, look: &Look<'_>, control: &Control, value: &Value) -> Option<Value> {
    // Only sliders come here
    let ControlKind::Slider(min, max, step, suffix) = control.kind else {
        return None;
    };
    let label = look.i18n.tr(control.text);
    let mut number = value.as_f64().unwrap_or(min);
    field(ui, look.theme, &label, None, |ui| {
        let spec = SliderSpec {
            id: control.id,
            label: &label,
            min,
            max,
            step,
            suffix,
            show_value: true,
            enabled: true,
            width: ui.available_width(),
        };
        slider_row(ui, look.theme, &spec, &mut number).changed()
    })
    .then(|| get_number(number))
}

/// A number as it is stored: a whole one without a fraction, because some values are only counted.
fn get_number(number: f64) -> Value {
    let whole = number as i64;
    // Both kinds read the same where a fraction is allowed
    if whole as f64 == number {
        json!(whole)
    } else {
        json!(number)
    }
}

/// A switch beside its name.
fn render_switch(ui: &mut Ui, look: &Look<'_>, control: &Control, value: &Value) -> Option<Value> {
    let mut on = value.as_bool().unwrap_or(false);
    let label = look.i18n.tr(control.text);
    switch_row(ui, look.theme, control.id, &label, &mut on, true)
        .clicked()
        .then(|| json!(on))
}

/// A list of names; answers the chosen one.
fn render_names(
    ui: &mut Ui,
    look: &Look<'_>,
    id: &str,
    label: &str,
    names: &[String],
    now: Option<usize>,
) -> Option<usize> {
    let mut picked = now;
    let options: Vec<SelectOption<'_>> = names
        .iter()
        .map(|name| SelectOption {
            label: name,
            enabled: true,
        })
        .collect();
    field(ui, look.theme, label, None, |ui| {
        let spec = SelectSpec {
            id,
            label,
            options: &options,
            placeholder: "",
            enabled: true,
            width: ui.available_width(),
        };
        select(ui, look.theme, &spec, &mut picked)
    });
    // The old choice is no change
    picked.filter(|_| picked != now)
}

/// One of some names.
fn render_choice(ui: &mut Ui, look: &Look<'_>, control: &Control, value: &Value) -> Option<Value> {
    // Only choices come here
    let ControlKind::Choice(choices) = control.kind else {
        return None;
    };
    let names: Vec<String> = choices.iter().map(|(_, text)| look.i18n.tr(text)).collect();
    let now = choices.iter().position(|(name, _)| value == name);
    let label = look.i18n.tr(control.text);
    let picked = render_names(ui, look, control.id, &label, &names, now)?;
    choices.get(picked).map(|(name, _)| json!(name))
}

/// A colour under its name.
fn render_color(ui: &mut Ui, look: &Look<'_>, control: &Control, value: &Value) -> Option<Value> {
    let mut color = parse_hex_color(value.as_str().unwrap_or_default()).unwrap_or(Color32::TRANSPARENT);
    let label = look.i18n.tr(control.text);
    // A text that is no colour shows as none
    let spec = ColorInputSpec {
        id: control.id,
        label: &label,
        enabled: true,
    };
    field(ui, look.theme, &label, None, |ui| {
        color_input(ui, look.theme, &spec, &mut color).changed()
    })
    .then(|| json!(format_hex_color(color)))
}

/// Draws the controls of a table that are there; answers the changed value with its place.
fn render_controls(
    ui: &mut Ui,
    look: &Look<'_>,
    controls: &[Control],
    values: &Value,
    advanced: bool,
) -> Option<Map<String, Value>> {
    let mut changed = None;
    // One after the other
    for control in controls
        .iter()
        .filter(|control| control.is_shown(values, advanced))
    {
        let value = control.value(values).unwrap_or(&Value::Null);
        // One helper per kind
        let new = match control.kind {
            ControlKind::Slider(..) => render_slider(ui, look, control, value),
            ControlKind::Switch => render_switch(ui, look, control, value),
            ControlKind::Choice(_) => render_choice(ui, look, control, value),
            ControlKind::Color => render_color(ui, look, control, value),
        };
        changed = new.map(|new| get_patch(control.path, new)).or(changed);
    }
    changed
}

/// A button with a name the user gave.
fn render_named(ui: &mut Ui, look: &Look<'_>, id: &str, name: &str) -> bool {
    render_wide(ui, look, (id, name), None, ButtonVariant::Default)
}

/// A button of the inspector.
fn render_action(
    ui: &mut Ui,
    look: &Look<'_>,
    id: &str,
    text: &str,
    icon: Icon,
    variant: ButtonVariant,
) -> bool {
    render_wide(ui, look, (id, &look.i18n.tr(text)), Some(icon), variant)
}

/// A button as wide as the inspector.
fn render_wide(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, label): (&str, &str),
    icon: Option<Icon>,
    variant: ButtonVariant,
) -> bool {
    let spec = ButtonSpec {
        id,
        label,
        icon,
        hint: None,
        variant,
        active: false,
        enabled: true,
        height: H_MD,
    };
    let width = ui.available_width();
    button_wide(ui, look.theme, &spec, width).clicked()
}

/// The controls of a tool.
fn render_tool(
    ui: &mut Ui,
    look: &Look<'_>,
    (state, project): (&StudioState, &Project),
    inspector: &mut InspectorState,
    out: &mut Vec<StudioCmd>,
) {
    // What a tool has besides its table comes first
    match state.tool {
        Tool::Scene => background::render_canvas(ui, look, &project.editor, inspector, out),
        Tool::Settings => settings::render_presets(ui, look, state, inspector, out),
        Tool::Webcam => settings::render_footage(ui, look, &project.editor, out),
        Tool::Captions => captions::render_captions(ui, look, (state, &project.editor), inspector, out),
        Tool::Cursor => {}
    }
    let controls = get_controls(state.tool);
    let joined = is_dragging(ui);
    let changed = render_controls(ui, look, controls, &inspector.values, inspector.advanced);
    out.extend(changed.map(|values| set_look(values, joined)));
    let has_advanced = controls.iter().any(|control| control.advanced);
    // Some tables have nothing to hide
    if has_advanced {
        render_more(ui, look, inspector);
    }
}

/// The switch between the basic and all controls.
fn render_more(ui: &mut Ui, look: &Look<'_>, inspector: &mut InspectorState) {
    ui.add_space(SPACE_4);
    let label = look.i18n.tr("studio-advanced");
    switch_row(
        ui,
        look.theme,
        "s-stu-advanced",
        &label,
        &mut inspector.advanced,
        true,
    );
}

/// The inspector of the selected block, or else of the picked tool.
pub fn render_inspector(
    ui: &mut Ui,
    look: &Look<'_>,
    (state, project, tracks): (&StudioState, &Arc<Project>, &[String]),
    inspector: &mut InspectorState,
    out: &mut Vec<StudioCmd>,
) {
    inspector.follow(project);
    let block = blocks::get_block(&project.editor, &state.selection);
    let title = block
        .as_ref()
        .map_or(get_title(state.tool), blocks::Chosen::title);
    panel_head(ui, look.theme, "s-stu-inspector", &look.i18n.tr(title), |_| ());
    let height = ui.available_height();
    classic_scroll_area(ui, look.theme, height, |ui| {
        ui.spacing_mut().item_spacing.y = SPACE_12;
        // The selection goes before the tool
        match &block {
            Some(block) => blocks::render_block(ui, look, block, (project, tracks), inspector, out),
            None => render_tool(ui, look, (state, project), inspector, out),
        }
    });
}

/// The key of a tool's name.
fn get_title(tool: Tool) -> &'static str {
    // As on the rail
    match tool {
        Tool::Scene => "studio-tool-scene",
        Tool::Cursor => "studio-tool-cursor",
        Tool::Webcam => "studio-tool-webcam",
        Tool::Captions => "studio-tool-captions",
        Tool::Settings => "studio-tool-settings",
    }
}
