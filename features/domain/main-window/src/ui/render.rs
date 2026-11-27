//! Drawing of the main window: title bar, navigation, content and popups (S-SHELL-01..03, convention §8).
//!
//! Original: `MainWindow.axaml`. Ported from: `$TS packages/ui-dom/src/main-window/{main-window,title-bar,navigation}.tsx`.
//! Every drawing function here is a straight line of calls or one `render_*` call per branch; decisions live in
//! `popup`, `state`, `events` and `visible`, and in the small non-drawing helpers at the bottom.

use super::events::{Action, shortcut_action, thumbnail_action};
use super::grid::render_content;
use super::model::{MainData, TaskMenuNode};
use super::popup::PopupRow;
use super::popups::render_popups;
use super::state::MainState;
use crate::selection::ClickModifiers;
use crate::shortcuts::{KeyInput, Shortcut, shortcut_for};
use crate::theme::{is_dark_theme, next_theme_settings, theme_toggle_text};
use egui::{Align, Context, Layout, Panel, Rect, Sense, Ui, Vec2, WidgetInfo, accesskit};
use sx_kernel::i18n::I18n;
use sx_menu_model::{MenuNode, Submenu};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, IconButtonSpec, icon_button, separator};

/// Width of the navigation panel.
const NAV_WIDTH: f32 = 220.0;
/// Height of one navigation button.
const NAV_ROW_H: f32 = 30.0;

/// The task menu provider: the entries for the given task ids (empty ids: the empty-area menu).
pub type TaskMenuFn<'a> = &'a dyn Fn(&[String]) -> Vec<TaskMenuNode>;

/// What every drawing part reads.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// This frame's data.
    pub data: &'a MainData,
    /// The task menu provider.
    pub task_menu: TaskMenuFn<'a>,
}

/// A stable `s-…` id from words, splitting each part at every non-alphanumeric character.
pub fn aid(parts: &[&str]) -> String {
    let words: Vec<&str> = parts
        .iter()
        .flat_map(|p| p.split(|c: char| !c.is_ascii_alphanumeric()))
        .collect();
    a11y::make_id(&words)
}

/// Draws the whole main window and returns what the user asked for.
pub fn show_main(ui: &mut Ui, d: &Draw<'_>, state: &mut MainState) -> Vec<Action> {
    let mut out = Vec::new();
    // The visible tile order drives selection and shortcuts
    let order: Vec<String> = d.data.tasks.iter().map(|t| t.tile.id.clone()).collect();
    state.prune(&order);
    // Keys and focus first, so this frame's drawing sees their effect
    handle_input(ui.ctx(), d, state, &order, &mut out);
    // A press that opens a popup must not count as a press outside it, so only popups open before it can close
    let had_popup = state.has_popup();
    a11y::describe_unnamed_ui(ui, accesskit::Role::Group, "s-main-root");
    render_title_bar(ui, d, state, &mut out);
    let nav_rects = render_nav_panel(ui, d, state, &mut out);
    render_content(ui, d, state, &order, &mut out);
    render_popups(ui.ctx(), d, state, &nav_rects, had_popup, &mut out);
    out
}

/// Keys, Escape and window blur.
fn handle_input(ctx: &Context, d: &Draw<'_>, state: &mut MainState, order: &[String], out: &mut Vec<Action>) {
    // Losing the window focus closes every popup
    close_on_blur(ctx, state);
    // Each key press may be a shortcut
    for key in pressed_keys(ctx) {
        apply_key(&key, d, state, order, out);
    }
}

/// Closes the popups when the window is not focused or Escape was pressed.
fn close_on_blur(ctx: &Context, state: &mut MainState) {
    let blurred = !ctx.input(|i| i.focused);
    let escaped = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    // Either closes the popups
    if blurred || escaped {
        state.close_popups();
    }
}

/// The key presses of this frame.
fn pressed_keys(ctx: &Context) -> Vec<KeyInput> {
    ctx.input(|i| i.events.iter().filter_map(key_input_of).collect())
}

