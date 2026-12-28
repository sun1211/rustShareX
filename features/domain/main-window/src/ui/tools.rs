//! The Tools flyout (S-SHELL-03): a titled popover with the tool categories as two-column lists.
//!
//! Original: `MainWindow` tools grid (`BuildGridMenu`). Ported from: `$TS packages/ui-dom/src/main-window/navigation.tsx`
//! (`ToolsFlyout`) and `menu-icons.ts` (`TOOL_ICONS`). One `render_*` call per branch; the icon table is data.

use super::events::{Action, menu_action_of};
use super::render::{Draw, aid};
use super::state::MainState;
use egui::{
    Align, Align2, Area, Frame, Id, Layout, Margin, Order, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2,
    WidgetInfo, accesskit,
};
use sx_menu_model::{MenuAction, MenuItem, MenuNode, Submenu, tool_of_item_id};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{H_SM, RADIUS_LG, SPACE_8, SPACE_10, SPACE_16};
use sx_ui_kit::widgets::{ButtonSpec, ButtonVariant, ToggleKind, button_ex, classic_scroll_area, toggle};

/// Width of the flyout.
const FLYOUT_W: f32 = 640.0;
/// The most of the window's height the flyout takes (`max-height: 80vh`).
const FLYOUT_MAX_HEIGHT: f32 = 0.8;
/// Height of one tool row (`.tool-btn` is 34 px).
const TOOL_ROW_H: f32 = 34.0;
/// Space between two tool rows (`gap: 2px`), so the rows are 36 px apart.
const TOOL_ROW_GAP: f32 = 2.0;
/// The area the flyout is drawn in.
pub(super) const FLYOUT_AREA: &str = "main-tools-flyout";
/// Space between the flyout and the window edges.
pub(super) const EDGE: f32 = 8.0;
/// Left space of a tool row before its icon (`.tool-btn`: a 1 px border and 10 px of padding).
const TOOL_ICON_X: f32 = 11.0;
/// Left space of a tool row before its label: the icon (16 px) and the 10 px gap after it.
const TOOL_LABEL_X: f32 = 37.0;
/// Space between the two columns of tools (`.sx-tool-grid { gap: 2px 8px }`).
const TOOL_COL_GAP: f32 = 8.0;
/// Height of the title row: the 28 px edit button.
const HEADER_H: f32 = 28.0;
/// Space under the title row (`.mb8`).
const HEADER_GAP: f32 = 8.0;
/// Space above a category caption (`.tool-cat { margin: 10px 0 4px }`; measured in the old picture, the caption text sits 2 px
/// higher than a 16 px row after a 10 px margin puts it, so 8 above and 6 below keep the rows where they are).
const CAPTION_TOP: f32 = 8.0;
/// Height of a category caption row.
const CAPTION_H: f32 = 16.0;
/// Space between a category caption and its first row.
const CAPTION_BOTTOM: f32 = 6.0;

/// The glyph of a tool by the name behind its item id (`job:ColorPicker`, `tool:VideoPlayer`); the wrench otherwise.
pub fn tool_icon(item_id: &str) -> Icon {
    let name = item_id.rsplit(':').next().unwrap_or(item_id);
    // One glyph per tool of the design (`menu-icons.ts`)
    match name {
        "ColorPicker" => Icon::Pipette,
        "MouseHighlighter" => Icon::MousePointerClick,
        "PinToScreen" => Icon::Pin,
        "Ruler" => Icon::Ruler,
        "ScreenColorPicker" => Icon::ScanEye,
        "BackgroundRemover" => Icon::Wallpaper,
        "IconConverter" => Icon::FileImage,
        "ImageBeautifier" => Icon::Sparkles,
        "ImageCombiner" => Icon::Combine,
        "ImageComparer" => Icon::Columns2,
        "ImageConverter" => Icon::Repeat,
        "ImageEditor" => Icon::Image,
        "ImageEffects" => Icon::WandSparkles,
        "ImageResizer" => Icon::Maximize2,
        "ImageSplitter" => Icon::Grid2x2,
        "ImageThumbnailer" => Icon::Images,
        "ImageViewer" => Icon::Eye,
        "ImageWatermark" => Icon::Stamp,
        "AnimatedGifMaker" => Icon::Film,
        "AnimatedGifTrimmer" => Icon::Scissors,
        "VideoConverter" => Icon::Video,
        "VideoPlayer" => Icon::CirclePlay,
        "VideoThumbnailer" => Icon::GalleryHorizontal,
        "VideoTrimmer" => Icon::Clapperboard,
        "AnalyzeImage" => Icon::ScanSearch,
        "HashCheck" => Icon::Hash,
        "IndexFolder" => Icon::FolderTree,
        "Metadata" => Icon::FileSearch,
        "OCR" => Icon::ScanText,
        "QRCode" => Icon::QrCode,
        "RemoteStorageBrowser" => Icon::HardDrive,
        "BorderlessWindow" => Icon::AppWindow,
        "ClipboardViewer" => Icon::ClipboardList,
        "InspectWindow" => Icon::Crosshair,
        "MonitorTest" => Icon::MonitorCheck,
        "NetworkMonitor" => Icon::Activity,
        _ => Icon::Wrench,
    }
}

