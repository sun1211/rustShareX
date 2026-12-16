//! The Image effects panel as plain data and what its actions do: the operations list with its dialogs and the effect
//! browser with its parameter dialog (Ported from `$TS packages/ui-dom/src/editor/{operations,effects}/*.tsx`).
//! Nothing here draws; `panels_render` turns a [`PanelsView`] into widgets (convention §8).

use std::time::Instant;

use sx_editor_core::{BrowserGroupId, EditorCore};
use sx_effects::{EffectCategory, browser_label, effect_catalog, number_value};
use sx_raster::RgbaImage;
use sx_sharex_json::Value;

use super::bars::ChromeUi;
use crate::composite::Composite;
use crate::effects_browser::{
    Choice, EffectsBrowser, ParamRow, color_value, context_entries, parameter_rows,
};
use crate::operations::{Draft, OperationRow, operations_view};
use crate::state::EditorState;

/// One effect of a group.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemView {
    /// Effect id.
    pub id: String,
    /// The name of the effect's glyph (the catalog's icon key).
    pub icon: String,
    /// The text of the item (an effect with a panel ends with an ellipsis).
    pub label: String,
    /// Tooltip.
    pub description: String,
    /// Needs a picture.
    pub enabled: bool,
    /// The context menu as `(entry id, label)`.
    pub menu: Vec<(&'static str, String)>,
}

/// One header of the browser with its items.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupView {
    /// The group, for the actions.
    pub group: BrowserGroupId,
    /// Id part of the test ids (`recent`, `adjustments`, ...).
    pub key: &'static str,
    /// The header text.
    pub title: &'static str,
    /// The hint under the header.
    pub hint: Option<&'static str>,
    /// The effects.
    pub items: Vec<ItemView>,
}

/// The open effect parameter dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct FxDialogView {
    /// Shown name.
    pub name: String,
    /// The glyph of the effect (`effect.iconKey`), drawn on the small tile.
    pub icon: String,
    /// What the effect does (`effect.description`), the muted line under the name.
    pub description: String,
    /// One row per parameter.
    pub rows: Vec<ParamRow>,
}

/// What the panel and its dialogs draw.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelsView {
    /// The side panel is shown (the toolbar's Image effects toggle).
    pub open: bool,
    /// The operations, in order (the browser lists them; no separate panel draws them).
    pub ops: Vec<OperationRow>,
    /// The open operation dialog.
    pub op_dialog: Option<Draft>,
    /// The search box text.
    pub query: String,
    /// The search box placeholder.
    pub placeholder: String,
    /// The browser's groups.
    pub groups: Vec<GroupView>,
    /// The open effect parameter dialog.
    pub fx_dialog: Option<FxDialogView>,
    /// The last notice.
    pub notice: Option<String>,
    /// The Background panel.
    pub background: Option<super::background::BackgroundView>,
}

/// A parameter value a row reports.
#[derive(Debug, Clone, PartialEq)]
pub enum ParamValue {
    /// A slider or number.
    Number(f64),
    /// A switch.
    Bool(bool),
    /// A text, or the stored member of a choice.
    Text(String),
    /// A colour as hex text.
    Hex(String),
}

/// What a user did on the panels.
#[derive(Debug, Clone, PartialEq)]
pub enum PanelAction {
    /// An operation button.
    Start(crate::operations::OperationId),
    /// The width of Resize image changed.
    ResizeWidth(u32),
    /// The height of Resize image changed.
    ResizeHeight(u32),
    /// Another dialog's fields changed: the whole draft.
    SetDraft(Draft),
    /// The operation dialog's Apply.
    OpApply,
    /// The operation dialog's Cancel.
    OpCancel,
    /// The search text changed.
    Query(String),
    /// An effect item was clicked.
    Choose(String),
    /// "Add to / Remove from Favorites" of an item.
    MenuFavorite(String, BrowserGroupId),
    /// "Remove from Recent" of an item.
    MenuRemoveRecent(String, BrowserGroupId),
    /// A parameter of the effect dialog changed.
    Param(String, ParamValue),
    /// The effect dialog's Apply.
    FxApply,
    /// The effect dialog's Cancel.
    FxCancel,
}

