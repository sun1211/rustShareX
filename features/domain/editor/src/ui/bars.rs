//! The bars, pickers and dialogs of the editor screen as plain data, and what each action does to the state.
//!
//! Ported from `$TS packages/ui-dom/src/editor/{toolbar,options,pickers}/*.tsx`. Nothing here draws; `bars_render`
//! turns a [`BarsView`] into widgets with one `render_*` call per branch (convention §8).

use crate::colors::{PALETTE, parse_hex, with_opacity};
use crate::customization::Draft;
use crate::emoji::{Emoji, emoji_summary, emoji_text, groups, search_emoji};
use crate::insert_image::{InsertPlacement, incoming_size_text, place_incoming_image};
use crate::keys::KeyEvent;
use crate::option_bar::{Control, OptionValue, apply_option, apply_shadow, option_controls};
use crate::state::EditorState;
use crate::toolbar::{
    BarKind, BottomBarView, FileCommand, ToolbarAction, ToolbarEntry, bottom_bar, file_command,
    file_menu_entries, toolbar_entries,
};
use sx_editor_core::{EditorTool, create_toolbar_from_options};
use sx_kernel::i18n::I18n;
use sx_raster::RgbaImage;

/// How many emoji cells one frame draws (the full list is searched, the grid shows the first part).
pub const EMOJI_CELLS: usize = 160;

/// The emoji picker's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmojiDialog {
    /// The search text.
    pub query: String,
    /// The selected group (`All` for every group).
    pub group: String,
}

/// What the bars keep between frames (not part of the document).
#[derive(Default)]
pub struct ChromeUi {
    /// The Background panel is open (its content is the Background panel card).
    pub background_open: bool,
    /// The Image effects panel is open (its content is the effects browser card).
    pub effects_open: bool,
    /// The emoji picker, when open.
    pub emoji: Option<EmojiDialog>,
    /// Hex box of the open colour panel.
    pub hex: String,
    /// Opacity box of the open colour panel (percent).
    pub opacity: f64,
    /// The toolbar customisation draft, when the dialog is open.
    pub customize: Option<Draft>,
    /// The picture waiting for a placement choice (insert image dialog).
    pub incoming: Option<RgbaImage>,
    /// Recently opened files for the File menu.
    pub recent_files: Vec<String>,
    /// Print and Upload exist in this host.
    pub can_print: bool,
    /// Upload exists in this host.
    pub can_upload: bool,
    /// The image operations and their open dialog.
    pub ops: crate::operations::OperationRunner,
    /// The effect browser with its parameter dialog and preview.
    pub fx: crate::effects_browser::EffectsBrowser,
    /// The notice of the last finished operation or effect.
    pub notice: Option<String>,
    /// The Background panel's state and the pixels the host supplied.
    pub background: crate::background::BackgroundPanel,
    /// The host can read the desktop wallpaper (the type picker lists it).
    pub can_wallpaper: bool,
}

/// One row of the File menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRow {
    /// Entry id.
    pub id: String,
    /// Resolved text; empty for a divider.
    pub label: String,
    /// A divider line.
    pub separator: bool,
}

/// A swatch of the colour panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwatchView {
    /// Test id (`opt-border-color-swatch-#3B82F6`).
    pub id: String,
    /// The colour as stored.
    pub hex: String,
    /// It is the current colour.
    pub selected: bool,
}

/// The open colour panel.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelView {
    /// The control it belongs to (`opt-border-color`).
    pub control: String,
    /// Test id of the panel (`opt-border-color-panel`).
    pub id: String,
    /// Hex box text.
    pub hex: String,
    /// Opacity percent.
    pub opacity: f64,
    /// The palette.
    pub swatches: Vec<SwatchView>,
    /// Recently used colours.
    pub recent: Vec<SwatchView>,
}

/// One emoji cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmojiCellView {
    /// Test id (`emoji-1f600`).
    pub id: String,
    /// The emoji text.
    pub text: String,
    /// Its name (the accessible name).
    pub name: String,
}