/// The edit button's glyph and label key: "Edit tools" or "Finish editing".
fn edit_button_text(editing: bool) -> (Icon, &'static str) {
    // The same button toggles between the two modes
    if editing {
        (Icon::Check, "menu.finishEditingTools")
    } else {
        (Icon::Pencil, "menu.editTools")
    }
}

/// Where the flyout opens: right of the navigation, from the top of the content, at most 80 % of the window high
/// (`.sx-tools-flyout { max-height: 80vh }`).
fn flyout_place(anchor: Pos2, screen: Rect) -> (Pos2, f32) {
    let top = screen.top() + sx_ui_kit::theme::generated::TITLEBAR_H + EDGE;
    let left = (anchor.x + EDGE).min(screen.right() - FLYOUT_W - EDGE).max(EDGE);
    (
        Pos2::new(left, top),
        (screen.height() * FLYOUT_MAX_HEIGHT).max(TOOL_ROW_H),
    )
}

/// The tools flyout: title and edit button, then each category; returns its rect.
pub fn render_tools_flyout(
    ctx: &egui::Context,
    d: &Draw<'_>,
    state: &mut MainState,
    tools: &Submenu,
    anchor: Pos2,
    out: &mut Vec<Action>,
) -> Vec<Rect> {
    let mut picked: Option<String> = None;
    let (pos, max_height) = flyout_place(anchor, ctx.content_rect());
    let p = d.theme.palette();
    let response = Area::new(Id::unique(FLYOUT_AREA))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            // An area offers only its default 400 px of height, so the card is told how high it may grow
            ui.set_max_height(max_height);
            let card = Frame::new()
                .fill(p.bg_elevated)
                .stroke(Stroke::new(1.0, p.border_strong))
                .corner_radius(RADIUS_LG)
                // No margin: the scroll area fills the card, so its bar is at the card's edge and the padding scrolls with the content
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    ui.set_width(FLYOUT_W - 2.0);
                    a11y::describe_unnamed_ui(ui, accesskit::Role::Menu, "s-shell-03");
                    // The card (border included) is at most `max_height` high; its bar is the old window's classic one
                    classic_scroll_area(ui, d.theme, max_height - 2.0, |ui| {
                        // The 16 px padding is part of the scrolled content (`.sx-tools-flyout { padding: 16px; overflow-y: auto }`)
                        Frame::new()
                            .inner_margin(Margin::same(SPACE_16 as i8))
                            .show(ui, |ui| {
                                // The rows are placed by the spaces below, not by egui's own
                                ui.spacing_mut().item_spacing.y = 0.0;
                                render_tools_header(ui, d, state);
                                // Visit each entry for render tools flyout
                                for category in &tools.items {
                                    render_tool_category(
                                        ui,
                                        d,
                                        category,
                                        state.tools_editing,
                                        &mut picked,
                                        out,
                                    );
                                }
                            });
                    });
                    ui.unique_id()
                });
            // The card's rectangle is known only now, so the node gets it here
            a11y::set_bounds(ui.ctx(), card.inner, card.response.rect);
        });
    // A picked tool runs and closes the flyout
    if let Some(id) = &picked {
        super::popups::pick_menu(state, out, menu_action_of(&d.data.menu, id));
    }
    vec![response.response.rect]
}

