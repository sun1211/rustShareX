//! Drawing of the editor screens. Every branch is one `render_*` call (convention §8); decisions are in `model`.

use super::bars::{BarAction, BarsView};
use super::bars_render::{BarDraw, render_bottom, render_dialogs, render_options, render_toolbar};
use super::model::{EditorView, MenuRow};
use super::panels_render::render_panels;
use crate::session::{ExitAnswer, Screen};
use egui::{Pos2, Rect, Response, TextureHandle, Ui, Vec2};
use sx_kernel::i18n::I18n;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    DialogButton, ImageCanvasSpec, MenuEntry as KitEntry, MenuItem, MenuKind, MessageDialogSpec, MessageKind,
    context_menu, image_canvas, message_dialog, status_bar,
};

/// What the user asked for this frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// An action of the start screen or the New image dialog.
    Start(super::start::StartAction),
    /// A context menu command.
    Menu(&'static str),
    /// An answer of the exit confirmation.
    Exit(ExitAnswer),
}

/// What a frame drew and reported.
#[derive(Debug, Default)]
pub struct Frame {
    /// What the user asked for.
    pub actions: Vec<Action>,
    /// What the user did on the bars and dialogs.
    pub bar_actions: Vec<BarAction>,
    /// The canvas rectangle and its response, when the editor screen drew one.
    pub canvas: Option<(Rect, Response)>,
}

/// What a frame draws from.
pub struct Draw<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
    /// The screen's data.
    pub view: &'a EditorView,
    /// The picture's texture, once uploaded.
    pub texture: Option<&'a TextureHandle>,
    /// The toolbars and dialogs; `None` draws the canvas alone.
    pub bars: Option<&'a BarsView>,
}

/// Draws the screen the view names.
pub fn show_editor(ui: &mut Ui, draw: &Draw<'_>) -> Frame {
    let mut frame = Frame::default();
    // One screen per state
    match draw.view.screen {
        Screen::Start => render_start(ui, draw, &mut frame),
        Screen::Editor => render_editor(ui, draw, &mut frame),
    }
    // `if let Some(new_image) = &draw.view.start.new_image`: decided here
    if let Some(new_image) = &draw.view.start.new_image {
        super::start_render::render_new_image(ui.ctx(), draw, new_image, &mut frame);
    }
    // The exit confirmation floats above either screen
    if draw.view.exit_dialog {
        render_exit_dialog(ui, draw, &mut frame);
    }
    frame
}

/// S-ED-02: nothing opened yet.
fn render_start(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    super::start_render::render_start_screen(ui, draw, &draw.view.start, frame);
}

/// S-ED-01: the canvas over a status bar.
fn render_editor(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    egui::Panel::bottom("editor-status").show(ui, |ui| render_status(ui, draw));
    // The bars frame the canvas when the host supplies them
    if let Some(bars) = draw.bars {
        render_bars(ui, draw, bars, frame);
    }
    render_canvas(ui, draw, frame);
}

/// The toolbar and options on top, the bottom bar above the status line, the dialogs floating.
fn render_bars(ui: &mut Ui, draw: &Draw<'_>, bars: &BarsView, frame: &mut Frame) {
    // Steps of `render_bars`, in order
    let bar = BarDraw {
        theme: draw.theme,
        i18n: draw.i18n,
        view: bars,
    };
    egui::Panel::top("editor-toolbar").show(ui, |ui| {
        render_toolbar(ui, &bar, &mut frame.bar_actions);
        render_options(ui, &bar, &mut frame.bar_actions);
    });
    egui::Panel::bottom("editor-bottom-bar").show(ui, |ui| render_bottom(ui, &bar, &mut frame.bar_actions));
    // `if let Some(panels) = &bars.panels`: decided here
    if let Some(panels) = &bars.panels {
        render_panels(ui, &bar, panels, &mut frame.bar_actions);
    }
    render_dialogs(ui.ctx(), &bar, &mut frame.bar_actions);
}

/// The zoom and the picture size.
fn render_status(ui: &mut Ui, draw: &Draw<'_>) {
    status_bar(
        ui,
        draw.theme,
        "editor-status",
        &[&draw.view.zoom_text, &draw.view.size_text],
    );
}

/// The picture with its handles, and the context menu on it.
fn render_canvas(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    // The picture, its handles and the menu share the canvas response
    let view = draw.view;
    let markers: Vec<Pos2> = view
        .handles
        .iter()
        .map(|h| Pos2::new(h.0 as f32, h.1 as f32))
        .collect();
    let spec = ImageCanvasSpec {
        texture: draw.texture,
        image_size: Vec2::new(view.image_size.0 as f32, view.image_size.1 as f32),
        zoom: view.zoom as f32,
        offset: Vec2::new(view.offset.0 as f32, view.offset.1 as f32),
        markers: &markers,
        label: &draw.i18n.tr("editor-canvas"),
    };
    let out = image_canvas(ui, draw.theme, "editor-canvas", &spec);
    render_menu(draw, &out.response, frame);
    frame.canvas = Some((out.rect, out.response));
}

/// The context menu of the canvas; a pick becomes an action.
fn render_menu(draw: &Draw<'_>, canvas: &Response, frame: &mut Frame) {
    let labels: Vec<String> = draw
        .view
        .menu
        .iter()
        .map(|row| draw.i18n.tr(row.label_key))
        .collect();
    let entries: Vec<KitEntry<'_>> = draw
        .view
        .menu
        .iter()
        .zip(&labels)
        .map(|(row, label)| entry_of(row, label))
        .collect();
    // A picked row is reported by its position
    if let Some(index) = context_menu(canvas, draw.theme, "editor-menu", &entries) {
        frame.actions.push(Action::Menu(draw.view.menu[index].id));
    }
}

/// A row of the kit's menu.
fn entry_of<'a>(row: &'a MenuRow, label: &'a str) -> KitEntry<'a> {
    // A divider or a command
    if row.separator {
        return KitEntry::Separator;
    }
    KitEntry::Item(MenuItem {
        id: row.id,
        label,
        icon: None,
        shortcut: Some(row.shortcut.as_str()).filter(|s| !s.is_empty()),
        kind: MenuKind::Normal,
        enabled: !row.disabled,
    })
}

/// S-ED-04: unsaved changes on leaving.
fn render_exit_dialog(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    let (cancel, no, yes) = (
        draw.i18n.tr("editor-exit-cancel"),
        draw.i18n.tr("editor-exit-no"),
        draw.i18n.tr("editor-exit-yes"),
    );
    let buttons = [
        DialogButton {
            id: "editor-exit-cancel",
            label: &cancel,
            primary: false,
        },
        DialogButton {
            id: "editor-exit-no",
            label: &no,
            primary: false,
        },
        DialogButton {
            id: "editor-exit-yes",
            label: &yes,
            primary: true,
        },
    ];
    let spec = MessageDialogSpec {
        id: "s-ed-04",
        title: &draw.i18n.tr("editor-exit-title"),
        message: &draw.i18n.tr("editor-exit-message"),
        kind: MessageKind::Warning,
        buttons: &buttons,
        default: 2,
        cancel: Some(0),
    };
    // The answers in button order
    if let Some(index) = message_dialog(ui.ctx(), draw.theme, &spec) {
        frame.actions.push(Action::Exit(
            [ExitAnswer::Cancel, ExitAnswer::No, ExitAnswer::Yes][index],
        ));
    }
}
