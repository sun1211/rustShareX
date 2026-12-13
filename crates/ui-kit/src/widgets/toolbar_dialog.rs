//! The toolbar customisation dialog (S-ED-08), drawn from plain row data.
//!
//! Original: `ToolbarCustomization`. Ported from `$TS packages/ui-dom/src/editor/toolbar/toolbar-customization.tsx`. The
//! image editor and the task settings window both open it; each builds the rows from the editor core's draft and applies
//! the returned [`ToolbarDialogAction`]s to it. Every branch below is one `render_*` call (convention §8).

use super::{
    ButtonSpec, ButtonVariant, IconButtonSpec, OverlayCardSpec, TileTone, ToggleKind, button, button_ex,
    icon_button, overlay_card, toggle,
};
use crate::icons::Icon;
use crate::theme::Theme;
use crate::theme::generated::H_SM;
use egui::{Align, Color32, Context, Event, Key, Layout, Modifiers, RichText, Ui};

/// One item row of the dialog.
#[derive(Debug, Clone, Copy)]
pub struct ToolbarRow<'a> {
    /// Item id (the suffix of the row's `tbc-…` ids).
    pub id: &'a str,
    /// Shown name.
    pub name: &'a str,
    /// Lucide icon name; an unknown name shows the file glyph.
    pub icon: &'a str,
    /// Hotkey text (empty: none).
    pub hotkey: &'a str,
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

/// The texts of the dialog, translated by the host.
#[derive(Debug, Clone)]
pub struct ToolbarLabels {
    /// The dialog title.
    pub title: String,
    /// The hint line above the list (`editor.tbcHint`).
    pub hint: String,
    /// The Reset button.
    pub reset: String,
    /// The Cancel button.
    pub cancel: String,
    /// The OK button.
    pub ok: String,
    /// Accessible name of the move buttons.
    pub move_item: String,
    /// Accessible name of the begin-group button.
    pub begin_group: String,
    /// Accessible name of the show/hide switch.
    pub show_hide: String,
    /// Text of an invalid hotkey (`%name%`).
    pub invalid: String,
    /// Text of a duplicated hotkey (`%name%`, `%other%`, `%hotkey%`).
    pub duplicate: String,
}

impl ToolbarLabels {
    /// The texts through `lookup(key, english default)`: the keys are the image editor's catalog (`editor-…`), so both
    /// windows show the same, translated words.
    pub fn resolve(lookup: &dyn Fn(&str, &str) -> String) -> Self {
        Self {
            title: lookup("editor-toolbar-customization", "Customize Toolbar"),
            hint: lookup("editor-tbc-hint", "Reorder, group and hide toolbar items."),
            reset: lookup("editor-reset-toolbar", "Reset toolbar to default"),
            cancel: lookup("editor-cancel", "Cancel"),
            ok: lookup("editor-ok", "OK"),
            move_item: lookup("editor-move", "Move"),
            begin_group: lookup("editor-begin-group", "Begin group"),
            show_hide: lookup("editor-show-hide", "Show / Hide"),
            invalid: lookup(
                "editor-hotkey-invalid",
                "Invalid hotkey for %name%. Use formats like R, Ctrl+R, or Ctrl+Shift+R.",
            ),
            duplicate: lookup(
                "editor-hotkey-duplicate",
                "%name% and %other% use the same hotkey (%hotkey%).",
            ),
        }
    }
}

/// What the dialog draws.
#[derive(Debug, Clone, Copy)]
pub struct ToolbarDialogSpec<'a> {
    /// The item rows, in toolbar order.
    pub rows: &'a [ToolbarRow<'a>],
    /// The first hotkey problem, when there is one.
    pub error: Option<&'a str>,
    /// OK works (every hotkey is valid and unique).
    pub can_save: bool,
    /// The texts.
    pub labels: &'a ToolbarLabels,
}

/// What the user did in the dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolbarDialogAction {
    /// Visibility of an item.
    Visible(String),
    /// Begin-group of an item.
    Group(String),
    /// Move the item at an index by a step.
    Move(usize, isize),
    /// A key press in an item's hotkey box.
    Key {
        /// The item.
        id: String,
        /// The web-style code of the key (`KeyR`).
        code: String,
        /// Control held.
        ctrl: bool,
        /// Shift held.
        shift: bool,
        /// Alt held.
        alt: bool,
        /// Command or Windows key held.
        meta: bool,
    },
    /// Back to the default toolbar.
    Reset,
    /// OK.
    Save,
    /// Cancel (also Escape and a press on the scrim).
    Cancel,
}

/// The glyph of a Lucide name; an unknown name shows the file glyph.
fn get_icon(name: &str) -> Icon {
    Icon::ALL
        .iter()
        .copied()
        .find(|icon| icon.name() == name)
        .unwrap_or(Icon::File)
}