/// The title and the edit-mode button.
fn render_tools_header(ui: &mut Ui, d: &Draw<'_>, state: &mut MainState) {
    let title = d.i18n.tr("menu.tools");
    let width = ui.available_width();
    // The title and the button share a 28 px row, the button at the right
    ui.allocate_ui_with_layout(
        Vec2::new(width, HEADER_H),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                RichText::new(title)
                    .size(18.0)
                    .family(sx_ui_kit::fonts::weight_family(600))
                    .color(d.theme.palette().text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                render_edit_button(ui, d, state);
            });
        },
    );
    ui.add_space(HEADER_GAP);
}

/// The edit button: its pencil (or check) in front of the label.
fn render_edit_button(ui: &mut Ui, d: &Draw<'_>, state: &mut MainState) {
    let (icon, key) = edit_button_text(state.tools_editing);
    let label = d.i18n.tr(key);
    let spec = ButtonSpec {
        id: "s-main-tools-edit",
        label: &label,
        icon: Some(icon),
        hint: None,
        variant: ButtonVariant::Default,
        active: state.tools_editing,
        enabled: true,
        height: H_SM,
    };
    // A click flips between viewing and editing
    if button_ex(ui, d.theme, &spec).clicked() {
        state.tools_editing = !state.tools_editing;
    }
}

/// One category caption and its tools in two columns.
fn render_tool_category(
    ui: &mut Ui,
    d: &Draw<'_>,
    category: &MenuNode,
    editing: bool,
    picked: &mut Option<String>,
    out: &mut Vec<Action>,
) {
    // Only categories (submenus) hold tools
    let MenuNode::Submenu(sub) = category else {
        return;
    };
    let title = d.i18n.tr(&sub.label).to_uppercase();
    ui.add_space(CAPTION_TOP);
    render_tool_caption(ui, d, &title, &sub.id);
    ui.add_space(CAPTION_BOTTOM);
    let tools: Vec<&MenuItem> = sub
        .items
        .iter()
        // Only listed items are tools; submenus and separators are skipped
        .filter_map(|node| match node {
            MenuNode::Item(item) if is_listed(item, editing) => Some(item),
            MenuNode::Item(_) | MenuNode::Submenu(_) | MenuNode::Separator { .. } => None,
        })
        .collect();
    // Two equal columns with a gap between them
    let cell = Vec2::new((ui.available_width() - TOOL_COL_GAP) / 2.0, TOOL_ROW_H);
    // Two columns: the tools fill row by row, the rows 2 px apart
    for (n, pair) in tools.chunks(2).enumerate() {
        // The rows of the grid are 2 px apart
        if n > 0 {
            ui.add_space(TOOL_ROW_GAP);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = TOOL_COL_GAP;
            // Visit each entry for render tool category
            for tool in pair {
                render_tool(ui, d, tool, cell, editing, picked, out);
            }
        });
    }
}

/// A category's caption: small capitals, then a one-pixel line to the right edge (`.tool-cat` and its `::after`).
fn render_tool_caption(ui: &mut Ui, d: &Draw<'_>, title: &str, id: &str) {
    let p = d.theme.palette();
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        Vec2::new(width, CAPTION_H),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = SPACE_10;
            let caption = ui.label(
                RichText::new(title)
                    .size(11.0)
                    .family(sx_ui_kit::fonts::weight_family(600))
                    .extra_letter_spacing(0.66)
                    .color(p.text_tertiary),
            );
            a11y::annotate(ui.ctx(), &caption, &aid(&["main", "tool", "category", id]));
            // The line takes the rest of the row, centred on it
            let line = ui.available_width().max(0.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(line, 1.0), Sense::hover());
            // The old line is 1 px lower than the centre of the row (a browser puts the half pixel down, egui up)
            ui.painter()
                .rect_filled(rect.translate(Vec2::new(0.0, 1.0)), 0.0, p.separator);
        },
    );
}

