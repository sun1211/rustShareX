//! Drawing of the editor screens. Every branch is one `render_*` call (convention §8); decisions are in `model`.

use super::bars::{BarAction, BarsView};
use super::bars_render::{BarDraw, render_bottom, render_dialogs, render_options, render_toolbar};
use super::model::{EditorView, MenuRow};
use super::panels_render::render_panels;
use crate::session::{ExitAnswer, Screen};
use egui::{Pos2, Rect, Response, TextureHandle, Ui, Vec2};
use sx_kernel::i18n::I18n;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, ConfirmButton, ConfirmSpec, ImageCanvasSpec, MenuEntry as KitEntry, MenuItem, MenuKind,
    TileTone, confirm_dialog, context_menu, floating_bar, image_canvas,
};

/// Gap between the canvas edge and a floating bar.
const FLOAT_MARGIN: f32 = 12.0;

/// Gap between the toolbar pill and the options pill.
const FLOAT_GAP: f32 = 8.0;

/// Height of the bottom pill (a 32 px row plus its margins and stroke).
const BOTTOM_BAR_H: f32 = 46.0;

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

/// S-ED-01: the canvas with floating bars.
fn render_editor(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    // The side panels take their space before the canvas fills the rest
    render_side_panels(ui, draw, frame);
    render_canvas(ui, draw, frame);
    render_floating_bars(ui, draw, frame);
}

/// The side panels, when the host supplies the bars and one is open.
fn render_side_panels(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    // Without bars or an open panel there is nothing to draw
    let Some((bars, panels)) = draw.bars.and_then(|bars| bars.panels.as_ref().map(|p| (bars, p))) else {
        return;
    };
    render_panels(ui, &bar_draw(draw, bars), panels, &mut frame.bar_actions);
}

/// The bars float over the canvas when the host supplies them.
fn render_floating_bars(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    // The canvas rectangle places them
    let (Some(bars), Some((rect, _))) = (draw.bars, &frame.canvas) else {
        return;
    };
    let rect = *rect;
    render_bars(ui, draw, bars, rect, frame);
}

/// What the bars draw from.
fn bar_draw<'a>(draw: &Draw<'a>, bars: &'a BarsView) -> BarDraw<'a> {
    BarDraw {
        theme: draw.theme,
        i18n: draw.i18n,
        view: bars,
    }
}

/// The toolbar and the options pill on top, the bottom pill, the dialogs floating.
fn render_bars(ui: &mut Ui, draw: &Draw<'_>, bars: &BarsView, canvas: Rect, frame: &mut Frame) {
    // Steps of `render_bars`, in order
    let bar = bar_draw(draw, bars);
    // The widest a bar may grow: the canvas less its margins
    let width = canvas.width() - 2.0 * FLOAT_MARGIN;
    let top = Pos2::new(canvas.center().x, canvas.min.y + FLOAT_MARGIN);
    let toolbar = floating_bar(ui, draw.theme, "editor-toolbar", top, width, |ui| {
        render_toolbar(ui, &bar, &mut frame.bar_actions);
    });
    // The options pill sits under the toolbar pill
    let options_top = Pos2::new(top.x, toolbar.max.y + FLOAT_GAP);
    floating_bar(ui, draw.theme, "editor-options", options_top, width, |ui| {
        render_options(ui, &bar, &mut frame.bar_actions);
    });
    let bottom = Pos2::new(canvas.center().x, canvas.max.y - FLOAT_MARGIN - BOTTOM_BAR_H);
    floating_bar(ui, draw.theme, "editor-bottom-bar", bottom, width, |ui| {
        render_bottom(ui, &bar, &mut frame.bar_actions);
    });
    render_dialogs(ui.ctx(), &bar, &mut frame.bar_actions);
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
    render_text_box(ui, draw, out.rect);
    render_menu(draw, &out.response, frame);
    frame.canvas = Some((out.rect, out.response));
}

/// The outline of the box that is being drawn with the Text tool.
fn render_text_box(ui: &Ui, draw: &Draw<'_>, canvas: Rect) {
    // Only while the drag lasts; the text input takes over on the release
    let Some(corners) = draw.view.text_box else {
        return;
    };
    let [a, b] = corners.map(|(x, y)| canvas.min + Vec2::new(x as f32, y as f32));
    ui.painter_at(canvas).rect_stroke(
        Rect::from_two_pos(a, b),
        0.0,
        egui::Stroke::new(1.0, draw.theme.accent.start),
        egui::StrokeKind::Inside,
    );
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
        ConfirmButton {
            id: "editor-exit-cancel",
            label: &cancel,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: "editor-exit-no",
            label: &no,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: "editor-exit-yes",
            label: &yes,
            variant: ButtonVariant::Primary,
            icon: None,
        },
    ];
    // `ExitConfirmation`: 480 wide, a warning tile, a muted 14 px message, Escape answers Cancel, and the card (not Yes) has the
    // focus when it opens, so Enter does nothing until a button is focused
    let spec = ConfirmSpec {
        id: "s-ed-04",
        title: &draw.i18n.tr("editor-exit-title"),
        message: &draw.i18n.tr("editor-exit-message"),
        icon: Icon::TriangleAlert,
        tone: TileTone::Warning,
        width: 480.0,
        size: 14.0,
        muted: true,
        buttons: &buttons,
        cancel: Some(0),
        focus: None,
    };
    // The answers in button order
    if let Some(index) = confirm_dialog(ui.ctx(), draw.theme, &spec) {
        frame.actions.push(Action::Exit(
            [ExitAnswer::Cancel, ExitAnswer::No, ExitAnswer::Yes][index],
        ));
    }
}