/// The key press an event is, if it is one.
fn key_input_of(event: &egui::Event) -> Option<KeyInput> {
    // Only key-down events are shortcuts
    let egui::Event::Key {
        key,
        pressed: true,
        modifiers,
        ..
    } = event
    else {
        // Not a key press
        return None;
    };
    Some(KeyInput {
        key: key.name().to_owned(),
        ctrl: modifiers.ctrl,
        meta: modifiers.mac_cmd,
        shift: modifiers.shift,
        alt: modifiers.alt,
    })
}

/// Runs the shortcut of one key press.
fn apply_key(key: &KeyInput, d: &Draw<'_>, state: &mut MainState, order: &[String], out: &mut Vec<Action>) {
    // A key that is no shortcut does nothing
    let Some(shortcut) = shortcut_for(key, d.data.mac) else {
        return;
    };
    // Select all changes only the selection
    if shortcut == Shortcut::SelectAll {
        state.select_all(order);
        return;
    }
    // Everything else becomes an action on the selection
    out.extend(shortcut_action(&shortcut, &state.selection.selected, d.data));
}

/// The title bar: title, theme toggle and always-on-top pin (the window buttons are the OS's).
fn render_title_bar(ui: &mut Ui, d: &Draw<'_>, state: &mut MainState, out: &mut Vec<Action>) {
    // The parts of render title bar, in order
    Panel::top("main-title-bar").show(ui, |ui| {
        ui.horizontal(|ui| {
            render_title_text(ui, d);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                render_pin_toggle(ui, d, state, out);
                render_theme_toggle(ui, d, out);
            });
        });
    });
}

/// The window title text.
fn render_title_text(ui: &mut Ui, d: &Draw<'_>) {
    let title = window_title(d.data);
    let label = ui.heading(&title);
    a11y::annotate(ui.ctx(), &label, "s-main-title");
}

/// The theme toggle: its name is the theme shown now, a click writes the other theme.
fn render_theme_toggle(ui: &mut Ui, d: &Draw<'_>, out: &mut Vec<Action>) {
    let dark = is_dark_theme(d.data.application.as_ref(), d.data.system_dark);
    let spec = IconButtonSpec {
        id: "s-main-theme-toggle",
        icon: theme_icon(dark),
        label: theme_toggle_text(dark),
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: false,
        enabled: true,
    };
    let response = icon_button(ui, d.theme, &spec);
    // The click writes follow-system off, then the other theme
    if response.clicked() {
        push_theme(out, dark);
    }
}

/// The always-on-top pin.
fn render_pin_toggle(ui: &mut Ui, d: &Draw<'_>, state: &mut MainState, out: &mut Vec<Action>) {
    let label = d.i18n.tr("main.topmost");
    let spec = IconButtonSpec {
        id: "s-main-topmost-toggle",
        icon: Icon::Pin,
        label: &label,
        shortcut: None,
        variant: ButtonVariant::Toolbar,
        active: state.topmost,
        enabled: true,
    };
    let response = icon_button(ui, d.theme, &spec);
    a11y::set_selected(ui.ctx(), &response, state.topmost);
    // The click flips the pin
    if response.clicked() {
        toggle_topmost(state, out);
    }
}

/// The navigation panel; returns the rect of each button that owns a popup.
fn render_nav_panel(
    ui: &mut Ui,
    d: &Draw<'_>,
    state: &mut MainState,
    out: &mut Vec<Action>,
) -> Vec<(String, Rect)> {
    // The parts of render nav panel, in order
    let mut rects = Vec::new();
    Panel::left("main-nav")
        .exact_size(NAV_WIDTH)
        .resizable(false)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                // Visit each entry for render nav panel
                for node in &d.data.menu {
                    render_nav_node(ui, d, state, node, &mut rects, out);
                }
            });
        });
    rects
}

