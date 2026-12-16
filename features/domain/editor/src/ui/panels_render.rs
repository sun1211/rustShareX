//! Drawing of the Image effects panel and its dialogs. Every branch is one `render_*` call (convention §8); the
//! decisions are in `panels`.

use super::bars::BarAction;
use super::bars_render::BarDraw;
use super::panels::{FxDialogView, GroupView, ItemView, PanelAction, PanelsView, ParamValue};
use crate::effects_browser::ParamRow;
use crate::operations::{AutoCropDraft, Draft, ResizeCanvasDraft, ResizeImageDraft, RotateDraft};
use egui::{Context, Ui, Vec2};
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{
    ButtonVariant, DialogSpec, MenuEntry, MenuItem, MenuKind, NumberFieldSpec, OverlayCardSpec, SelectOption,
    SelectSpec, SliderSpec, TextFieldSpec, TextKind, TileTone, ToggleKind, button, caption_label,
    classic_scroll_area, context_menu, effect_row, field, hint_label, icon_tile_named, number_field,
    overlay_card, popup_dialog, select, slider, text_field, text_field_icon, toggle,
};

/// A translation with its English fallback.
fn text(draw: &BarDraw<'_>, key: &str, default: &str) -> String {
    draw.i18n.tr_or(key, default)
}

/// Reports a panel action.
fn push(out: &mut Vec<BarAction>, action: PanelAction) {
    out.push(BarAction::Panel(action));
}

/// The side panel, the dialogs and the notice.
pub fn render_panels(ui: &mut Ui, draw: &BarDraw<'_>, view: &PanelsView, out: &mut Vec<BarAction>) {
    // Each part draws on its own
    if view.open {
        render_side(ui, draw, view, out);
    }
    // `if let Some(background) = &view.background`: decided here
    if let Some(background) = &view.background {
        super::background_render::render_background(ui, draw, background, out);
    }
    // `if let Some(notice) = &view.notice`: decided here
    if let Some(notice) = &view.notice {
        render_notice(ui, notice);
    }
    // `if let Some(draft) = &view.op_dialog`: decided here
    if let Some(draft) = &view.op_dialog {
        render_op_dialog(ui.ctx(), draw, draft, out);
    }
    // `if let Some(fx) = &view.fx_dialog`: decided here
    if let Some(fx) = &view.fx_dialog {
        render_fx_dialog(ui.ctx(), draw, fx, out);
    }
}

/// How far above the window's bottom edge the notice floats (over the status line).
const NOTICE_LIFT: f32 = 48.0;

/// The notice of the last finished operation: a toast over the canvas corner, so it never moves the canvas or the bars.
fn render_notice(ui: &mut Ui, notice: &str) {
    egui::Area::new(ui.make_persistent_id("editor-notice"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(12.0, -NOTICE_LIFT))
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(notice);
            });
        });
}

/// The right-hand panel: the effect browser (the operations run from it, as in `$TS`).
fn render_side(ui: &mut Ui, draw: &BarDraw<'_>, view: &PanelsView, out: &mut Vec<BarAction>) {
    // The panel scrolls so the long browser stays reachable
    let title = text(draw, "editor-fx-title", "Image effects");
    // The panel's own frame: its colour, no margin (the content pads itself inside the scroll area)
    let frame = egui::Frame::new().fill(draw.theme.palette().bg_panel);
    let panel = egui::Panel::right("editor-effects")
        .exact_size(SIDEBAR_WIDTH)
        .resizable(false)
        .frame(frame)
        .show(ui, |ui| {
            // The panel is one named group (`$TS` `effects-browser`, S-ED-07), so it can be found and pictured
            a11y::describe_ui(ui, egui::accesskit::Role::Group, &title, "s-ed-07");
            let height = ui.available_height();
            classic_scroll_area(ui, draw.theme, height, |ui| {
                let padding = egui::Margin::same(SIDEBAR_PAD);
                egui::Frame::new().inner_margin(padding).show(ui, |ui| {
                    render_browser(ui, draw, view, out);
                });
            });
            ui.unique_id()
        });
    // Its rectangle is known only after it is drawn
    a11y::set_bounds(ui.ctx(), panel.inner, panel.response.rect);
}

