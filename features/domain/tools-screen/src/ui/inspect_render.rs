//! Drawing of the inspect window tool (S-TOOL-23): a toolbar with the pick buttons and the window list over one column of cards.
//! Every branch is one `render_*` call (convention §8); what to show was decided in `inspect_model`.
//!
//! Original: `InspectWindowWindow`. Ported from `$TS window-tools-windows.tsx`.

use super::inspect_model::{InspectAction, InspectView};
use super::widgets::{Choice, Look, render_failure_line, render_select, render_styled};
use egui::{Align, Layout, RichText, Sense, Ui, WidgetInfo, accesskit, vec2};
use sx_ui_kit::a11y;
use sx_ui_kit::fonts;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_MD, H_SM};
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, CardActionSpec, Pane, SliderSpec, ToolPart, ToolSpec, badge, button_ex,
    capsule_separator, card_action, card_row, empty_block_hinted, icon_tile, slider_row, switch_row,
    tool_frame, tool_row, value_box,
};

/// The column under the bar (`.p16.v.g12`): 16 px of padding, the cards 12 px apart.
const MAIN: Pane = Pane {
    width: 0.0,
    pad: 16,
    gap: 12.0,
};
/// The width of the window list on the bar (`width="lg"`).
const LIST_WIDTH: f32 = 260.0;
/// The side of the tile of the header (`<Tile>`).
const TILE: f32 = 44.0;
/// The space between the two small buttons of the information card (`.g6`) and between two property rows (`.g6`).
const SMALL_GAP: f32 = 6.0;
/// The space under the empty state's title.
const EMPTY_PAD: f32 = 32.0;
/// The lines of the title (13 px `.medium` on the body line) and of the small texts (`.small`, `.hint`).
const TITLE_LINE: f32 = 18.0;
const NOTE_LINE: f32 = 16.0;

/// Everything the window is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a InspectView,
}

/// A small button with its glyph; a click reports `action`.
fn render_push(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<InspectAction>,
    (id, key): (&str, &str),
    (icon, variant, enabled): (Icon, ButtonVariant, bool),
    action: InspectAction,
) {
    let label = draw.look.i18n.tr(key);
    let spec = ButtonSpec {
        id,
        label: &label,
        icon: Some(icon),
        hint: None,
        variant,
        active: false,
        enabled,
        height: H_SM,
    };
    // A click reports the action
    if button_ex(ui, draw.look.theme, &spec).clicked() {
        out.push(action);
    }
}

/// The pick buttons: Pick window (accent) and Pick control; the pick needs a wired picker and waits for one answer at a time.
fn render_pickers(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    // Pick window first (the accent button), then Pick control; both wait for the same picker
    let enabled = draw.view.can_pick && !draw.view.picking;
    let window = ("iw-pick-window", "iw-pick-window");
    render_push(
        ui,
        draw,
        out,
        window,
        (Icon::Scan, ButtonVariant::Primary, enabled),
        InspectAction::Pick(false),
    );
    let control = ("iw-pick-control", "iw-pick-control");
    render_push(
        ui,
        draw,
        out,
        control,
        (Icon::MousePointer2, ButtonVariant::Default, enabled),
        InspectAction::Pick(true),
    );
}

/// The window list on the bar.
fn render_list(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    let mut options = draw.view.entries.clone();
    // The first entry is the placeholder, which has no text of its own
    options[0] = draw.look.i18n.tr("iw-select");
    let label = draw.look.i18n.tr("iw-list-label");
    let choice = Choice {
        id: "iw-list",
        label: &label,
        options: &options,
        selected: Some(draw.view.selected),
        placeholder: &options[0],
        enabled: true,
        width: LIST_WIDTH,
    };
    render_select(ui, &draw.look, out, &choice, InspectAction::Select);
}

/// The bar: the pick buttons, the rule and the list.
fn render_toolbar(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    // The rule is as high as the bar's row
    render_pickers(ui, draw, out);
    capsule_separator(ui, draw.look.theme, "iw-rule", H_MD);
    render_list(ui, draw, out);
}

/// The title shown in the header.
fn get_title(draw: &Draw<'_>) -> String {
    // No target, an untitled one, or its title
    match draw.view.title.as_deref() {
        None => draw.look.i18n.tr("iw-no-target"),
        Some("") => draw.look.i18n.tr("iw-untitled"),
        Some(title) => title.to_owned(),
    }
}

/// The line under the title: the process, or the hint to pick.
fn get_subtitle(draw: &Draw<'_>) -> String {
    draw.view
        .process
        .clone()
        .unwrap_or_else(|| draw.look.i18n.tr("iw-pick-hint"))
}

/// The tile of the header, a node of its own.
fn render_tile(ui: &mut Ui, draw: &Draw<'_>) {
    let tile = icon_tile(ui, draw.look.theme, Icon::AppWindow, TILE);
    tile.widget_info(|| WidgetInfo::labeled(accesskit::Role::Image, true, "app-window"));
    a11y::annotate(ui.ctx(), &tile, "iw-icon");
}

