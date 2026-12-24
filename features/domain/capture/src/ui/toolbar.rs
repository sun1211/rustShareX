//! The capture toolbar of the region overlay (S-CAP-01; original `AnnotationToolbar`): a leading "Rectangle region" button, the
//! capture-time annotation tools, undo, confirm and cancel. Ported from `$TS annotation-toolbar.tsx` (dark bar, 32 px buttons,
//! accent for the pressed one). Nothing here decides: the host passes what to show and receives the pressed command.

use crate::overlay::annotate::{ToolbarPosition, annotation_tools};
use egui::{Align2, Area, Color32, CornerRadius, Id, Order, Rect, Response, Sense, Stroke, Ui, Vec2, pos2};
use sx_editor_core::EditorTool;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;

/// The bar's background (`rgba(15, 16, 20, 0.88)`).
const BAR: Color32 = Color32::from_rgba_premultiplied(13, 14, 18, 224);
/// The pressed button (`#09AAFF`).
const ACCENT: Color32 = Color32::from_rgb(0x09, 0xAA, 0xFF);
/// Side of a button.
const BUTTON: f32 = 32.0;
/// Room between two things of a row and between two rows (`gap: 4px`).
const GAP: f32 = 4.0;
/// Room between the frame and the buttons (`padding: 4px`).
const PAD: f32 = 4.0;
/// Width of the line between groups: one point of line and two of room on each side.
const LINE: f32 = 5.0;
/// Room the bar leaves to the display's edges together (`max-width: calc(100% - 16px)`).
const EDGES: f32 = 16.0;

/// What the user pressed on the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarCommand {
    /// Back to the rectangle-region tool.
    Region,
    /// A drawing tool.
    Tool(EditorTool),
    /// Undo the last annotation.
    Undo,
    /// Capture the selection (or the whole display).
    Confirm,
    /// Cancel the capture.
    Cancel,
}

/// What the bar shows.
#[derive(Debug, Clone, Copy)]
pub struct ToolbarView {
    /// The drawing tools are offered; without them the bar only confirms or cancels.
    pub tools: bool,
    /// The pressed drawing tool; `None` while the rectangle-region tool is active.
    pub active: Option<EditorTool>,
    /// Undo is dimmed without something to undo.
    pub can_undo: bool,
    /// Where the bar sits, in display-local points.
    pub position: ToolbarPosition,
    /// The display's height in points, to anchor a bottom offset.
    pub height: f32,
    /// The display's width in points, so the bar wraps inside it.
    pub width: f32,
    /// While a selection or shape is dragged the bar lets the pointer through.
    pub pass_through: bool,
}

/// The lucide icon of a capture-time tool.
fn tool_icon(tool: EditorTool) -> Icon {
    match tool {
        EditorTool::Rectangle => Icon::Square,
        EditorTool::Ellipse => Icon::Circle,
        EditorTool::Arrow => Icon::ArrowRight,
        EditorTool::Line => Icon::Minus,
        EditorTool::Freehand => Icon::Pencil,
        EditorTool::Text => Icon::Type,
        EditorTool::Step => Icon::Hash,
        EditorTool::Blur => Icon::Droplet,
        EditorTool::Pixelate => Icon::Grid2x2,
        EditorTool::Highlight => Icon::Highlighter,
        // The other tools are not offered at capture time; the pointer stands in
        EditorTool::Select
        | EditorTool::SpeechBalloon
        | EditorTool::Image
        | EditorTool::Emoji
        | EditorTool::Cursor
        | EditorTool::SmartEraser
        | EditorTool::Magnify
        | EditorTool::Spotlight
        | EditorTool::Crop
        | EditorTool::CutOut => Icon::MousePointer2,
    }
}

/// Draws the bar and returns the command pressed this frame plus the bar's rectangle (to keep its clicks from the overlay).
pub fn render_toolbar(ui: &mut Ui, view: &ToolbarView) -> (Option<ToolbarCommand>, Rect) {
    // Anchored by its top edge under the selection, or by its bottom edge so a bar that wraps grows upwards
    let (pivot, y) = match view.position.top {
        Some(t) => (Align2::LEFT_TOP, t as f32),
        None => (
            Align2::LEFT_BOTTOM,
            view.height - view.position.bottom.unwrap_or(12.0) as f32,
        ),
    };
    let anchor = pos2(view.position.left as f32, y);
    let mut command = None;
    let area = Area::new(Id::unique("region-toolbar"))
        .order(Order::Foreground)
        .fixed_pos(anchor)
        .pivot(pivot)
        .interactable(!view.pass_through)
        .show(ui.ctx(), |ui| {
            command = render_bar(ui, view);
        });
    (command, area.response.rect)
}

/// One button of the bar.
struct Button {
    /// What a press asks for.
    command: ToolbarCommand,
    /// Its glyph.
    icon: Icon,
    /// Its author id.
    id: String,
    /// Its tooltip and name.
    label: &'static str,
    /// Drawn in the accent.
    pressed: bool,
    /// Dimmed and dead when not.
    enabled: bool,
}

/// One thing on the bar.
enum Item {
    /// A button.
    Button(Button),
    /// The thin line between two groups.
    Line,
}

/// A button that is never dimmed or pressed, the undo and end buttons.
fn plain_button(command: ToolbarCommand, icon: Icon, id: &str, label: &'static str) -> Button {
    Button {
        command,
        icon,
        id: id.to_owned(),
        label,
        pressed: false,
        enabled: true,
    }
}