/// The web-style key code of an egui key (what the editor's key table is keyed by); `None` for keys it has no name for.
#[must_use]
#[allow(clippy::wildcard_enum_match_arm)] // foreign enums: unlisted variants are not the editor's
pub fn code_of(key: Key) -> Option<String> {
    let name = key.name();
    // Letters are KeyA.., digits Digit0.., the rest keep their name
    Some(match key {
        Key::Plus | Key::Equals => "Equal".to_owned(),
        Key::Minus => "Minus".to_owned(),
        Key::Space => "Space".to_owned(),
        // egui names the arrows `Up`; the web-style codes the editor's key table knows say `ArrowUp`
        Key::ArrowUp => "ArrowUp".to_owned(),
        Key::ArrowDown => "ArrowDown".to_owned(),
        Key::ArrowLeft => "ArrowLeft".to_owned(),
        Key::ArrowRight => "ArrowRight".to_owned(),
        Key::Num0
        | Key::Num1
        | Key::Num2
        | Key::Num3
        | Key::Num4
        | Key::Num5
        | Key::Num6
        | Key::Num7
        | Key::Num8
        | Key::Num9 => {
            format!("Digit{name}")
        }
        _ if name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic() => format!("Key{name}"),
        _ => name.to_owned(),
    })
}

/// Draws the dialog (`toolbar-customization.tsx:84`) and returns what the user did, oldest first: 760 wide, a `pencil-ruler` tile with
/// the title, the hint and Reset, the rows and the error in the body, and Cancel then the primary OK in the footer.
pub fn toolbar_dialog(
    ctx: &Context,
    theme: &Theme,
    spec: &ToolbarDialogSpec<'_>,
) -> Vec<ToolbarDialogAction> {
    let mut out = Vec::new();
    let card = OverlayCardSpec {
        id: "s-ed-08",
        title: &spec.labels.title,
        width: 760.0,
        icon: Icon::PencilRuler,
        tone: TileTone::Accent,
        subtitle: None,
        head: true,
        close_id: None,
        close_label: "",
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let shown = overlay_card(
        ctx,
        theme,
        &card,
        |ui, _| render_body(ui, theme, spec, &mut out),
        |ui, _| render_footer(ui, theme, spec),
    );
    // The footer's answers come after the body's; Escape or a scrim press cancels
    out.extend(shown.foot);
    // Escape or a scrim press is a Cancel
    if shown.cancelled {
        out.push(ToolbarDialogAction::Cancel);
    }
    out
}

/// The hint with Reset, the rows and the error.
fn render_body(ui: &mut Ui, theme: &Theme, spec: &ToolbarDialogSpec<'_>, out: &mut Vec<ToolbarDialogAction>) {
    render_hint_row(ui, theme, spec, out);
    egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
        // One row per item
        for (index, row) in spec.rows.iter().enumerate() {
            render_row(ui, theme, spec.labels, (index, row), out);
        }
    });
    render_error(ui, spec.error);
}

/// The muted hint at the left and the small Reset button at the right (`.h.between`).
fn render_hint_row(
    ui: &mut Ui,
    theme: &Theme,
    spec: &ToolbarDialogSpec<'_>,
    out: &mut Vec<ToolbarDialogAction>,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(&spec.labels.hint)
                .small()
                .color(theme.palette().text_secondary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // Reset restores the default items
            let reset = ButtonSpec {
                id: "tbc-reset",
                label: &spec.labels.reset,
                icon: Some(Icon::RotateCcw),
                hint: None,
                variant: ButtonVariant::Default,
                active: false,
                enabled: true,
                height: H_SM,
            };
            // A press on Reset reports it
            if button_ex(ui, theme, &reset).clicked() {
                out.push(ToolbarDialogAction::Reset);
            }
        });
    });
}

/// The first hotkey problem, when there is one.
fn render_error(ui: &mut Ui, error: Option<&str>) {
    // Nothing to show when every hotkey is valid and unique
    if let Some(error) = error {
        ui.colored_label(Color32::LIGHT_RED, error);
    }
}

