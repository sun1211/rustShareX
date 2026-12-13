//! Drawing of the quick task menu editor (S-SHELL-13). Every branch is one `render_*` call (convention §8).

use super::quick_model::{BoxView, ConfirmView, DraftView, QuickAction, QuickView};
use super::widgets::{Look, render_button, render_check, render_icon_button, render_input, render_text};
use egui::Ui;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{
    ButtonVariant, ConfirmButton, ConfirmSpec, ListItem, OverlayCardSpec, TileTone, confirm_dialog, list_box,
    overlay_card,
};

/// Everything the editor is drawn with.
pub struct Draw<'a> {
    /// Theme and translations.
    pub look: Look<'a>,
    /// What to show.
    pub view: &'a QuickView,
}

/// Add, Edit, Remove, Move up, Move down and Reset.
fn render_buttons(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QuickAction>) {
    // The footer buttons
    let v = draw.view;
    ui.horizontal(|ui| {
        render_button(
            ui,
            &draw.look,
            out,
            "s-qt-add",
            &v.texts[0],
            QuickAction::Add,
            false,
            true,
        );
        render_button(
            ui,
            &draw.look,
            out,
            "s-qt-edit",
            &v.texts[1],
            QuickAction::Edit,
            false,
            v.selection_enabled,
        );
        render_button(
            ui,
            &draw.look,
            out,
            "s-qt-remove",
            &v.texts[2],
            QuickAction::Remove,
            false,
            v.selection_enabled,
        );
        render_icon_button(
            ui,
            &draw.look,
            out,
            ("s-qt-up", Icon::ArrowUp, &v.texts[3]),
            QuickAction::Up,
            v.up_enabled,
        );
        render_icon_button(
            ui,
            &draw.look,
            out,
            ("s-qt-down", Icon::ArrowDown, &v.texts[4]),
            QuickAction::Down,
            v.down_enabled,
        );
        render_button(
            ui,
            &draw.look,
            out,
            "s-qt-reset",
            &v.texts[5],
            QuickAction::Reset,
            false,
            true,
        );
    });
}

/// The list of tasks.
fn render_list(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QuickAction>) {
    let v = draw.view;
    let items: Vec<ListItem<'_>> = v
        .rows
        .iter()
        .map(|r| ListItem {
            id: &r.id,
            label: &r.label,
        })
        .collect();
    let picked = list_box(ui, draw.look.theme, "s-qt-list", &v.texts[6], &items, v.selected);
    // A click selects the row
    out.extend(picked.map(QuickAction::Select));
}

/// One checkbox of the draft.
fn render_box(
    ui: &mut Ui,
    draw: &Draw<'_>,
    out: &mut Vec<QuickAction>,
    b: &BoxView,
    make: fn(u32, bool) -> QuickAction,
) {
    let bits = b.bits;
    render_check(ui, &draw.look, out, (&b.id, &b.label), b.on, move |on| {
        make(bits, on)
    });
}

/// The after-capture column.
fn render_capture_column(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QuickAction>, d: &DraftView) {
    render_text(ui, &draw.look, "s-qt-capture-title", &d.column_titles[0]);
    // Every after-capture task
    for b in &d.captures {
        render_box(ui, draw, out, b, QuickAction::Capture);
    }
}

/// The after-upload column.
fn render_upload_column(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QuickAction>, d: &DraftView) {
    render_text(ui, &draw.look, "s-qt-upload-title", &d.column_titles[1]);
    // Every after-upload task
    for b in &d.uploads {
        render_box(ui, draw, out, b, QuickAction::Upload);
    }
}

/// The two columns of checkboxes.
fn render_columns(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QuickAction>, d: &DraftView) {
    ui.columns(2, |cols| {
        render_capture_column(&mut cols[0], draw, out, d);
        render_upload_column(&mut cols[1], draw, out, d);
    });
}