/// Id part and header of a group.
const fn group_names(group: BrowserGroupId) -> (&'static str, &'static str) {
    // One pair per group
    match group {
        BrowserGroupId::Recent => ("recent", "Recent"),
        BrowserGroupId::Favorites => ("favorites", "Favorites"),
        BrowserGroupId::Category(EffectCategory::Adjustments) => ("adjustments", "Adjustments"),
        BrowserGroupId::Category(EffectCategory::Manipulations) => ("manipulations", "Manipulations"),
        BrowserGroupId::Category(EffectCategory::Drawings) => ("drawings", "Drawings"),
        BrowserGroupId::Category(EffectCategory::Filters) => ("filters", "Filters"),
    }
}

/// The hint under a group's header.
const fn group_hint(group: BrowserGroupId) -> Option<&'static str> {
    // Only Recent and Favorites explain their context menu
    match group {
        BrowserGroupId::Recent => Some(EffectsBrowser::RECENT_HINT),
        BrowserGroupId::Favorites => Some(EffectsBrowser::FAVORITES_HINT),
        BrowserGroupId::Category(_) => None,
    }
}

/// The groups of the browser for the editor's lists.
fn group_views(core: &EditorCore, fx: &EffectsBrowser) -> Vec<GroupView> {
    // Items are enabled only with a picture; menus depend on the favourites
    let enabled = fx.items_enabled(core);
    let favorites = &core.tool_options().favorite_effects;
    fx.groups(core)
        .into_iter()
        .map(|g| {
            let (key, title) = group_names(g.id);
            GroupView {
                group: g.id,
                key,
                title,
                hint: group_hint(g.id),
                items: g
                    .effects
                    .iter()
                    .map(|e| ItemView {
                        id: e.id.clone(),
                        icon: item_icon(&e.id),
                        label: item_label(&e.id, &e.name),
                        description: e.description.clone(),
                        enabled,
                        menu: context_entries(favorites, &e.id, g.id),
                    })
                    .collect(),
            }
        })
        .collect()
}

/// The catalog's icon key of an item's effect; empty (no glyph) for an unknown effect.
fn item_icon(id: &str) -> String {
    effect_catalog()
        .get(id)
        .map_or_else(String::new, |effect| effect.icon_key().to_owned())
}

/// The text of an item: the name, with an ellipsis for effects that open a panel.
fn item_label(id: &str, name: &str) -> String {
    // An unknown effect keeps its plain name
    effect_catalog().get(id).map_or_else(
        || name.to_owned(),
        |effect| browser_label(name, effect.execution_mode()),
    )
}

/// The panel's view of a state; `None` when nothing of it is on screen.
#[must_use]
pub fn build_panels(state: &EditorState, ui: &ChromeUi) -> Option<PanelsView> {
    let dialogs = ui.ops.dialog().is_some() || ui.fx.dialog().is_some();
    // Nothing open and nothing to tell: nothing to draw
    if !ui.effects_open && !ui.background_open && !dialogs && ui.notice.is_none() {
        return None;
    }
    Some(PanelsView {
        open: ui.effects_open,
        ops: operations_view(state.core.source_image().is_some()),
        op_dialog: ui.ops.dialog().cloned(),
        query: ui.fx.query.clone(),
        placeholder: ui.fx.placeholder(),
        groups: group_views(&state.core, &ui.fx),
        fx_dialog: fx_dialog_view(&ui.fx),
        notice: ui.notice.clone(),
        background: super::background::build_background(state, ui),
    })
}

/// The effect parameter dialog's rows, from the schema and the current values.
fn fx_dialog_view(fx: &EffectsBrowser) -> Option<FxDialogView> {
    let dialog = fx.dialog()?;
    let effect = effect_catalog().get(&dialog.effect_id)?;
    Some(FxDialogView {
        name: dialog.name.clone(),
        // The catalog names the glyph by its icon key
        icon: effect.icon_key().to_owned(),
        description: effect.description().to_owned(),
        rows: parameter_rows(effect.parameters(), &dialog.values),
    })
}