/// Whether the flyout lists `item`: a hidden tool shows only while the tools are being edited.
fn is_listed(item: &MenuItem, editing: bool) -> bool {
    // Hidden tools stay out of the grid unless the edit mode offers them back
    editing || !item.hidden
}

/// One tool: a switch while editing, the plain button otherwise.
fn render_tool(
    ui: &mut Ui,
    d: &Draw<'_>,
    item: &MenuItem,
    cell: Vec2,
    editing: bool,
    picked: &mut Option<String>,
    out: &mut Vec<Action>,
) {
    // Editing swaps the button for its switch
    if editing {
        render_tool_switch(ui, d, item, cell, out);
    } else {
        render_tool_button(ui, d, item, cell, picked);
    }
}

/// The edit-mode row of a tool: a switch that shows or hides it; the flyout stays open.
fn render_tool_switch(ui: &mut Ui, d: &Draw<'_>, item: &MenuItem, cell: Vec2, out: &mut Vec<Action>) {
    let label = super::popup::label_text(d.i18n, &item.label, item.literal, item.args.as_ref());
    let mut visible = !item.hidden;
    ui.allocate_ui_with_layout(cell, Layout::left_to_right(Align::Center), |ui| {
        ui.add_space(TOOL_ICON_X);
        // The tool keeps its glyph so the grid reads the same while editing
        ui.add(tool_icon(&item.id).image(16.0).tint(d.theme.accent.start));
        ui.add_space(SPACE_8);
        let response = toggle(
            ui,
            d.theme,
            &aid(&["main", "tool", "switch", &item.id]),
            &label,
            &mut visible,
            ToggleKind::Switch,
            true,
        );
        // A flip asks the settings to hide or show the tool
        if let (true, Some(tool)) = (response.changed(), tool_of_item_id(&item.id)) {
            out.push(Action::Menu(MenuAction::SetToolVisible { tool, visible }));
        }
    });
}

/// Disabled tools only hover; the others click.
fn get_tool_sense(disabled: bool) -> Sense {
    // Disabled tools take no clicks
    if disabled { Sense::hover() } else { Sense::click() }
}

/// The colour of a tool's icon or label: muted when the tool is disabled.
fn get_tool_color(d: &Draw<'_>, disabled: bool, enabled_color: egui::Color32) -> egui::Color32 {
    // Disabled tools share the disabled text colour
    if disabled {
        d.theme.palette().text_disabled
    } else {
        enabled_color
    }
}

/// One tool: accent icon and label across half the flyout.
fn render_tool_button(ui: &mut Ui, d: &Draw<'_>, item: &MenuItem, cell: Vec2, picked: &mut Option<String>) {
    let label = super::popup::label_text(d.i18n, &item.label, item.literal, item.args.as_ref());
    let (rect, response) = ui.allocate_exact_size(cell, get_tool_sense(item.disabled));
    let p = d.theme.palette();
    // Hover raises the fill; disabled tools are muted
    if response.hovered() && !item.disabled {
        ui.painter().rect_filled(rect, 6.0, p.control_hover);
    }
    tool_icon(&item.id)
        .image(16.0)
        .tint(get_tool_color(d, item.disabled, d.theme.accent.start))
        .paint_at(
            ui,
            Rect::from_center_size(
                rect.left_center() + Vec2::new(TOOL_ICON_X + 8.0, 0.0),
                Vec2::splat(16.0),
            ),
        );
    ui.painter().text(
        rect.left_center() + Vec2::new(TOOL_LABEL_X, 0.0),
        Align2::LEFT_CENTER,
        &label,
        egui::FontId::proportional(13.0),
        get_tool_color(d, item.disabled, p.text),
    );
    response.widget_info(|| WidgetInfo::labeled(accesskit::Role::Button, !item.disabled, &label));
    a11y::annotate(ui.ctx(), &response, &aid(&["main", "tool", &item.id]));
    // A click picks the tool
    if response.clicked() {
        *picked = Some(item.id.clone());
    }
}