/// The emoji picker (S-ED-06).
#[derive(Debug, Clone, PartialEq)]
pub struct EmojiView {
    /// Search text.
    pub query: String,
    /// Selected group.
    pub group: String,
    /// All group names with `All` first.
    pub groups: Vec<String>,
    /// The line above the grid.
    pub summary: String,
    /// The cells shown.
    pub cells: Vec<EmojiCellView>,
    /// Nothing matches.
    pub empty: bool,
}

/// One placement choice of the insert image dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertRow {
    /// The placement.
    pub placement: InsertPlacement,
    /// Test id (`insert-below`).
    pub id: String,
    /// Title.
    pub title: String,
    /// Explanation.
    pub detail: String,
}

/// The insert image dialog (S-ED-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertView {
    /// "Incoming image: 800 x 600px".
    pub size_text: String,
    /// The three choices.
    pub rows: Vec<InsertRow>,
}

/// One row of the customisation dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomRow {
    /// Item id.
    pub id: String,
    /// Resolved name.
    pub name: String,
    /// Icon name.
    pub icon: &'static str,
    /// Hotkey text.
    pub hotkey: String,
    /// The hotkey box records presses.
    pub hotkey_editable: bool,
    /// Shown on the toolbar.
    pub visible: bool,
    /// The visibility switch works.
    pub visible_editable: bool,
    /// Starts a group.
    pub group: bool,
    /// Can move up.
    pub can_up: bool,
    /// Can move down.
    pub can_down: bool,
}

/// The customisation dialog (S-ED-08).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomizeView {
    /// One row per item.
    pub rows: Vec<CustomRow>,
    /// The first hotkey problem.
    pub error: Option<String>,
    /// OK works.
    pub can_save: bool,
}

/// Everything the bars and their pickers draw.
pub struct BarsView {
    /// The main toolbar row.
    pub toolbar: Vec<ToolbarEntry>,
    /// The File menu rows.
    pub file_menu: Vec<FileRow>,
    /// The options of the active tool.
    pub options: Vec<Control>,
    /// The bottom bar.
    pub bottom: BottomBarView,
    /// The open colour panel.
    pub panel: Option<PanelView>,
    /// The emoji picker.
    pub emoji: Option<EmojiView>,
    /// The insert image dialog.
    pub insert: Option<InsertView>,
    /// The customisation dialog.
    pub customize: Option<CustomizeView>,
    /// The Image effects panel, the operation and effect dialogs and the notice.
    pub panels: Option<super::panels::PanelsView>,
    /// A crop region waits for Apply or Cancel (quick crop off).
    pub crop_bar: bool,
    /// The shadow popup (right click on the shadow toggle) with the saved shadow values.
    pub shadow: Option<ShadowView>,
    /// The favourite effects as (id, name), listed by a right click on Image effects.
    pub favorites: Vec<(String, String)>,
}

/// What the host must do (the handlers belong to the session and window cards).
#[derive(Debug, Clone, PartialEq)]
pub enum HostCall {
    /// A File menu command.
    File(FileCommand),
    /// A bottom bar button.
    Bar(BarKind),
    /// The customisation was saved: the options to store.
    ToolbarSaved(Vec<sx_editor_core::ToolbarItemOptions>),
    /// A Background panel control (the host owns the wallpaper and picture readers).
    Background(crate::background::BackgroundControl),
}

/// What a user did on the bars.
#[derive(Debug, Clone, PartialEq)]
pub enum BarAction {
    /// A toolbar button.
    Toolbar(ToolbarAction),
    /// A File menu row.
    File(String),
    /// The zoom dropdown picked a value (`150` or `fit`).
    Zoom(String),
    /// A bottom bar button.
    Bar(BarKind),
    /// A control changed.
    Option(String, OptionValue),
    /// A colour swatch control was clicked: open or close its panel.
    TogglePanel(String),
    /// A colour of the open panel was picked.
    PickColor(String),
    /// The hex box changed.
    Hex(String),
    /// The opacity moved.
    Opacity(f64),
    /// The emoji search text changed.
    EmojiQuery(String),
    /// An emoji group was picked.
    EmojiGroup(String),
    /// An emoji was picked (its sequence).
    EmojiPick(String),
    /// The emoji picker was closed.
    EmojiCancel,
    /// A placement was picked.
    Insert(InsertPlacement),
    /// The insert dialog was closed.
    InsertClose,
    /// A customisation action.
    Customize(CustomizeAction),
    /// An action of the Image effects panel or its dialogs.
    Panel(super::panels::PanelAction),
    /// A control of the Background panel.
    Background(crate::background::BackgroundControl),
    /// The crop bar's Apply button.
    CropApply,
    /// The crop bar's Cancel button.
    CropCancel,
    /// A right click on the shadow toggle opens or closes the shadow popup.
    ShadowPopup,
}