/// The bar's things in the old order: region, line, the tools, line, undo, confirm, cancel.
fn get_items(view: &ToolbarView) -> Vec<Item> {
    let region = Button {
        pressed: view.active.is_none(),
        ..plain_button(
            ToolbarCommand::Region,
            Icon::Scan,
            "region-tool-region",
            "Rectangle region (Tab)",
        )
    };
    let mut items = vec![Item::Button(region), Item::Line];
    // One button per capture-time tool, the pressed one in accent
    items.extend(annotation_tools().into_iter().map(|tool| {
        Item::Button(Button {
            command: ToolbarCommand::Tool(tool),
            icon: tool_icon(tool),
            id: format!("region-tool-{}", tool.name().to_lowercase()),
            label: tool.name(),
            pressed: view.active == Some(tool),
            enabled: true,
        })
    }));
    let undo = Button {
        enabled: view.can_undo,
        ..plain_button(ToolbarCommand::Undo, Icon::Undo2, "region-undo", "Undo (Ctrl+Z)")
    };
    items.extend([Item::Line, Item::Button(undo)]);
    // Only the end buttons
    if !view.tools {
        items.clear();
    }
    items.extend([
        Item::Button(plain_button(
            ToolbarCommand::Confirm,
            Icon::Check,
            "region-confirm",
            "Confirm (Enter)",
        )),
        Item::Button(plain_button(
            ToolbarCommand::Cancel,
            Icon::X,
            "region-cancel",
            "Cancel (Esc)",
        )),
    ]);
    items
}

/// The room one thing takes in a row.
fn get_width(item: &Item) -> f32 {
    // A line is narrow, a button square
    match item {
        Item::Button(_) => BUTTON,
        Item::Line => LINE,
    }
}

/// Which things share a row of `limit` points, and how wide each row is (a wrapping flex bar).
fn get_rows(widths: &[f32], limit: f32) -> Vec<(std::ops::Range<usize>, f32)> {
    let mut rows: Vec<(std::ops::Range<usize>, f32)> = Vec::new();
    // Each thing joins the last row while it fits, else it starts the next
    for (index, width) in widths.iter().enumerate() {
        // The last row with room for one more grows
        if let Some((range, used)) = rows.last_mut()
            && *used + GAP + width <= limit
        {
            range.end = index + 1;
            *used += GAP + width;
            continue;
        }
        rows.push((index..index + 1, *width));
    }
    rows
}

/// The bar's frame and its centred rows.
// The bar is a rounded dark frame; a bar that fits one row is as wide as its buttons, a wrapped one as wide as allowed
fn render_bar(ui: &mut Ui, view: &ToolbarView) -> Option<ToolbarCommand> {
    // Lay the things into rows first, then draw each row in the middle
    let items = get_items(view);
    let widths: Vec<f32> = items.iter().map(get_width).collect();
    let limit = view.width - EDGES - 2.0 * PAD;
    let rows = get_rows(&widths, limit);
    let content = get_content_width(&rows, limit);
    let mut command = None;
    egui::Frame::new()
        .fill(BAR)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(PAD)
        .show(ui, |ui| {
            ui.set_width(content);
            ui.spacing_mut().item_spacing = Vec2::splat(GAP);
            // A row is as high as its buttons, whatever height the app's theme gives other rows
            ui.spacing_mut().interact_size.y = BUTTON;
            // One line of buttons per row, the first press wins
            for (range, used) in rows {
                let pressed = render_row(ui, &items[range], (content - used) / 2.0);
                command = command.or(pressed);
            }
        });
    command
}

/// How wide the inside of the bar is: the whole limit once it wraps, else its one row.
fn get_content_width(rows: &[(std::ops::Range<usize>, f32)], limit: f32) -> f32 {
    // A single row keeps its own width
    match rows {
        [(_, used)] => *used,
        _ => limit,
    }
}

/// One row, pushed `lead` points to the right so that it is centred.
fn render_row(ui: &mut Ui, items: &[Item], lead: f32) -> Option<ToolbarCommand> {
    let mut command = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        ui.add_space(lead);
        // Left to right, the pressed one is told
        for item in items {
            command = command.or(render_item(ui, item));
        }
    });
    command
}

/// One thing of a row.
fn render_item(ui: &mut Ui, item: &Item) -> Option<ToolbarCommand> {
    // A line says nothing, a button its command
    match item {
        Item::Button(button) => render_button(ui, button)
            .clicked()
            .then_some(button.command)
            .filter(|_| button.enabled),
        Item::Line => render_line(ui),
    }
}

/// The thin upright line between two groups.
fn render_line(ui: &mut Ui) -> Option<ToolbarCommand> {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(LINE, BUTTON), Sense::hover());
    // A quarter-white point of line, four points short of the row at both ends
    ui.painter().vline(
        rect.center().x,
        rect.y_range().shrink(4.0),
        Stroke::new(1.0, Color32::from_white_alpha(64)),
    );
    None
}

/// One 32 px button: accent when pressed, dimmed when disabled.
// A square icon button: fill shows pressed/hover, the tint shows enabled
fn render_button(ui: &mut Ui, button: &Button) -> Response {
    let Button {
        icon,
        ref id,
        label,
        pressed,
        enabled,
        ..
    } = *button;
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(BUTTON), Sense::click());
    let hovered = response.hovered() && enabled;
    // Pressed buttons use the accent, hovered ones a light veil
    let fill = if pressed {
        ACCENT
    } else if hovered {
        Color32::from_white_alpha(30)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(6),
        fill,
        Stroke::NONE,
        egui::StrokeKind::Inside,
    );
    // Disabled buttons are dimmed
    let tint = if enabled {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(90)
    };
    let glyph = Rect::from_center_size(rect.center(), Vec2::splat(18.0));
    icon.image(18.0).tint(tint).paint_at(ui, glyph);
    let response = response.on_hover_text(label);
    a11y::annotate(ui.ctx(), &response, id);
    a11y::set_label(ui.ctx(), &response, label);
    a11y::set_selected(ui.ctx(), &response, pressed);
    response
}