/// The width of the sidebar (`--sx-sidebar-w`).
const SIDEBAR_WIDTH: f32 = 282.0;
/// Its padding, and the gap between its parts (`.sidebar { padding: 14px; gap: 14px }`).
const SIDEBAR_PAD: i8 = 14;
/// The gap between the parts of the sidebar.
const SIDEBAR_GAP: f32 = 14.0;
/// The gap between the parts of one group (`.v.g6`).
const GROUP_GAP: f32 = 6.0;

/// The title, the search box and the groups.
fn render_browser(ui: &mut Ui, draw: &BarDraw<'_>, view: &PanelsView, out: &mut Vec<BarAction>) {
    ui.spacing_mut().item_spacing.y = SIDEBAR_GAP;
    render_sidebar_title(ui, draw);
    render_search(ui, draw, view, out);
    // One block per group
    for group in &view.groups {
        render_group(ui, draw, group, out);
    }
}

/// "Image effects" after the accent sparkles (`.sidebar-title`).
fn render_sidebar_title(ui: &mut Ui, draw: &BarDraw<'_>) {
    let title = text(draw, "editor-fx-title", "Image effects");
    // The row is the 18 px line of the title, not a control high
    let row = Vec2::new(ui.available_width(), 18.0);
    ui.allocate_ui_with_layout(row, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add(Icon::Sparkles.image(18.0).tint(draw.theme.accent.start));
        let font = sx_ui_kit::fonts::font(16.0, 600);
        // The line is the row's 18 px: the face's own line is taller and would push the sidebar 1 px down
        ui.label(
            egui::RichText::new(title)
                .font(font)
                .line_height(Some(18.0))
                .color(draw.theme.palette().text),
        );
    });
}

/// The search box, with its magnifier.
fn render_search(ui: &mut Ui, draw: &BarDraw<'_>, view: &PanelsView, out: &mut Vec<BarAction>) {
    let spec = TextFieldSpec {
        id: "fx-search",
        label: &view.placeholder,
        hint: &view.placeholder,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: ui.available_width(),
    };
    let mut query = view.query.clone();
    // A typed change reports the new text
    if text_field_icon(ui, draw.theme, &spec, Icon::Search, &mut query).changed() {
        push(out, PanelAction::Query(query));
    }
}

/// A caption, its hint and its items.
fn render_group(ui: &mut Ui, draw: &BarDraw<'_>, group: &GroupView, out: &mut Vec<BarAction>) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = GROUP_GAP;
        caption_label(
            ui,
            draw.theme,
            &text(draw, &format!("editor-fx-group-{}", group.key), group.title),
        );
        render_group_hint(ui, draw, group);
        // One row per effect
        for item in &group.items {
            render_item(ui, draw, group, item, out);
        }
    });
}

/// The hint of the groups that explain themselves; nothing for the others.
fn render_group_hint(ui: &mut Ui, draw: &BarDraw<'_>, group: &GroupView) {
    // Only Recent and Favorites have a hint
    let Some(hint) = group.hint else {
        return;
    };
    hint_label(
        ui,
        draw.theme,
        &text(draw, &format!("editor-fx-hint-{}", group.key), hint),
    );
}

/// An effect item with its context menu.
fn render_item(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    group: &GroupView,
    item: &ItemView,
    out: &mut Vec<BarAction>,
) {
    let id = format!("fx-item-{}-{}", group.key, item.id);
    let response = effect_row(ui, draw.theme, &id, &item.label, &item.icon, item.enabled)
        .on_hover_text(&item.description);
    // A click chooses the effect
    if response.clicked() {
        push(out, PanelAction::Choose(item.id.clone()));
    }
    let labels: Vec<String> = item.menu.iter().map(|(_, label)| label.clone()).collect();
    let entries: Vec<MenuEntry<'_>> = item
        .menu
        .iter()
        .zip(&labels)
        .map(|((entry, _), label)| menu_entry(entry, label))
        .collect();
    // A picked row is reported by its position
    if let Some(index) = context_menu(&response, draw.theme, "fx-menu", &entries) {
        render_menu_pick(item, group, index, out);
    }
}

/// A row of the item's context menu.
fn menu_entry<'a>(id: &'a str, label: &'a str) -> MenuEntry<'a> {
    MenuEntry::Item(MenuItem {
        id,
        label,
        icon: None,
        shortcut: None,
        kind: MenuKind::Normal,
        enabled: true,
    })
}