/// One navigation node.
fn render_nav_node(
    ui: &mut Ui,
    d: &Draw<'_>,
    state: &mut MainState,
    node: &MenuNode,
    rects: &mut Vec<(String, Rect)>,
    out: &mut Vec<Action>,
) {
    // One call per node kind; hidden items draw nothing
    match node {
        MenuNode::Item(item) if item.hidden => {}
        MenuNode::Item(item) => render_nav_item(ui, d, state, item, out),
        MenuNode::Submenu(sub) => render_nav_submenu(ui, d, state, sub, rects, out),
        MenuNode::Separator { id } => drop(separator(ui, d.theme, &aid(&["main", "nav", id]), false)),
    }
}

/// A navigation entry that runs its action.
fn render_nav_item(
    ui: &mut Ui,
    d: &Draw<'_>,
    state: &mut MainState,
    item: &sx_menu_model::MenuItem,
    out: &mut Vec<Action>,
) {
    let label = nav_label(d.i18n, &item.label, item.literal, item.args.as_ref());
    let response = nav_button(ui, d, &item.id, &label, !item.disabled, false);
    // Hover over a plain entry closes an open popup
    if response.hovered() {
        state.hover_nav(&item.id, false);
    }
    // A click runs the entry's action and closes any popup
    if response.clicked() {
        pick_nav_item(state, out, &item.action);
    }
}

/// A navigation entry that opens a popup (submenu or the tools flyout).
fn render_nav_submenu(
    ui: &mut Ui,
    d: &Draw<'_>,
    state: &mut MainState,
    sub: &Submenu,
    rects: &mut Vec<(String, Rect)>,
    out: &mut Vec<Action>,
) {
    let label = nav_label(d.i18n, &sub.label, sub.literal, sub.args.as_ref());
    let before = state.nav.clone();
    let open = before.as_ref().is_some_and(|p| p.nav == sub.id);
    let response = nav_button(ui, d, &sub.id, &label, !sub.disabled, open);
    // A click toggles the popup; hover switches an already open one to this entry
    if response.clicked() {
        state.toggle_nav(&sub.id);
    }
    // Choose by the condition for render nav submenu
    if response.hovered() {
        state.hover_nav(&sub.id, true);
    }
    // Only the capture popup asks for fresh lists
    out.extend(refresh_on_open(before.as_ref(), state.nav.as_ref()));
    rects.push((sub.id.clone(), response.rect));
}

/// One navigation button: icon and label across the panel.
fn nav_button(ui: &mut Ui, d: &Draw<'_>, id: &str, label: &str, enabled: bool, open: bool) -> egui::Response {
    let size = Vec2::new(ui.available_width(), NAV_ROW_H);
    let (rect, response) = ui.allocate_exact_size(size, nav_sense(enabled));
    let colors = nav_colors(d.theme, response.hovered(), open, enabled);
    // Background, icon and label
    ui.painter().rect_filled(rect, 4.0, colors.fill);
    nav_icon(id).image(16.0).tint(colors.text).paint_at(
        ui,
        Rect::from_min_size(rect.min + Vec2::new(8.0, 7.0), Vec2::splat(16.0)),
    );
    ui.painter().text(
        rect.left_center() + Vec2::new(32.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        colors.text,
    );
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, enabled, label));
    a11y::annotate(ui.ctx(), &response, &aid(&["main", "nav", id]));
    a11y::set_expanded(ui.ctx(), &response, open);
    response
}

/// Colours of a navigation button.
struct NavColors {
    fill: egui::Color32,
    text: egui::Color32,
}

/// The fill and text colour of a navigation button.
fn nav_colors(theme: &Theme, hovered: bool, open: bool, enabled: bool) -> NavColors {
    let p = theme.palette();
    // Open and hovered buttons get the hover fill; disabled ones the disabled text
    let fill = if (hovered || open) && enabled {
        p.control_hover
    } else {
        egui::Color32::TRANSPARENT
    };
    // Choose by the condition for nav colors
    let text = if enabled { p.text } else { p.text_disabled };
    NavColors { fill, text }
}

