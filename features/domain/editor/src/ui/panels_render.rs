//! Drawing of the Image effects panel and its dialogs. Every branch is one `render_*` call (convention §8); the
//! decisions are in `panels`.

use super::bars::BarAction;
use super::bars_render::BarDraw;
use super::panels::{FxDialogView, GroupView, ItemView, PanelAction, PanelsView, ParamValue};
use crate::effects_browser::ParamRow;
use crate::operations::{
    AutoCropDraft, Draft, OperationRow, ResizeCanvasDraft, ResizeImageDraft, RotateDraft,
};
use egui::{Context, Ui};
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{
    ButtonVariant, DialogSpec, MenuEntry, MenuItem, MenuKind, NumberFieldSpec, SelectOption, SelectSpec,
    SliderSpec, TextFieldSpec, TextKind, ToggleKind, button, context_menu, dialog, number_field, select,
    separator, slider, text_field, toggle,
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

/// The notice of the last finished operation, above the status line.
fn render_notice(ui: &mut Ui, notice: &str) {
    egui::Panel::bottom("editor-notice").show(ui, |ui| {
        ui.label(notice);
    });
}

/// The right-hand panel: the operations, then the effect browser.
fn render_side(ui: &mut Ui, draw: &BarDraw<'_>, view: &PanelsView, out: &mut Vec<BarAction>) {
    // The panel scrolls so the long browser stays reachable
    egui::Panel::right("editor-effects")
        .default_size(300.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                render_operations(ui, draw, &view.ops, out);
                separator(ui, draw.theme, "editor-effects-divider", false);
                render_browser(ui, draw, view, out);
            });
        });
}

/// The Manipulations list.
fn render_operations(ui: &mut Ui, draw: &BarDraw<'_>, rows: &[OperationRow], out: &mut Vec<BarAction>) {
    ui.strong(text(draw, "editor-ops-title", "Manipulations"));
    // One button per operation
    for row in rows {
        render_operation(ui, draw, row, out);
    }
}

/// One operation button.
fn render_operation(ui: &mut Ui, draw: &BarDraw<'_>, row: &OperationRow, out: &mut Vec<BarAction>) {
    let id = format!("op-{}-button", row.id.key());
    let label = text(draw, &format!("editor-op-{}", row.id.key()), row.label);
    // A click starts the operation
    if button(
        ui,
        draw.theme,
        &id,
        &label,
        ButtonVariant::Picker,
        false,
        row.enabled,
    )
    .clicked()
    {
        push(out, PanelAction::Start(row.id));
    }
}

/// The search box and the groups.
fn render_browser(ui: &mut Ui, draw: &BarDraw<'_>, view: &PanelsView, out: &mut Vec<BarAction>) {
    ui.strong(text(draw, "editor-fx-title", "Image effects"));
    render_search(ui, draw, view, out);
    // One block per group
    for group in &view.groups {
        render_group(ui, draw, group, out);
    }
}

/// The search box.
fn render_search(ui: &mut Ui, draw: &BarDraw<'_>, view: &PanelsView, out: &mut Vec<BarAction>) {
    let spec = TextFieldSpec {
        id: "fx-search",
        label: &view.placeholder,
        hint: &view.placeholder,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 260.0,
    };
    let mut query = view.query.clone();
    // A typed change reports the new text
    if text_field(ui, draw.theme, &spec, &mut query).changed() {
        push(out, PanelAction::Query(query));
    }
}

/// A header, its hint and its items.
fn render_group(ui: &mut Ui, draw: &BarDraw<'_>, group: &GroupView, out: &mut Vec<BarAction>) {
    ui.add_space(6.0);
    ui.strong(text(draw, &format!("editor-fx-group-{}", group.key), group.title));
    // `if let Some(hint) = group.hint`: decided here
    if let Some(hint) = group.hint {
        ui.weak(text(draw, &format!("editor-fx-hint-{}", group.key), hint));
    }
    // One button per effect
    for item in &group.items {
        render_item(ui, draw, group, item, out);
    }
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
    let response = button(
        ui,
        draw.theme,
        &id,
        &item.label,
        ButtonVariant::Picker,
        false,
        item.enabled,
    )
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

/// A modal for an operation's parameters.
fn render_op_dialog(ctx: &Context, draw: &BarDraw<'_>, draft: &Draft, out: &mut Vec<BarAction>) {
    let key = draft.operation().key();
    let title = text(draw, &format!("editor-op-{key}-title"), op_title(draft));
    let id = format!("op-{key}");
    let spec = DialogSpec {
        id: &id,
        title: &title,
        width: 380.0,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let shown = dialog(ctx, draw.theme, &spec, |ui| render_op_body(ui, draw, draft, out));
    // Escape or a scrim press cancels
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

/// The fields of the draft and Apply / Cancel.
fn render_op_body(ui: &mut Ui, draw: &BarDraw<'_>, draft: &Draft, out: &mut Vec<BarAction>) {
    // One set of fields per dialog
    match draft {
        Draft::ResizeImage(d) => render_resize_image(ui, draw, d, out),
        Draft::ResizeCanvas(d) => render_resize_canvas(ui, draw, d, out),
        Draft::Rotate(d) => render_rotate(ui, draw, d, out),
        Draft::AutoCrop(d) => render_auto_crop(ui, draw, d, out),
    }
    render_op_footer(ui, draw, out);
}

/// Apply and Cancel.
fn render_op_footer(ui: &mut Ui, draw: &BarDraw<'_>, out: &mut Vec<BarAction>) {
    let (apply, cancel) = (
        text(draw, "editor-apply", "Apply"),
        text(draw, "editor-cancel", "Cancel"),
    );
    ui.horizontal(|ui| {
        // Apply runs the operation, Cancel changes nothing
        if button(
            ui,
            draw.theme,
            "op-apply",
            &apply,
            ButtonVariant::Default,
            true,
            true,
        )
        .clicked()
        {
            push(out, PanelAction::OpApply);
        }
        // `button(.. "op-cancel" ..)`: decided here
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
            push(out, PanelAction::OpCancel);
        }
    });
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

/// S-ED-07: the parameters of an effect with Apply and Cancel.
fn render_fx_dialog(ctx: &Context, draw: &BarDraw<'_>, view: &FxDialogView, out: &mut Vec<BarAction>) {
    let spec = DialogSpec {
        id: "s-ed-07-dialog",
        title: &view.name,
        width: 420.0,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let shown = dialog(ctx, draw.theme, &spec, |ui| render_fx_body(ui, draw, view, out));
    // Escape or a scrim press cancels
    if shown.cancelled {
        push(out, PanelAction::FxCancel);
    }
}

/// The rows and the footer.
fn render_fx_body(ui: &mut Ui, draw: &BarDraw<'_>, view: &FxDialogView, out: &mut Vec<BarAction>) {
    // One control per parameter
    for row in &view.rows {
        render_param_row(ui, draw.theme, row, out);
    }
    let (apply, cancel) = (
        text(draw, "editor-apply", "Apply"),
        text(draw, "editor-cancel", "Cancel"),
    );
    ui.horizontal(|ui| {
        // Apply commits the effect, Cancel restores the picture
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
        // `button(.. "fx-cancel" ..)`: decided here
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
    ui.label(label);
    // A moved thumb reports the number
    if slider(ui, theme, &spec, &mut next).changed() {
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