/// A picked context menu row becomes the action of its entry.
fn render_menu_pick(item: &ItemView, group: &GroupView, index: usize, out: &mut Vec<BarAction>) {
    let id = item.id.clone();
    // The remove entry exists only in Recent
    if item.menu[index].0 == "fx-menu-remove-recent" {
        push(out, PanelAction::MenuRemoveRecent(id, group.group));
    } else {
        push(out, PanelAction::MenuFavorite(id, group.group));
    }
}

/// A modal for an operation's parameters (`operation-dialogs.tsx` `Shell`): the kit's default width (560), no head, the fields,
/// and a footer with Apply then Cancel; Escape and a press on the scrim cancel.
fn render_op_dialog(ctx: &Context, draw: &BarDraw<'_>, draft: &Draft, out: &mut Vec<BarAction>) {
    let key = draft.operation().key();
    let title = text(draw, &format!("editor-op-{key}-title"), op_title(draft));
    let id = format!("op-{key}");
    let spec = OverlayCardSpec {
        id: &id,
        title: &title,
        width: 560.0,
        icon: Icon::Settings,
        tone: TileTone::Accent,
        subtitle: None,
        head: false,
        close_id: None,
        close_label: "",
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let shown = overlay_card(
        ctx,
        draw.theme,
        &spec,
        |ui, _| render_op_body(ui, draw, draft, out),
        |ui, _| render_op_footer(ui, draw),
    );
    // The footer's answers come after the body's; Escape or a scrim press cancels
    shown.foot.into_iter().for_each(|action| push(out, action));
    // Escape or a scrim press is a Cancel
    if shown.cancelled {
        push(out, PanelAction::OpCancel);
    }
}

/// The dialog title of a draft.
const fn op_title(draft: &Draft) -> &'static str {
    // One title per dialog
    match draft {
        Draft::ResizeImage(_) => "Resize image",
        Draft::ResizeCanvas(_) => "Resize canvas",
        Draft::Rotate(_) => "Rotate custom angle",
        Draft::AutoCrop(_) => "Auto crop",
    }
}

/// The fields of the draft.
fn render_op_body(ui: &mut Ui, draw: &BarDraw<'_>, draft: &Draft, out: &mut Vec<BarAction>) {
    // One set of fields per dialog
    match draft {
        Draft::ResizeImage(d) => render_resize_image(ui, draw, d, out),
        Draft::ResizeCanvas(d) => render_resize_canvas(ui, draw, d, out),
        Draft::Rotate(d) => render_rotate(ui, draw, d, out),
        Draft::AutoCrop(d) => render_auto_crop(ui, draw, d, out),
    }
}