/// The shadow popup's values.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowView {
    /// Shadow colour as hex.
    pub color: String,
    /// Blur radius.
    pub blur: f64,
    /// Opacity 0..1.
    pub opacity: f64,
    /// Horizontal offset.
    pub offset_x: f64,
    /// Vertical offset.
    pub offset_y: f64,
}

/// An action of the customisation dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomizeAction {
    /// Visibility of an item.
    Visible(String),
    /// Begin-group of an item.
    Group(String),
    /// Move the item at an index.
    Move(usize, isize),
    /// A key press in an item's hotkey box (code, ctrl, shift, alt, meta).
    Key(String, String, bool, bool, bool, bool),
    /// Back to defaults.
    Reset,
    /// OK.
    Save,
    /// Cancel.
    Cancel,
}

/// The groups with `All` first.
fn group_names() -> Vec<String> {
    let mut out = vec!["All".to_owned()];
    out.extend(groups().into_iter().map(str::to_owned));
    out
}

/// A cell of the emoji grid.
fn emoji_cell(emoji: &Emoji) -> EmojiCellView {
    EmojiCellView {
        id: format!("emoji-{}", emoji.sequence.replace(' ', "-")),
        text: emoji_text(emoji),
        name: emoji.name.to_owned(),
    }
}

/// The emoji picker's view.
fn emoji_view(dialog: &EmojiDialog) -> EmojiView {
    let found = search_emoji(&dialog.query, &dialog.group);
    EmojiView {
        query: dialog.query.clone(),
        group: dialog.group.clone(),
        groups: group_names(),
        summary: emoji_summary(&dialog.query, &dialog.group, found.len()),
        empty: found.is_empty(),
        cells: found.iter().take(EMOJI_CELLS).map(emoji_cell).collect(),
    }
}

/// The insert dialog's view.
fn insert_view(image: &RgbaImage, i18n: &I18n) -> InsertView {
    let rows = [
        (
            InsertPlacement::Center,
            "Insert image in the center",
            "Keeps the current canvas size.",
        ),
        (
            InsertPlacement::Below,
            "Insert image below",
            "Expands the canvas downward before adding the image.",
        ),
        (
            InsertPlacement::Right,
            "Insert image on right side",
            "Expands the canvas to the right before adding the image.",
        ),
    ];
    InsertView {
        size_text: incoming_size_text(image.width(), image.height()),
        rows: rows
            .iter()
            .map(|(placement, title, detail)| InsertRow {
                placement: *placement,
                id: format!("insert-{}", placement.id()),
                title: i18n.tr_or(&format!("editor-insert-{}", placement.id()), title),
                detail: i18n.tr_or(&format!("editor-insert-{}-detail", placement.id()), detail),
            })
            .collect(),
    }
}

/// The customisation dialog's view.
fn customize_view(draft: &Draft, i18n: &I18n) -> CustomizeView {
    let count = draft.items().len();
    CustomizeView {
        rows: draft
            .items()
            .iter()
            .enumerate()
            .map(|(index, item)| CustomRow {
                id: item.id.clone(),
                name: i18n.tr_or(&format!("editor-tool-{}", item.id), &item.id),
                icon: crate::toolbar::item_icon(&item.id, item.tool),
                hotkey: item.hotkey.clone(),
                hotkey_editable: item.is_hotkey_editable,
                visible: item.is_visible,
                visible_editable: item.is_visibility_editable,
                group: item.begin_group,
                can_up: index > 0,
                can_down: index + 1 < count,
            })
            .collect(),
        error: draft.error_text(i18n),
        can_save: draft.can_save(),
    }
}

