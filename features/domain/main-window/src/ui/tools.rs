//! The Tools flyout (S-SHELL-03): a titled popover with the tool categories as two-column lists.
//!
//! Original: `MainWindow` tools grid (`BuildGridMenu`). Ported from: `$TS packages/ui-dom/src/main-window/navigation.tsx`
//! (`ToolsFlyout`) and `menu-icons.ts` (`TOOL_ICONS`). One `render_*` call per branch; the icon table is data.

use super::events::{Action, menu_action_of};
use super::render::{Draw, aid};
use super::state::MainState;
use egui::{
    Align, Align2, Area, Frame, Id, Layout, Margin, Order, Pos2, Rect, RichText, ScrollArea, Sense, Stroke,
    Ui, Vec2, WidgetInfo, accesskit,
};
use sx_menu_model::{MenuAction, MenuItem, MenuNode, Submenu, tool_of_item_id};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::{RADIUS_LG, SPACE_8, SPACE_16};
use sx_ui_kit::widgets::{ButtonVariant, ToggleKind, button, toggle, visible_scroll_bars};

/// Width of the flyout.
const FLYOUT_W: f32 = 640.0;
/// Height of one tool row (`.tool-btn` is 34 px).
const TOOL_ROW_H: f32 = 34.0;
/// Space between two tool rows (`gap: 2px`), so the rows are 36 px apart.
const TOOL_ROW_GAP: f32 = 2.0;
/// Space between the flyout and the window edges.
pub(super) const EDGE: f32 = 8.0;
/// Left space of a tool row before its icon.
const TOOL_ICON_X: f32 = 16.0;
/// Left space of a tool row before its label.
const TOOL_LABEL_X: f32 = 36.0;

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

/// Where the flyout opens: right of the navigation, from the top of the content, as tall as the window allows.
fn flyout_place(anchor: Pos2, screen: Rect) -> (Pos2, f32) {
    let top = screen.top() + sx_ui_kit::theme::generated::TITLEBAR_H + EDGE;
    let left = (anchor.x + EDGE).min(screen.right() - FLYOUT_W - EDGE).max(EDGE);
    (
        Pos2::new(left, top),
        (screen.bottom() - top - EDGE).max(TOOL_ROW_H),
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
    let response = Area::new(Id::unique("main-tools-flyout"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.bg_elevated)
                .stroke(Stroke::new(1.0, p.border_strong))
                .corner_radius(RADIUS_LG)
                .inner_margin(Margin::same(SPACE_16 as i8))
                .show(ui, |ui| {
                    ui.set_width(FLYOUT_W - 2.0 * SPACE_16 - 2.0);
                    a11y::describe_unnamed_ui(ui, accesskit::Role::Menu, "s-shell-03");
                    // The flyout's bar stays on screen while the tools overflow
                    visible_scroll_bars(ui);
                    ScrollArea::vertical()
                        .max_height(max_height - 2.0 * SPACE_16)
                        .show(ui, |ui| {
                            render_tools_header(ui, d, state);
                            // Visit each entry for render tools flyout
                            for category in &tools.items {
                                render_tool_category(ui, d, category, state.tools_editing, &mut picked, out);
                            }
                        });
                });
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
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .size(16.0)
                .strong()
                .color(d.theme.palette().text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (icon, key) = edit_button_text(state.tools_editing);
            let label = d.i18n.tr(key);
            ui.add_space(SPACE_8 / 2.0);
            let response = button(
                ui,
                d.theme,
                "s-main-tools-edit",
                &label,
                ButtonVariant::Default,
                state.tools_editing,
                true,
            );
            icon.image(14.0).tint(d.theme.palette().text).paint_at(
                ui,
                Rect::from_min_size(response.rect.min + Vec2::new(10.0, 9.0), Vec2::splat(14.0)),
            );
            // A click flips between viewing and editing
            if response.clicked() {
                state.tools_editing = !state.tools_editing;
            }
        });
    });
    ui.add_space(SPACE_8);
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
    let caption = ui.label(
        RichText::new(title)
            .size(11.0)
            .strong()
            .color(d.theme.palette().text_tertiary),
    );
    a11y::annotate(ui.ctx(), &caption, &aid(&["main", "tool", "category", &sub.id]));
    ui.add_space(SPACE_8 / 2.0);
    let tools: Vec<&MenuItem> = sub
        .items
        .iter()
        // Only listed items are tools; submenus and separators are skipped
        .filter_map(|node| match node {
            MenuNode::Item(item) if is_listed(item, editing) => Some(item),
            MenuNode::Item(_) | MenuNode::Submenu(_) | MenuNode::Separator { .. } => None,
        })
        .collect();
    // Two columns: the tools fill row by row
    ui.scope(|ui| {
        // The rows of the grid are 2 px apart
        ui.spacing_mut().item_spacing.y = TOOL_ROW_GAP;
        // One grid row per pair of tools
        for pair in tools.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // Visit each entry for render tool category
                for tool in pair {
                    render_tool(ui, d, tool, editing, picked, out);
                }
            });
        }
    });
    ui.add_space(SPACE_8);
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
    editing: bool,
    picked: &mut Option<String>,
    out: &mut Vec<Action>,
) {
    // Editing swaps the button for its switch
    if editing {
        render_tool_switch(ui, d, item, out);
    } else {
        render_tool_button(ui, d, item, picked);
    }
}

/// The edit-mode row of a tool: a switch that shows or hides it; the flyout stays open.
fn render_tool_switch(ui: &mut Ui, d: &Draw<'_>, item: &MenuItem, out: &mut Vec<Action>) {
    let label = super::popup::label_text(d.i18n, &item.label, item.literal, item.args.as_ref());
    let width = ui.available_width().min((FLYOUT_W - 2.0 * SPACE_16) / 2.0 - 1.0);
    let mut visible = !item.hidden;
    ui.allocate_ui_with_layout(
        Vec2::new(width, TOOL_ROW_H),
        Layout::left_to_right(Align::Center),
        |ui| {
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
        },
    );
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
fn render_tool_button(ui: &mut Ui, d: &Draw<'_>, item: &MenuItem, picked: &mut Option<String>) {
    let label = super::popup::label_text(d.i18n, &item.label, item.literal, item.args.as_ref());
    let width = ui.available_width().min((FLYOUT_W - 2.0 * SPACE_16) / 2.0 - 1.0);
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, TOOL_ROW_H), get_tool_sense(item.disabled));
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
        rect.left_center() + Vec2::new(TOOL_LABEL_X + 8.0, 0.0),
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