/// The footer: Apply then Cancel, both plain buttons (`operation-dialogs.tsx:22`), laid out right to left.
fn render_op_footer(ui: &mut Ui, draw: &BarDraw<'_>) -> Vec<PanelAction> {
    let (apply, cancel) = (
        text(draw, "editor-apply", "Apply"),
        text(draw, "editor-cancel", "Cancel"),
    );
    let mut out = Vec::new();
    // The right-most button is added first: Cancel changes nothing
    if button(
        ui,
        draw.theme,
        "op-cancel",
        &cancel,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
    {
        out.push(PanelAction::OpCancel);
    }
    // Apply runs the operation
    if button(
        ui,
        draw.theme,
        "op-apply",
        &apply,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
    {
        out.push(PanelAction::OpApply);
    }
    out
}

/// A whole-number field; true when the user changed it.
fn render_int_field(
    ui: &mut Ui,
    draw: &BarDraw<'_>,
    (id, label): (&str, &str),
    value: &mut i32,
    range: (i32, i32),
) -> bool {
    // The number box edits a float; the draft keeps whole numbers
    let name = text(draw, &format!("editor-{id}"), label);
    let spec = NumberFieldSpec {
        id,
        label: &name,
        min: f64::from(range.0),
        max: f64::from(range.1),
        step: 1.0,
        enabled: true,
        width: 160.0,
        suffix: None,
    };
    let mut number = f64::from(*value);
    let changed = number_field(ui, draw.theme, &spec, &mut number).changed();
    *value = number as i32;
    changed
}

/// Width, height and the ratio lock.
fn render_resize_image(ui: &mut Ui, draw: &BarDraw<'_>, d: &ResizeImageDraft, out: &mut Vec<BarAction>) {
    let (mut width, mut height) = (d.width as i32, d.height as i32);
    // A typed side reports itself; the other side follows in the model
    if render_int_field(ui, draw, ("op-width", "Width"), &mut width, (1, 20000)) {
        push(out, PanelAction::ResizeWidth(width.max(1) as u32));
    }
    // `render_int_field(.. "op-height" ..)`: decided here
    if render_int_field(ui, draw, ("op-height", "Height"), &mut height, (1, 20000)) {
        push(out, PanelAction::ResizeHeight(height.max(1) as u32));
    }
    let label = text(draw, "editor-op-keep-ratio", "Maintain aspect ratio");
    let mut keep = d.keep_ratio;
    toggle(
        ui,
        draw.theme,
        "op-keep-ratio",
        &label,
        &mut keep,
        ToggleKind::Switch,
        true,
    );
    // A flip sends the whole draft with the new lock
    if keep != d.keep_ratio {
        push(out, PanelAction::SetDraft(with_ratio(d, keep)));
    }
}

/// The Resize image draft with the ratio lock set.
fn with_ratio(d: &ResizeImageDraft, keep: bool) -> Draft {
    let mut next = d.clone();
    next.keep_ratio = keep;
    Draft::ResizeImage(next)
}

/// The four margins and the colour.
fn render_resize_canvas(ui: &mut Ui, draw: &BarDraw<'_>, d: &ResizeCanvasDraft, out: &mut Vec<BarAction>) {
    let mut next = d.clone();
    let range = (-20000, 20000);
    let mut changed = render_int_field(ui, draw, ("op-top", "Top"), &mut next.top, range);
    changed |= render_int_field(ui, draw, ("op-right", "Right"), &mut next.right, range);
    changed |= render_int_field(ui, draw, ("op-bottom", "Bottom"), &mut next.bottom, range);
    changed |= render_int_field(ui, draw, ("op-left", "Left"), &mut next.left, range);
    let label = text(draw, "editor-op-background", "Background color");
    let spec = TextFieldSpec {
        id: "op-background",
        label: &label,
        hint: &label,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 160.0,
    };
    changed |= text_field(ui, draw.theme, &spec, &mut next.background).changed();
    // Any edit sends the whole draft
    if changed {
        push(out, PanelAction::SetDraft(Draft::ResizeCanvas(next)));
    }
}

/// The angle and the auto resize switch.
fn render_rotate(ui: &mut Ui, draw: &BarDraw<'_>, d: &RotateDraft, out: &mut Vec<BarAction>) {
    let mut next = d.clone();
    let label = text(draw, "editor-op-angle", "Angle");
    let spec = NumberFieldSpec {
        id: "op-angle",
        label: &label,
        min: -360.0,
        max: 360.0,
        step: 1.0,
        enabled: true,
        width: 160.0,
        suffix: None,
    };
    let mut changed = number_field(ui, draw.theme, &spec, &mut next.angle).changed();
    let auto = text(draw, "editor-op-auto-resize", "Auto resize");
    changed |= toggle(
        ui,
        draw.theme,
        "op-auto-resize",
        &auto,
        &mut next.auto_resize,
        ToggleKind::Switch,
        true,
    )
    .changed();
    // Any edit sends the whole draft
    if changed {
        push(out, PanelAction::SetDraft(Draft::Rotate(next)));
    }
}

/// The tolerance.
fn render_auto_crop(ui: &mut Ui, draw: &BarDraw<'_>, d: &AutoCropDraft, out: &mut Vec<BarAction>) {
    let mut next = d.clone();
    // A changed tolerance sends the draft
    if render_int_field(
        ui,
        draw,
        ("op-tolerance", "Tolerance"),
        &mut next.tolerance,
        (0, 255),
    ) {
        push(out, PanelAction::SetDraft(Draft::AutoCrop(next)));
    }
}

/// S-ED-07 (`effects-browser.tsx:65`): a `.popup` (not a card) 380 wide on a scrim: a small tile with the effect's name, its
/// description, one control per parameter, and Cancel then the primary Apply at the right; Escape and a scrim press cancel.
fn render_fx_dialog(ctx: &Context, draw: &BarDraw<'_>, view: &FxDialogView, out: &mut Vec<BarAction>) {
    let spec = DialogSpec {
        id: "s-ed-07-dialog",
        title: &view.name,
        width: 380.0,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let shown = popup_dialog(ctx, draw.theme, &spec, |ui| render_fx_body(ui, draw, view, out));
    // Escape or a scrim press cancels
    if shown.cancelled {
        push(out, PanelAction::FxCancel);
    }
}

/// The head, the description, the rows and the footer.
fn render_fx_body(ui: &mut Ui, draw: &BarDraw<'_>, view: &FxDialogView, out: &mut Vec<BarAction>) {
    // The parts of the popup are 12 px apart (`.popup v g12`)
    ui.spacing_mut().item_spacing.y = 12.0;
    render_fx_head(ui, draw, view);
    // One control per parameter
    for row in &view.rows {
        render_param_row(ui, draw.theme, row, out);
    }
    render_fx_footer(ui, draw, out);
}

/// The small tile with the effect's glyph, its name as the heading, and the muted description under both (`.tile.sm`: 32 px,
/// radius 6, glyph 16; the two sit 10 px apart).
fn render_fx_head(ui: &mut Ui, draw: &BarDraw<'_>, view: &FxDialogView) {
    // The tile, the name and the description are read once per frame
    // The row is the tile's 32 px, not a control's height
    let row = Vec2::new(ui.available_width(), 32.0);
    ui.allocate_ui_with_layout(row, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        icon_tile_named(ui, draw.theme, &view.icon, 32.0);
        ui.heading(&view.name);
    });
    // The description in the small muted text on a 16 px line (`.small.muted`)
    let description = egui::RichText::new(&view.description)
        .font(sx_ui_kit::fonts::font(12.0, 400))
        .color(draw.theme.palette().text_secondary)
        .line_height(Some(16.0));
    ui.add(egui::Label::new(description).wrap());
}

/// Cancel then the primary Apply, pushed to the right edge (`.h.end.g8`).
fn render_fx_footer(ui: &mut Ui, draw: &BarDraw<'_>, out: &mut Vec<BarAction>) {
    let (apply, cancel) = (
        text(draw, "editor-apply", "Apply"),
        text(draw, "editor-cancel", "Cancel"),
    );
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        // The right-most button is added first: Apply commits the effect
        if button(
            ui,
            draw.theme,
            "fx-apply",
            &apply,
            ButtonVariant::Default,
            true,
            true,
        )
        .clicked()
        {
            push(out, PanelAction::FxApply);
        }
        // Cancel restores the picture
        if button(
            ui,
            draw.theme,
            "fx-cancel",
            &cancel,
            ButtonVariant::Default,
            false,
            true,
        )
        .clicked()
        {
            push(out, PanelAction::FxCancel);
        }
    });
}