/// A swatch of the panel for a colour; the current colour is selected.
fn swatch(control: &str, hex: &str, current: &str) -> SwatchView {
    SwatchView {
        id: format!("{control}-swatch-{hex}"),
        hex: hex.to_owned(),
        selected: hex.eq_ignore_ascii_case(current),
    }
}

/// The open colour panel's view, when the open panel belongs to a control of the bar.
fn panel_view(state: &EditorState, ui: &ChromeUi, controls: &[Control]) -> Option<PanelView> {
    let open = state.chrome.open_panel.as_deref()?;
    // The colour the panel edits
    let hex = controls.iter().find_map(|c| match c {
        Control::Color { id, hex, .. } if *id == open => Some(hex.clone()),
        Control::Color { .. }
        | Control::Choice { .. }
        | Control::Toggle { .. }
        | Control::Strength { .. } => None,
    })?;
    Some(PanelView {
        control: open.to_owned(),
        id: format!("{open}-panel"),
        hex: ui.hex.clone(),
        opacity: ui.opacity,
        swatches: PALETTE.iter().map(|p| swatch(open, p, &hex)).collect(),
        recent: state
            .chrome
            .recent_colors
            .iter()
            .map(|p| swatch(open, p, &hex))
            .collect(),
    })
}

/// The File menu rows with their text resolved; recent files are listed flat after Open.
fn file_rows(recent: &[String], i18n: &I18n) -> Vec<FileRow> {
    let mut out = Vec::new();
    // Flatten the submenu so each recent path is one row
    for entry in file_menu_entries(recent) {
        // `match entry`: decided here
        match entry {
            crate::toolbar::FileEntry::Item { id, label, literal } => out.push(FileRow {
                // `label: if literal`: decided here
                label: if literal {
                    label
                } else {
                    i18n.tr_or(&label, &label)
                },
                id,
                separator: false,
            }),
            crate::toolbar::FileEntry::Submenu { items, .. } => {
                // Each recent path is a row of its own
                for item in items {
                    out.push(FileRow {
                        label: item.id().to_owned(),
                        id: item.id().to_owned(),
                        separator: false,
                    });
                }
            }
            crate::toolbar::FileEntry::Separator { id } => out.push(FileRow {
                id: id.to_owned(),
                label: String::new(),
                separator: true,
            }),
        }
    }
    // Recent rows show their path, not the id
    for (row, path) in out
        .iter_mut()
        .filter(|r| r.id.starts_with("file-recent:"))
        .zip(recent)
    {
        row.label.clone_from(path);
    }
    out
}

/// The bars' view of a state.
#[must_use]
pub fn build_bars(state: &EditorState, ui: &ChromeUi, mac: bool, task_mode: bool, i18n: &I18n) -> BarsView {
    let fonts = vec![state.core.style().font_family.clone()];
    let options = option_controls(&state.core, &fonts);
    let shadow = shadow_view(state);
    BarsView {
        toolbar: toolbar_entries(&state.core, ui.background_open, ui.effects_open, mac, i18n),
        file_menu: file_rows(&ui.recent_files, i18n),
        panel: panel_view(state, ui, &with_shadow_color(&options, shadow.as_ref())),
        options,
        bottom: bottom_bar(
            state.viewport().zoom,
            task_mode,
            false,
            mac,
            ui.can_print,
            ui.can_upload,
            i18n,
        ),
        emoji: ui.emoji.as_ref().map(emoji_view),
        insert: ui.incoming.as_ref().map(|image| insert_view(image, i18n)),
        customize: ui.customize.as_ref().map(|draft| customize_view(draft, i18n)),
        panels: super::panels::build_panels(state, ui),
        // Quick crop applies on release; otherwise the open region waits for a button
        crop_bar: !state.core.tool_options().quick_crop && state.core.crop_overlay().is_some(),
        shadow,
        favorites: favorite_rows(state, ui),
    }
}

