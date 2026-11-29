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
/// Width the bar wraps at.
const WIDTH: f32 = 420.0;
/// Side of a button.
const BUTTON: f32 = 32.0;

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

/// The bar's frame and rows.
// The bar is a rounded dark frame holding the wrapped buttons
fn render_bar(ui: &mut Ui, view: &ToolbarView) -> Option<ToolbarCommand> {
    // Frame, width cap and wrapping row keep the bar compact
    let mut command = None;
    egui::Frame::new()
        .fill(BAR)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(4.0)
        .show(ui, |ui| {
            // A bar never exceeds the display (16 pt of margin) so a small display wraps it
            ui.set_max_width(WIDTH.min(view.width - 16.0));
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            ui.horizontal_wrapped(|ui| {
                command = render_buttons(ui, view);
            });
        });
    command
}

/// The buttons in order: region, tools, undo, confirm, cancel.
// Buttons are ordered region, tools, undo, confirm, cancel; the first click wins
fn render_buttons(ui: &mut Ui, view: &ToolbarView) -> Option<ToolbarCommand> {
    // Region button, tools, then undo/confirm/cancel
    let mut command = None;
    let region = render_button(
        ui,
        Icon::Scan,
        "region-tool-region",
        "Rectangle region (Tab)",
        view.active.is_none(),
        true,
    );
    command = command.or_else(|| region.clicked().then_some(ToolbarCommand::Region));
    // A thin divider sets the region button apart from the tools
    ui.add(egui::Separator::default().vertical().spacing(2.0));
    // One button per capture-time tool, the pressed one in accent
    for tool in annotation_tools() {
        let id = format!("region-tool-{}", tool.name().to_lowercase());
        let pressed = view.active == Some(tool);
        let response = render_button(ui, tool_icon(tool), &id, tool.name(), pressed, true);
        command = command.or_else(|| response.clicked().then_some(ToolbarCommand::Tool(tool)));
    }
    // A second divider sets undo and the end buttons apart from the tools
    ui.add(egui::Separator::default().vertical().spacing(2.0));
    let undo = render_button(
        ui,
        Icon::Undo2,
        "region-undo",
        "Undo (Ctrl+Z)",
        false,
        view.can_undo,
    );
    let confirm = render_button(ui, Icon::Check, "region-confirm", "Confirm (Enter)", false, true);
    let cancel = render_button(ui, Icon::X, "region-cancel", "Cancel (Esc)", false, true);
    command = command.or_else(|| (undo.clicked() && view.can_undo).then_some(ToolbarCommand::Undo));
    command = command.or_else(|| confirm.clicked().then_some(ToolbarCommand::Confirm));
    command.or_else(|| cancel.clicked().then_some(ToolbarCommand::Cancel))
}

/// One 32 px button: accent when pressed, dimmed when disabled.
// A square icon button: fill shows pressed/hover, the tint shows enabled
fn render_button(ui: &mut Ui, icon: Icon, id: &str, label: &str, pressed: bool, enabled: bool) -> Response {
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