/// The title (`.medium`) over the subtitle (`.small.muted`).
fn render_titles(ui: &mut Ui, draw: &Draw<'_>) {
    let p = draw.look.theme.palette();
    let (title, subtitle) = (get_title(draw), get_subtitle(draw));
    ui.vertical(|ui| {
        // The two lines are one over the other and touch each other; the column is as high as the tile and its lines are
        // centred in that (`align-items: center`)
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.set_min_height(TILE);
        ui.add_space((TILE - TITLE_LINE - NOTE_LINE) / 2.0);
        let words = RichText::new(&title)
            .font(fonts::font(13.0, 500))
            .line_height(Some(TITLE_LINE))
            .color(p.text);
        render_styled(ui, "iw-title", &title, words);
        let small = RichText::new(&subtitle)
            .size(12.0)
            .line_height(Some(NOTE_LINE))
            .color(p.text_secondary);
        render_styled(ui, "iw-subtitle", &subtitle, small);
    });
}

/// The Window / Control badge, when there is a target.
fn render_kind(ui: &mut Ui, draw: &Draw<'_>) {
    // A child control is labelled "Control", a top-level window "Window"
    let key = match draw.view.is_control {
        true => "iw-control",
        false => "iw-window",
    };
    let text = draw.look.i18n.tr(key);
    let pill = badge(ui, draw.look.theme, "iw-type", &text);
    // The words are the node's name, as the other windows' texts are
    a11y::set_label(ui.ctx(), &pill, &text);
}

/// The badge at the right end of the header's row.
fn render_kind_if_any(ui: &mut Ui, draw: &Draw<'_>) {
    // Without a target there is nothing to label
    if draw.view.title.is_some() {
        render_kind(ui, draw);
    }
}

/// The header card: the tile, the titles and the badge at the right end.
fn render_header(ui: &mut Ui, draw: &Draw<'_>) {
    card_row(ui, draw.look.theme, |ui| {
        // Tile, the titles, then the badge pushed to the right
        render_tile(ui, draw);
        render_titles(ui, draw);
        let size = vec2(ui.available_width(), TILE);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            render_kind_if_any(ui, draw);
        });
    });
}

/// A note under a control (`.hint`).
fn render_hint(ui: &mut Ui, draw: &Draw<'_>, key: &str) {
    let text = draw.look.i18n.tr(key);
    let words = RichText::new(&text)
        .size(12.0)
        .line_height(Some(NOTE_LINE))
        .color(draw.look.theme.palette().text_tertiary);
    render_styled(ui, key, &text, words);
}

/// The Always on top switch row, disabled where the platform can never do it, and the reason under it.
fn render_top_most(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    let label = draw.look.i18n.tr("iw-topmost");
    let mut on = draw.view.top_most;
    switch_row(
        ui,
        draw.look.theme,
        "iw-topmost",
        &label,
        &mut on,
        draw.view.top_most_supported,
    );
    // A flip reports the new value
    if on != draw.view.top_most {
        out.push(InspectAction::TopMost(on));
    }
    render_top_most_note(ui, draw);
}

/// Why Always on top can never work here (macOS); nothing where it can.
fn render_top_most_note(ui: &mut Ui, draw: &Draw<'_>) {
    // A platform that can do it needs no note
    if !draw.view.top_most_supported {
        render_hint(ui, draw, "iw-topmost-impossible");
    }
}

/// The opacity row: the label and the slider filling the rest of the row.
fn render_opacity(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    let name = draw.look.i18n.tr("iw-opacity");
    let label = draw.look.i18n.tr("iw-opacity-label");
    let mut value = draw.view.opacity;
    let changed = tool_row(ui, draw.look.theme, &label, |ui| {
        let spec = SliderSpec {
            id: "iw-opacity",
            label: &name,
            min: 10.0,
            max: 100.0,
            step: 1.0,
            suffix: "%",
            show_value: true,
            enabled: draw.view.opacity_supported,
            width: ui.available_width(),
        };
        slider_row(ui, draw.look.theme, &spec, &mut value).changed()
    });
    // A move of the slider reports the new percent
    if changed {
        out.push(InspectAction::Opacity(value));
    }
    render_opacity_note(ui, draw);
}

/// Why the opacity slider is disabled here; nothing where it works.
fn render_opacity_note(ui: &mut Ui, draw: &Draw<'_>) {
    // A platform that can do it needs no note
    if !draw.view.opacity_supported {
        render_hint(ui, draw, "iw-opacity-unsupported");
    }
}

/// The card Window settings: Always on top and Opacity of a top-level window.
fn render_settings(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    let title = draw.look.i18n.tr("iw-settings");
    let head = CardActionSpec {
        id: "iw-settings",
        title: &title,
        icon: Some(Icon::Settings2),
    };
    card_action(
        ui,
        draw.look.theme,
        &head,
        |_| {},
        |ui| {
            // The switch row, then the opacity row
            render_top_most(ui, draw, out);
            render_opacity(ui, draw, out);
        },
    );
}

