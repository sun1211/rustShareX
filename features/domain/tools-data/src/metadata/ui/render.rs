//! Drawing of the metadata window (S-TOOL-12). Every branch is one `render_*` call (convention §8).

use super::model::{GroupView, MetadataAction, MetadataView, RowView};
use crate::data_tools::ui::kit::{
    FieldLook, Look, render_button, render_card, render_field, render_muted, render_text,
};
use egui::Ui;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{
    ButtonVariant, ConfirmButton, ConfirmSpec, TileTone, capsule, confirm_dialog, panel_head,
};

/// The file name and path.
fn render_title(ui: &mut Ui, look: Look<'_>, view: &MetadataView) {
    render_text(ui, look, "s-md-name", &view.name);
    render_muted(ui, look, "s-md-path", &view.path);
}

/// Open, Copy all and Strip.
fn render_toolbar(ui: &mut Ui, look: Look<'_>, view: &MetadataView, out: &mut Vec<MetadataAction>) {
    // The steps below run in order in `render_toolbar`
    ui.horizontal(|ui| {
        render_button(
            ui,
            look,
            out,
            ("s-md-open", "metadata-open"),
            MetadataAction::Open,
            true,
        );
        let copy = ("s-md-copy", "metadata-copy-all");
        render_button(ui, look, out, copy, MetadataAction::CopyAll, view.has_rows);
        let strip = ("s-md-strip", "metadata-strip");
        render_button(ui, look, out, strip, MetadataAction::AskStrip, view.can_strip);
    });
}

/// The search box, the count and the notice.
fn render_filter(ui: &mut Ui, look: Look<'_>, view: &MetadataView, out: &mut Vec<MetadataAction>) {
    // The steps below run in order in `render_filter`
    let hint = look.i18n.tr("metadata-search");
    let field = FieldLook {
        id: "s-md-search",
        label: "metadata-search",
        hint: &hint,
        enabled: true,
        width: 320.0,
    };
    render_field(ui, look, out, &field, &view.search, MetadataAction::Search);
    render_muted(ui, look, "s-md-count", &view.count);
    render_muted(ui, look, "s-md-notice", &view.notice);
}

/// One value: a link for a URL, text otherwise.
fn render_value(ui: &mut Ui, look: Look<'_>, row: &RowView) {
    let id = format!("s-md-value-{}", row.index);
    // Only a whole URL becomes a link
    match row.is_link {
        true => render_link(ui, &id, &row.value),
        false => {
            render_text(ui, look, &id, &row.value);
        }
    }
}

/// A value that is a link.
fn render_link(ui: &mut Ui, id: &str, url: &str) {
    let link = ui.hyperlink_to(url, url);
    a11y::annotate(ui.ctx(), &link, id);
    a11y::set_label(ui.ctx(), &link, url);
}

/// One row: the tag and its value.
fn render_row(ui: &mut Ui, look: Look<'_>, row: &RowView) {
    ui.horizontal(|ui| {
        render_muted(ui, look, &format!("s-md-row-{}", row.index), &row.tag);
        render_value(ui, look, row);
    });
}

/// One group: its heading with the row count, and its rows.
fn render_group(ui: &mut Ui, look: Look<'_>, group: &GroupView) {
    // The steps below run in order in `render_group`
    let id = format!("s-md-group-{}", group.slug);
    let count = group.count.to_string();
    sx_ui_kit::widgets::card(ui, look.theme, |ui| {
        panel_head(ui, look.theme, &id, &group.name, |ui| {
            capsule(ui, look.theme, &format!("{id}-count"), &count);
        });
        // Every item is handled in turn
        for row in &group.rows {
            render_row(ui, look, row);
        }
    });
}

/// The groups, or the line that replaces them.
fn render_body(ui: &mut Ui, look: Look<'_>, view: &MetadataView) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        render_muted(ui, look, "s-md-message", &view.message);
        // Every item is handled in turn
        for group in &view.groups {
            render_group(ui, look, group);
        }
    });
}

/// The question before stripping.
fn render_confirm(ui: &Ui, look: Look<'_>, out: &mut Vec<MetadataAction>) {
    // The steps below run in order in `render_confirm`
    let cancel = look.i18n.tr("metadata-cancel");
    let strip = look.i18n.tr("metadata-strip-button");
    // `metadata-window.tsx:145`: 480 wide, a warning tile, Cancel then the **danger** Strip, Escape answers Cancel
    let buttons = [
        ConfirmButton {
            id: "s-md-confirm-cancel",
            label: &cancel,
            variant: ButtonVariant::Default,
            icon: None,
        },
        ConfirmButton {
            id: "s-md-confirm-strip",
            label: &strip,
            variant: ButtonVariant::Danger,
            icon: None,
        },
    ];
    let title = look.i18n.tr("metadata-confirm-title");
    let message = look.i18n.tr("metadata-confirm-text");
    let spec = ConfirmSpec {
        id: "s-md-confirm",
        title: &title,
        message: &message,
        icon: Icon::TriangleAlert,
        tone: TileTone::Warning,
        width: 480.0,
        size: 13.0,
        muted: false,
        buttons: &buttons,
        cancel: Some(0),
        focus: None,
    };
    let answer = confirm_dialog(ui.ctx(), look.theme, &spec);
    out.extend(answer.map(answer_action));
}

/// The action of a dialog button (1 is Strip).
fn answer_action(button: usize) -> MetadataAction {
    // Only the Strip button strips
    match button {
        1 => MetadataAction::ConfirmStrip,
        _ => MetadataAction::CancelStrip,
    }
}

/// Draws the whole window and returns what the user asked for.
pub fn show_metadata(ui: &mut Ui, look: Look<'_>, view: &MetadataView) -> Vec<MetadataAction> {
    let mut out = Vec::new();
    let heading = look.i18n.tr("metadata-heading");
    render_card(ui, look, "s-md-file", &heading, |ui| {
        render_title(ui, look, view);
        render_toolbar(ui, look, view, &mut out);
        render_filter(ui, look, view, &mut out);
    });
    render_body(ui, look, view);
    // The question floats above the window while it is open
    if view.confirm {
        render_confirm(ui, look, &mut out);
    }
    out
}