/// The control of one parameter.
fn render_param_row(ui: &mut Ui, theme: &Theme, row: &ParamRow, out: &mut Vec<BarAction>) {
    // One control per kind of row
    match row {
        ParamRow::Slider {
            key,
            label,
            min,
            max,
            step,
            value,
        } => {
            render_param_slider(ui, theme, (key, label), (*min, *max, *step), *value, out);
        }
        ParamRow::Switch { key, label, value } => render_param_switch(ui, theme, (key, label), *value, out),
        ParamRow::Select {
            key,
            label,
            options,
            selected,
        } => {
            render_param_select(ui, theme, (key, label), options, *selected, out);
        }
        ParamRow::Color { key, label, hex } => render_param_text(ui, theme, (key, label), hex, true, out),
        ParamRow::Number {
            key,
            label,
            min,
            max,
            step,
            value,
        } => {
            render_param_number(ui, theme, (key, label), (*min, *max, *step), *value, out);
        }
        ParamRow::Text { key, label, value } => render_param_text(ui, theme, (key, label), value, false, out),
        ParamRow::Hidden => {}
    }
}

/// The height of a slider's row in the old popup (a range input).
const SLIDER_ROW: f32 = 18.0;

/// A slider row.
fn render_param_slider(
    ui: &mut Ui,
    theme: &Theme,
    (key, label): (&str, &str),
    (min, max, step): (f64, f64, f64),
    value: f64,
    out: &mut Vec<BarAction>,
) {
    let id = format!("fx-param-{key}");
    let spec = SliderSpec {
        id: &id,
        label,
        min,
        max,
        step,
        suffix: "",
        show_value: true,
        enabled: true,
        width: 320.0,
    };
    let mut next = value;
    // The label above its slider (`.field`), the slider in an 18 px row as the old range input is
    let changed = field(ui, theme, label, None, |ui| {
        let row = Vec2::new(ui.available_width(), SLIDER_ROW);
        let (rect, _) = ui.allocate_exact_size(row, egui::Sense::hover());
        // The kit's slider is a control high; it is centred on the row without growing it
        let area = rect.expand2(Vec2::new(0.0, (H_MD - SLIDER_ROW) / 2.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        slider(&mut child, theme, &spec, &mut next).changed()
    });
    // A moved thumb reports the number
    if changed {
        push(out, PanelAction::Param(key.to_owned(), ParamValue::Number(next)));
    }
}

/// A switch row.
fn render_param_switch(
    ui: &mut Ui,
    theme: &Theme,
    (key, label): (&str, &str),
    value: bool,
    out: &mut Vec<BarAction>,
) {
    let id = format!("fx-param-{key}");
    let mut on = value;
    toggle(ui, theme, &id, label, &mut on, ToggleKind::Switch, true);
    // A flip reports the new state
    if on != value {
        push(out, PanelAction::Param(key.to_owned(), ParamValue::Bool(on)));
    }
}

/// A choice row.
fn render_param_select(
    ui: &mut Ui,
    theme: &Theme,
    (key, label): (&str, &str),
    options: &[(String, String)],
    selected: Option<usize>,
    out: &mut Vec<BarAction>,
) {
    let id = format!("fx-param-{key}");
    let shown: Vec<SelectOption<'_>> = options
        .iter()
        .map(|(text, _)| SelectOption {
            label: text,
            enabled: true,
        })
        .collect();
    let spec = SelectSpec {
        id: &id,
        label,
        options: &shown,
        placeholder: label,
        enabled: true,
        width: 240.0,
    };
    let mut pick = selected;
    ui.label(label);
    select(ui, theme, &spec, &mut pick);
    // A different pick reports its stored member
    if let Some(index) = pick.filter(|i| Some(*i) != selected) {
        push(
            out,
            PanelAction::Param(key.to_owned(), ParamValue::Text(options[index].1.clone())),
        );
    }
}

/// A number row.
fn render_param_number(
    ui: &mut Ui,
    theme: &Theme,
    (key, label): (&str, &str),
    (min, max, step): (f64, f64, f64),
    value: f64,
    out: &mut Vec<BarAction>,
) {
    let id = format!("fx-param-{key}");
    let spec = NumberFieldSpec {
        id: &id,
        label,
        min,
        max,
        step,
        enabled: true,
        width: 160.0,
        suffix: None,
    };
    let mut next = value;
    ui.label(label);
    // A committed number reports itself
    if number_field(ui, theme, &spec, &mut next).changed() {
        push(out, PanelAction::Param(key.to_owned(), ParamValue::Number(next)));
    }
}

/// A text row (text, file path or a colour as hex).
fn render_param_text(
    ui: &mut Ui,
    theme: &Theme,
    (key, label): (&str, &str),
    value: &str,
    is_color: bool,
    out: &mut Vec<BarAction>,
) {
    let id = format!("fx-param-{key}");
    let spec = TextFieldSpec {
        id: &id,
        label,
        hint: label,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 240.0,
    };
    let mut next = value.to_owned();
    ui.label(label);
    // A typed change reports the text; colours as hex
    if text_field(ui, theme, &spec, &mut next).changed() {
        push(
            out,
            PanelAction::Param(key.to_owned(), param_text_value(is_color, next)),
        );
    }
}

/// The value of a typed text.
fn param_text_value(is_color: bool, text: String) -> ParamValue {
    // A colour row stores hex, any other text stays text
    if is_color {
        ParamValue::Hex(text)
    } else {
        ParamValue::Text(text)
    }
}