/// The shadow popup's values, while it is open.
fn shadow_view(state: &EditorState) -> Option<ShadowView> {
    // Closed popup: nothing to draw
    if !state.chrome.shadow_popup {
        return None;
    }
    let o = state.core.tool_options();
    Some(ShadowView {
        color: o.shadow_color_hex.clone(),
        blur: o.shadow_blur_radius,
        opacity: o.shadow_opacity,
        offset_x: o.shadow_offset_x,
        offset_y: o.shadow_offset_y,
    })
}

/// The bar's controls plus the shadow colour, so the colour panel can edit it.
fn with_shadow_color(options: &[Control], shadow: Option<&ShadowView>) -> Vec<Control> {
    let mut all = options.to_vec();
    // The popup's colour is a colour control like the others
    if let Some(shadow) = shadow {
        all.push(Control::Color {
            id: "shadow-color",
            label: "Shadow color",
            hex: shadow.color.clone(),
        });
    }
    all
}

/// The favourite effects the Image effects button lists.
fn favorite_rows(state: &EditorState, ui: &ChromeUi) -> Vec<(String, String)> {
    ui.fx
        .groups(&state.core)
        .into_iter()
        .find(|g| g.id == sx_editor_core::BrowserGroupId::Favorites)
        .map(|g| g.effects.into_iter().map(|e| (e.id, e.name)).collect())
        .unwrap_or_default()
}

/// A toolbar button's effect on the state.
fn run_toolbar(state: &mut EditorState, ui: &mut ChromeUi, action: ToolbarAction) {
    // One effect per button
    match action {
        // The File menu is a popup the renderer owns
        ToolbarAction::File => {}
        ToolbarAction::Tool(tool) => state.core.set_active_tool(tool),
        ToolbarAction::Background => ui.background_open = !ui.background_open,
        ToolbarAction::ImageEffects => ui.effects_open = !ui.effects_open,
        ToolbarAction::Undo => state.core.undo(),
        ToolbarAction::Redo => state.core.redo(),
        ToolbarAction::Delete => state.core.delete_selected(),
        ToolbarAction::DeleteAll => crate::ui::events::run_menu_command(state, "deleteAll"),
    }
    state.session.on_changed();
}

/// The zoom a dropdown value asks for.
fn run_zoom(state: &mut EditorState, value: &str) {
    // `fit` fits the picture; a percent sets that zoom
    if value == crate::toolbar::FIT_CHOICE {
        state.fit();
    } else if let Ok(percent) = value.parse::<f64>() {
        // Zoom by the ratio between the wanted and the current zoom
        let current = state.viewport().zoom;
        state.zoom_by(percent / 100.0 / current);
    }
}

/// Applies a control value; a colour is remembered as recent and the panel keeps showing it.
fn run_option(state: &mut EditorState, id: &str, value: &OptionValue) {
    // Shadow popup controls and bar controls have separate appliers
    let changed = if id.starts_with("shadow-") {
        apply_shadow(&mut state.core, id, value)
    } else {
        apply_option(&mut state.core, id, value)
    };
    // The change is an edit of the options, not of the picture
    if changed {
        state.session.on_changed();
    }
}

/// Picks a colour in the open panel: it becomes the control's value and joins the recent list.
fn run_pick_color(state: &mut EditorState, ui: &mut ChromeUi, hex: &str) {
    // Only an open panel has a control to change
    let Some(control) = state.chrome.open_panel.clone() else {
        return;
    };
    run_option(state, &control, &OptionValue::Text(hex.to_owned()));
    state.chrome.use_color(hex);
    ui.hex = hex.to_owned();
}