/// Cancel then the primary OK, laid out right to left; OK waits for a clean draft.
fn render_footer(ui: &mut Ui, theme: &Theme, spec: &ToolbarDialogSpec<'_>) -> Vec<ToolbarDialogAction> {
    let mut out = Vec::new();
    // The right-most button is added first: OK stores the draft
    if button(
        ui,
        theme,
        "tbc-save",
        &spec.labels.ok,
        ButtonVariant::Default,
        true,
        spec.can_save,
    )
    .clicked()
    {
        out.push(ToolbarDialogAction::Save);
    }
    // Cancel closes without saving
    if button(
        ui,
        theme,
        "tbc-cancel",
        &spec.labels.cancel,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
    {
        out.push(ToolbarDialogAction::Cancel);
    }
    out
}

/// One item row: icon, name, hotkey box, move buttons, group and visibility.
fn render_row(
    ui: &mut Ui,
    theme: &Theme,
    labels: &ToolbarLabels,
    (index, row): (usize, &ToolbarRow<'_>),
    out: &mut Vec<ToolbarDialogAction>,
) {
    // Steps of `render_row`, in order
    ui.horizontal(|ui| {
        crate::icons::show(ui, get_icon(row.icon), 16.0, theme.palette().text);
        ui.label(row.name);
        render_hotkey_box(ui, theme, row, out);
        render_move_button(ui, theme, labels, (index, -1), row, out);
        render_move_button(ui, theme, labels, (index, 1), row, out);
        render_group_button(ui, theme, labels, row, out);
        render_visible_switch(ui, theme, labels, row, out);
    });
}

/// The key press a focused hotkey box takes: web-style code and modifiers.
fn take_key_press(ui: &Ui, focused: bool) -> Option<(String, Modifiers)> {
    // Only the focused box records
    if !focused {
        return None;
    }
    ui.input_mut(|input| {
        let at = input
            .events
            .iter()
            .position(|e| matches!(e, Event::Key { pressed: true, .. }))?;
        // The press is the box's: removing it keeps Escape and Tab from reaching the dialog
        let Event::Key { key, modifiers, .. } = input.events.remove(at) else {
            // The position was found by matching a key event
            return None;
        };
        code_of(key).map(|code| (code, modifiers))
    })
}

/// The hotkey box: a button that records the next key press while focused.
fn render_hotkey_box(ui: &mut Ui, theme: &Theme, row: &ToolbarRow<'_>, out: &mut Vec<ToolbarDialogAction>) {
    let shown = Some(row.hotkey).filter(|h| !h.is_empty()).unwrap_or("—");
    let id = format!("tbc-hotkey-{}", row.id);
    let response = button(
        ui,
        theme,
        &id,
        shown,
        ButtonVariant::Default,
        false,
        row.hotkey_editable,
    );
    // A key pressed while the box has the focus is recorded
    if let Some((code, m)) = take_key_press(ui, response.has_focus()) {
        out.push(key_action(row.id, code, m));
    }
}

/// Move up (`-1`) or down (`1`).
fn render_move_button(
    ui: &mut Ui,
    theme: &Theme,
    labels: &ToolbarLabels,
    at: (usize, isize),
    row: &ToolbarRow<'_>,
    out: &mut Vec<ToolbarDialogAction>,
) {
    let (up, id, icon) = get_move_parts(at.1, row);
    let spec = IconButtonSpec {
        id: &format!("{id}-{}", row.id),
        icon,
        label: &labels.move_item,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: false,
        enabled: up,
    };
    // A click moves the item by the step
    if icon_button(ui, theme, &spec).clicked() {
        out.push(ToolbarDialogAction::Move(at.0, at.1));
    }
}

/// Whether the move is possible, the id prefix and the icon.
fn get_move_parts(delta: isize, row: &ToolbarRow<'_>) -> (bool, &'static str, Icon) {
    // Up and down differ in id, icon and bound
    if delta < 0 {
        (row.can_up, "tbc-up", Icon::ArrowUp)
    } else {
        (row.can_down, "tbc-down", Icon::ArrowDown)
    }
}

/// The begin-group button.
fn render_group_button(
    ui: &mut Ui,
    theme: &Theme,
    labels: &ToolbarLabels,
    row: &ToolbarRow<'_>,
    out: &mut Vec<ToolbarDialogAction>,
) {
    let spec = IconButtonSpec {
        id: &format!("tbc-group-{}", row.id),
        icon: Icon::ArrowRightFromLine,
        label: &labels.begin_group,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: row.group,
        enabled: true,
    };
    // A click flips the group start
    if icon_button(ui, theme, &spec).clicked() {
        out.push(ToolbarDialogAction::Group(row.id.to_owned()));
    }
}

/// The show/hide switch.
fn render_visible_switch(
    ui: &mut Ui,
    theme: &Theme,
    labels: &ToolbarLabels,
    row: &ToolbarRow<'_>,
    out: &mut Vec<ToolbarDialogAction>,
) {
    let mut on = row.visible;
    let id = format!("tbc-visible-{}", row.id);
    toggle(
        ui,
        theme,
        &id,
        &labels.show_hide,
        &mut on,
        ToggleKind::Switch,
        row.visible_editable,
    );
    // A flip reports the item
    if on != row.visible {
        out.push(ToolbarDialogAction::Visible(row.id.to_owned()));
    }
}

/// The action of a recorded key press.
fn key_action(id: &str, code: String, m: Modifiers) -> ToolbarDialogAction {
    // ⌘ counts as the meta key on macOS
    let meta = m.command || m.mac_cmd;
    ToolbarDialogAction::Key {
        id: id.to_owned(),
        code,
        ctrl: m.ctrl,
        shift: m.shift,
        alt: m.alt,
        meta,
    }
}