/// Disabled buttons only hover.
fn nav_sense(enabled: bool) -> Sense {
    // Choose by the condition for nav sense
    if enabled { Sense::click() } else { Sense::hover() }
}

/// The glyph of a navigation entry.
fn nav_icon(id: &str) -> Icon {
    // Known entries by id; every other entry is a settings-like command
    match id {
        "capture" => Icon::Camera,
        "upload" => Icon::CloudUpload,
        "workflows" => Icon::ListChecks,
        "tools" => Icon::Wrench,
        "after-capture" => Icon::ImageUp,
        "after-upload" => Icon::CloudUpload,
        "destinations" => Icon::Server,
        "about" => Icon::Info,
        "debug" => Icon::Bug,
        _ => Icon::Settings,
    }
}

/// The window title, with the average progress while uploads run.
fn window_title(data: &MainData) -> String {
    let progress: Vec<Option<f64>> = data.tasks.iter().map(|t| t.progress.map(f64::from)).collect();
    let average = sx_menu_model::average_progress(&progress);
    sx_menu_model::main_window_title(average.map(f64::from))
}

/// The theme glyph: the theme shown now.
fn theme_icon(dark: bool) -> Icon {
    // Choose by the condition for theme icon
    if dark { Icon::Moon } else { Icon::Sun }
}

/// The label of a menu node.
fn nav_label(i18n: &I18n, label: &str, literal: bool, args: Option<&sx_menu_model::LabelArgs>) -> String {
    super::popup::label_text(i18n, label, literal, args)
}

/// Queues the settings of a theme toggle.
fn push_theme(out: &mut Vec<Action>, dark: bool) {
    // In the order the original writes them
    for (path, value) in next_theme_settings(dark) {
        out.push(Action::SetSetting {
            path: path.to_owned(),
            value,
        });
    }
}

/// Flips the pin and reports it.
fn toggle_topmost(state: &mut MainState, out: &mut Vec<Action>) {
    state.topmost = !state.topmost;
    out.push(Action::Topmost(state.topmost));
}

/// A click on a plain navigation entry.
fn pick_nav_item(state: &mut MainState, out: &mut Vec<Action>, action: &sx_menu_model::MenuAction) {
    state.close_popups();
    out.push(Action::Menu(action.clone()));
}

/// The refresh action when the capture popup just opened.
fn refresh_on_open(
    before: Option<&super::state::NavPopup>,
    after: Option<&super::state::NavPopup>,
) -> Option<Action> {
    let opened = after?;
    // Only a change of popup counts, and only the capture popup has lists that go stale
    if before.map(|p| &p.nav) == Some(&opened.nav) || opened.nav != "capture" {
        return None;
    }
    Some(Action::RefreshMenu(opened.nav.clone()))
}

/// The modifiers of a click (Cmd on macOS is the command key).
pub fn click_modifiers(ctx: &Context) -> ClickModifiers {
    ctx.input(|i| {
        // The modifiers the button event carried win over the frame's keyboard state
        let held = i
            .events
            .iter()
            .rev()
            // Pick the modifiers of the newest button event
            .find_map(|e| {
                // Only button events carry them
                if let egui::Event::PointerButton { modifiers, .. } = e {
                    Some(*modifiers)
                } else {
                    None
                }
            })
            .unwrap_or(i.modifiers);
        ClickModifiers {
            // Cmd on macOS and Ctrl elsewhere both extend the selection
            ctrl: held.command || held.ctrl,
            shift: held.shift,
        }
    })
}

/// The thumbnail click action of a click (single or double).
pub fn click_action(d: &Draw<'_>, id: &str, double: bool) -> Option<Action> {
    let action = thumbnail_action(d.data.application.as_ref(), double)?;
    Some(super::events::task_action(action, &[id.to_owned()]))
}

/// The rows of a task menu.
pub fn task_menu_rows(d: &Draw<'_>, ids: &[String]) -> Vec<PopupRow> {
    super::popup::rows_of_task_menu(&(d.task_menu)(ids))
}