/// Customisation actions on the draft; Save and Cancel close the dialog.
fn run_customize(
    state: &mut EditorState,
    ui: &mut ChromeUi,
    action: CustomizeAction,
    mac: bool,
) -> Option<HostCall> {
    // Close paths first: they need the draft by value
    match action {
        CustomizeAction::Cancel => {
            ui.customize = None;
            // `return None;`: decided here
            return None;
        }
        CustomizeAction::Save => {
            let draft = ui.customize.take()?;
            // A draft with issues stays open
            if !draft.can_save() {
                ui.customize = Some(draft);
                return None;
            }
            state
                .core
                .set_toolbar(create_toolbar_from_options(Some(&draft.save())));
            // `return Some(HostCall::ToolbarSaved(draft.save()));`: decided here
            return Some(HostCall::ToolbarSaved(draft.save()));
        }
        CustomizeAction::Visible(_)
        | CustomizeAction::Group(_)
        | CustomizeAction::Move(..)
        | CustomizeAction::Key(..)
        | CustomizeAction::Reset => {}
    }
    let draft = ui.customize.as_mut()?;
    // Edits of the draft
    match action {
        CustomizeAction::Visible(id) => draft.toggle_visible(&id),
        CustomizeAction::Group(id) => draft.toggle_group(&id),
        CustomizeAction::Move(index, delta) => draft.move_item(index, delta),
        CustomizeAction::Key(id, code, ctrl, shift, alt, meta) => {
            let event = KeyEvent {
                code: &code,
                ctrl,
                shift,
                alt,
                meta,
            };
            draft.record_hotkey(&id, &event, mac);
        }
        CustomizeAction::Reset => draft.reset(),
        CustomizeAction::Save | CustomizeAction::Cancel => {}
    }
    None
}

/// Opens the customisation dialog on the editor's current items.
pub fn open_customize(state: &EditorState, ui: &mut ChromeUi) {
    ui.customize = Some(Draft::new(state.core.toolbar_items().to_vec()));
}

/// Opens the emoji picker on All, with an empty search.
pub fn open_emoji(ui: &mut ChromeUi) {
    ui.emoji = Some(EmojiDialog {
        query: String::new(),
        group: "All".to_owned(),
    });
}

/// The emoji picker's actions; picking inserts the emoji and closes the dialog.
fn run_emoji(state: &mut EditorState, ui: &mut ChromeUi, action: BarAction) {
    // `let Some(dialog) = ui.emoji.as_mut() else`: decided here
    let Some(dialog) = ui.emoji.as_mut() else {
        // `return;`: decided here
        return;
    };
    // Each action of the picker
    match action {
        BarAction::EmojiQuery(query) => dialog.query = query,
        BarAction::EmojiGroup(group) => dialog.group = group,
        BarAction::EmojiPick(sequence) => {
            // The catalog entry gives the real sequence (the id replaced spaces) and the display name
            let found = search_emoji("", "All")
                .into_iter()
                .find(|e| e.sequence.replace(' ', "-") == sequence);
            // An unknown id inserts nothing
            if let Some(entry) = found {
                state.core.insert_emoji(entry.sequence, entry.name, None, None);
            }
            state.session.on_changed();
            ui.emoji = None;
        }
        BarAction::EmojiCancel => ui.emoji = None,
        // Other actions are not the picker's
        BarAction::Toolbar(_)
        | BarAction::File(_)
        | BarAction::Zoom(_)
        | BarAction::Bar(_)
        | BarAction::Panel(_)
        | BarAction::Background(_)
        | BarAction::Option(..)
        | BarAction::TogglePanel(_)
        | BarAction::PickColor(_)
        | BarAction::Hex(_)
        | BarAction::Opacity(_)
        | BarAction::Insert(_)
        | BarAction::InsertClose
        | BarAction::CropApply
        | BarAction::CropCancel
        | BarAction::ShadowPopup
        | BarAction::Customize(_) => {}
    }
}