/// The composed picture (annotations drawn in) for Flatten.
fn composed(composite: &Composite) -> Option<RgbaImage> {
    composite.image()
}

/// The value a row reports for the effect values.
fn value_of(value: ParamValue) -> Option<Value> {
    // One conversion per kind of control; a colour that does not parse is dropped
    match value {
        ParamValue::Number(n) => Some(number_value(n)),
        ParamValue::Bool(b) => Some(Value::Bool(b)),
        ParamValue::Text(t) => Some(Value::String(t)),
        ParamValue::Hex(h) => color_value(&h),
    }
}

/// Carries out a panel action; a finished operation or effect raises its notice.
pub fn apply_panel_action(state: &mut EditorState, ui: &mut ChromeUi, action: PanelAction) {
    // One effect per action
    match action {
        PanelAction::Start(id) => start_operation(state, ui, id),
        PanelAction::ResizeWidth(width) => {
            // Only the Resize image dialog links its sides
            if let Some(Draft::ResizeImage(draft)) = ui.ops.dialog_mut() {
                draft.set_width(width);
            }
        }
        PanelAction::ResizeHeight(height) => {
            // Only the Resize image dialog links its sides
            if let Some(Draft::ResizeImage(draft)) = ui.ops.dialog_mut() {
                draft.set_height(height);
            }
        }
        PanelAction::SetDraft(draft) => {
            // The dialog stays the same kind; the fields are replaced
            if let Some(open) = ui.ops.dialog_mut() {
                *open = draft;
            }
        }
        PanelAction::OpApply => {
            state.sync();
            let notice = ui.ops.apply(&mut state.core, &|| composed(&state.composite));
            finish(state, ui, notice);
        }
        PanelAction::OpCancel => ui.ops.cancel(),
        PanelAction::Query(text) => ui.fx.query = text,
        PanelAction::Choose(id) => choose_effect(state, ui, &id),
        PanelAction::MenuFavorite(id, group) => {
            ui.fx.open_menu(&id, group);
            ui.fx.menu_favorite(&mut state.core);
        }
        PanelAction::MenuRemoveRecent(id, group) => {
            ui.fx.open_menu(&id, group);
            ui.fx.menu_remove_recent(&mut state.core);
        }
        PanelAction::Param(key, value) => {
            // A value that cannot be stored changes nothing
            if let Some(value) = value_of(value) {
                ui.fx.set_param(&key, value, Instant::now());
            }
        }
        PanelAction::FxApply => {
            let notice = ui.fx.apply(&mut state.core);
            finish(state, ui, notice);
        }
        PanelAction::FxCancel => ui.fx.cancel(),
    }
}

/// An operation button or an operation chosen in the browser.
fn start_operation(state: &mut EditorState, ui: &mut ChromeUi, id: crate::operations::OperationId) {
    state.sync();
    let notice = ui.ops.start(&mut state.core, id, &|| composed(&state.composite));
    finish(state, ui, notice);
}

/// An item of the browser was clicked.
fn choose_effect(state: &mut EditorState, ui: &mut ChromeUi, id: &str) {
    // Each outcome of the choice has its own follow-up
    match ui.fx.choose(&mut state.core, id) {
        Choice::Operation(op) => start_operation(state, ui, op),
        Choice::Applied(notice) => finish(state, ui, Some(notice)),
        Choice::CropTool | Choice::Dialog | Choice::Ignored => {}
    }
}

/// A run that changed the picture marks the document changed and raises its notice.
fn finish(state: &mut EditorState, ui: &mut ChromeUi, notice: Option<String>) {
    // No notice means nothing changed
    if let Some(text) = notice {
        state.session.on_changed();
        ui.notice = Some(text);
    }
}

/// Keeps the preview moving: requests it after the pause and takes in a finished one.
pub fn tick_preview(state: &EditorState, ui: &mut ChromeUi, now: Instant) {
    ui.fx.tick(&state.core, now);
}