/// The settings card of a top-level window; a control has none and nothing is shown without a target.
fn render_settings_card(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    // Only a target that is a top-level window can be put on top or faded
    if draw.view.title.is_some() && !draw.view.is_control {
        render_settings(ui, draw, out);
    }
}

/// The failure line of the last change.
fn render_failure(ui: &mut Ui, draw: &Draw<'_>) {
    // Only a refused change shows it
    if let Some(reason) = &draw.view.error {
        render_failure_line(ui, &draw.look, "iw-error", reason);
    }
}

/// Copy all and Refresh, 6 px apart; Copy needs at least one row to put on the clipboard.
fn render_actions(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    // The row is as high as its small buttons, not as a full control
    ui.spacing_mut().interact_size.y = H_SM;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SMALL_GAP;
        let copy = (Icon::Copy, ButtonVariant::Default, !draw.view.rows.is_empty());
        render_push(ui, draw, out, ("iw-copy", "iw-copy"), copy, InspectAction::Copy);
        let refresh = (Icon::RefreshCw, ButtonVariant::Default, true);
        render_push(
            ui,
            draw,
            out,
            ("iw-refresh", "iw-refresh"),
            refresh,
            InspectAction::Refresh,
        );
    });
}

/// One property: its name in front of a read-only box that holds the value.
fn render_row(ui: &mut Ui, draw: &Draw<'_>, row: &(String, String)) {
    let id = format!("iw-row-{}", row.0.to_lowercase().replace(' ', "-"));
    tool_row(ui, draw.look.theme, &format!("{}:", row.0), |ui| {
        let width = ui.available_width();
        value_box(ui, draw.look.theme, (&id, &row.0), &row.1, width);
    });
}

/// The rows of the target, 6 px apart.
fn render_rows(ui: &mut Ui, draw: &Draw<'_>) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = SMALL_GAP;
        // One row per property
        for row in &draw.view.rows {
            render_row(ui, draw, row);
        }
    });
}

/// The empty state: the target glyph over the invitation to pick.
fn render_empty(ui: &mut Ui, draw: &Draw<'_>) {
    let text = draw.look.i18n.tr("iw-empty");
    ui.scope(|ui| {
        // The block brings its 32 px above the glyph; the 32 px under the title are the card's to keep (`.empty { padding: 32px 16px }`),
        // with nothing between the block and them
        ui.spacing_mut().item_spacing.y = 0.0;
        empty_block_hinted(
            ui,
            draw.look.theme,
            ("iw-empty", "iw-empty-hint"),
            Icon::Crosshair,
            (&text, ""),
        );
        ui.add_space(EMPTY_PAD);
    });
}

/// What the card shows under its buttons: the rows of the target, or the empty state without one.
fn render_content(ui: &mut Ui, draw: &Draw<'_>) {
    // Without a target there is nothing to list
    match draw.view.title.is_some() {
        true => render_rows(ui, draw),
        false => render_empty(ui, draw),
    }
}

/// The card Window information.
fn render_information(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    let title = draw.look.i18n.tr("iw-info");
    let head = CardActionSpec {
        id: "iw-info",
        title: &title,
        icon: Some(Icon::Info),
    };
    card_action(
        ui,
        draw.look.theme,
        &head,
        |_| {},
        |ui| {
            // The buttons, then the rows or the empty state
            render_actions(ui, draw, out);
            render_content(ui, draw);
        },
    );
}

/// The line shown while a pick waits (the old window hides instead; this is the visible feedback of the Rust window).
fn render_waiting(ui: &mut Ui, draw: &Draw<'_>) {
    // Only a waiting pick shows it
    if draw.view.picking {
        render_hint(ui, draw, "iw-picking");
    }
}

/// The column under the bar: the header, the settings, the failure and the information.
fn render_column(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>) {
    // Top to bottom, as the old window lists them
    render_waiting(ui, draw);
    render_header(ui, draw);
    render_settings_card(ui, draw, out);
    render_failure(ui, draw);
    render_information(ui, draw, out);
}

/// One part of the frame.
fn render_part(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<InspectAction>, part: ToolPart) {
    // The window has a bar and a middle
    match part {
        ToolPart::Toolbar => render_toolbar(ui, draw, out),
        ToolPart::Centre => render_column(ui, draw, out),
        ToolPart::Left | ToolPart::Right | ToolPart::Footer => {}
    }
}

/// Draws the window and returns what the user did.
pub fn show_inspect(ui: &mut Ui, draw: &Draw<'_>) -> Vec<InspectAction> {
    let mut out = Vec::new();
    // The window shows its own state through one root node
    let rect = ui.max_rect();
    let root = ui.interact(rect, ui.scope_id().with("s-tool-23"), Sense::hover());
    a11y::annotate(ui.ctx(), &root, "s-tool-23");
    // A bar over one column
    let spec = ToolSpec {
        id: "iw",
        toolbar: Some(H_MD),
        left: None,
        right: None,
        footer: false,
        main: MAIN,
    };
    tool_frame(ui, draw.look.theme, &spec, |ui, part| {
        render_part(ui, draw, &mut out, part);
    });
    out
}