/// The contents of the item editor.
fn render_draft_body(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QuickAction>, d: &DraftView) {
    render_input(
        ui,
        &draw.look,
        out,
        ("s-qt-name", &d.name_label),
        &d.name,
        QuickAction::Name,
    );
    render_text(ui, &draw.look, "s-qt-name-hint", &d.name_hint);
    // The card's body scrolls when the two columns are taller than the window
    render_columns(ui, draw, out, d);
}

/// The footer of the item editor (`quick-task-editor.tsx:108`): Cancel then the primary Save, laid out right to left.
fn render_draft_footer(ui: &mut Ui, draw: &Draw<'_>, d: &DraftView) -> Vec<QuickAction> {
    let mut out = Vec::new();
    // The right-most button is added first
    render_button(
        ui,
        &draw.look,
        &mut out,
        "s-qt-save",
        &d.buttons[1],
        QuickAction::Save,
        true,
        true,
    );
    render_button(
        ui,
        &draw.look,
        &mut out,
        "s-qt-cancel",
        &d.buttons[0],
        QuickAction::Cancel,
        false,
        true,
    );
    out
}

/// The item editor overlay (`quick-task-editor.tsx:103`): 560 wide, a `zap` tile with the title and the subtitle, the columns,
/// and a footer with Cancel and Save; Escape and a press on the scrim drop the draft.
fn render_draft(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QuickAction>, d: &DraftView) {
    let spec = OverlayCardSpec {
        id: "s-qt-dialog",
        title: &d.title,
        width: 560.0,
        icon: Icon::Zap,
        tone: TileTone::Accent,
        subtitle: Some(&d.subtitle),
        head: true,
        close_id: None,
        close_label: "",
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let outcome = overlay_card(
        ui.ctx(),
        draw.look.theme,
        &spec,
        |ui, _| render_draft_body(ui, draw, out, d),
        |ui, _| render_draft_footer(ui, draw, d),
    );
    // The footer's answers come after the body's; Escape or a press on the scrim drops the draft
    out.extend(outcome.foot);
    out.extend(outcome.cancelled.then_some(QuickAction::Cancel));
}

/// The reset confirmation (`quick-task-editor.tsx:131`): 420 wide, a warning tile, Cancel then the primary Reset, Escape answers Cancel.
fn render_confirm(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QuickAction>, c: &ConfirmView) {
    let buttons = [
        ConfirmButton {
            id: "s-qt-confirm-cancel",
            label: &c.buttons[0],
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: "s-qt-confirm-reset",
            label: &c.buttons[1],
            variant: ButtonVariant::Primary,
            icon: None,
        },
    ];
    let spec = ConfirmSpec {
        id: "s-qt-confirm",
        title: &c.title,
        message: &c.text,
        icon: Icon::TriangleAlert,
        tone: TileTone::Warning,
        width: 420.0,
        size: 13.0,
        muted: false,
        buttons: &buttons,
        cancel: Some(0),
        focus: None,
    };
    let picked = confirm_dialog(ui.ctx(), draw.look.theme, &spec);
    // The pressed button decides
    out.extend(picked.map(QuickAction::from_confirm));
}

/// The footer with Close.
fn render_footer(ui: &mut Ui, draw: &Draw<'_>, out: &mut Vec<QuickAction>) {
    render_button(
        ui,
        &draw.look,
        out,
        "s-qt-close",
        &draw.view.texts[8],
        QuickAction::Close,
        false,
        true,
    );
}

/// The whole editor; returns what the user asked for.
pub fn show_quick(ui: &mut Ui, draw: &Draw<'_>) -> Vec<QuickAction> {
    let mut out = Vec::new();
    render_buttons(ui, draw, &mut out);
    render_list(ui, draw, &mut out);
    render_text(ui, &draw.look, "s-qt-hint", &draw.view.texts[7]);
    render_footer(ui, draw, &mut out);
    // The item editor exists only while adding or editing
    if let Some(d) = &draw.view.draft {
        render_draft(ui, draw, &mut out, d);
    }
    // The confirmation exists only after Reset was pressed
    if let Some(c) = &draw.view.confirm {
        render_confirm(ui, draw, &mut out, c);
    }
    out
}