/// Applies one action; answers what the host must do, if anything.
pub fn apply_bar_action(
    state: &mut EditorState,
    ui: &mut ChromeUi,
    action: BarAction,
    mac: bool,
) -> Option<HostCall> {
    // One effect per action
    match action {
        BarAction::Toolbar(a) => run_toolbar(state, ui, a),
        BarAction::File(id) => return file_command(&id, &ui.recent_files).map(HostCall::File),
        BarAction::Zoom(value) => run_zoom(state, &value),
        BarAction::Bar(kind) => return Some(HostCall::Bar(kind)),
        BarAction::Option(id, value) => run_option(state, &id, &value),
        BarAction::TogglePanel(id) => {
            state.chrome.toggle_panel(&id);
            // The hex box starts from the control's colour
            ui.hex = option_hex(state, &id);
            ui.opacity = 100.0;
        }
        BarAction::PickColor(hex) => run_pick_color(state, ui, &hex),
        BarAction::Hex(text) => run_hex(state, ui, &text),
        BarAction::Opacity(percent) => run_opacity(state, ui, percent),
        BarAction::EmojiQuery(_)
        | BarAction::EmojiGroup(_)
        | BarAction::EmojiPick(_)
        | BarAction::EmojiCancel => run_emoji(state, ui, action),
        BarAction::Insert(placement) => run_insert(state, ui, placement),
        BarAction::InsertClose => ui.incoming = None,
        // `BarAction::Customize(a) => return run_customize(state, ui, a`: decided here
        BarAction::Customize(a) => return run_customize(state, ui, a, mac),
        BarAction::Panel(a) => super::panels::apply_panel_action(state, ui, a),
        BarAction::Background(c) => return Some(HostCall::Background(c)),
        BarAction::CropApply => {
            state.core.confirm_crop();
            state.session.on_changed();
        }
        BarAction::CropCancel => {
            state.core.cancel_crop();
        }
        BarAction::ShadowPopup => state.chrome.shadow_popup = !state.chrome.shadow_popup,
    }
    None
}

/// The colour a control shows.
fn option_hex(state: &EditorState, id: &str) -> String {
    let fonts = Vec::new();
    let mut controls = option_controls(&state.core, &fonts);
    // The shadow popup's colour is not a control of the bar
    controls.extend(with_shadow_color(&[], shadow_view(state).as_ref()));
    controls
        .into_iter()
        // The colour control with this id gives its hex
        .find_map(|c| match c {
            Control::Color { id: cid, hex, .. } if cid == id => Some(hex),
            Control::Color { .. }
            | Control::Choice { .. }
            | Control::Toggle { .. }
            | Control::Strength { .. } => None,
        })
        .unwrap_or_default()
}

/// Typed hex text: a valid colour applies at once, anything else keeps the old colour.
fn run_hex(state: &mut EditorState, ui: &mut ChromeUi, text: &str) {
    ui.hex = text.to_owned();
    // Unreadable text is ignored until it parses
    if parse_hex(text).is_none() {
        return;
    }
    // The open panel's control takes the colour
    if let Some(control) = state.chrome.open_panel.clone() {
        run_option(state, &control, &OptionValue::Text(text.trim().to_owned()));
        state.chrome.use_color(text.trim());
    }
}

/// The opacity box: the control's colour keeps its RGB with the new alpha.
fn run_opacity(state: &mut EditorState, ui: &mut ChromeUi, percent: f64) {
    ui.opacity = percent.clamp(0.0, 100.0);
    // Only an open panel has a colour to change
    if let Some(control) = state.chrome.open_panel.clone() {
        let hex = with_opacity(&option_hex(state, &control), ui.opacity.round() as u8);
        run_option(state, &control, &OptionValue::Text(hex));
    }
}

/// Places the waiting picture and closes the dialog.
fn run_insert(state: &mut EditorState, ui: &mut ChromeUi, placement: InsertPlacement) {
    // No waiting picture: nothing to place
    let Some(image) = ui.incoming.take() else {
        return;
    };
    // A canvas that could not grow places nothing
    if place_incoming_image(&mut state.core, image, placement, "") {
        state.session.on_changed();
    }
}

/// The tool a toolbar id selects, for tests and keyboard hints.
#[must_use]
pub fn tool_of(id: &str) -> Option<EditorTool> {
    sx_editor_core::TOOLBAR_ITEM_DEFINITIONS
        .iter()
        .find(|d| d.id == id.trim_start_matches("tb-"))
        .and_then(|d| d.tool)
}
