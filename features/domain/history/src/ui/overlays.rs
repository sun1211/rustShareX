//! The in-window overlays besides the statistics and the prompts: import, edit item, the open-file question and the
//! settings (S-HIST-01, S-HIST-02). Each function draws one overlay and returns what the user did this frame.
//!
//! Original: `HistoryImportOverlay`, `HistoryItemEditOverlay`, `HistorySettingsOverlay`, `ImageHistorySettingsOverlay`.
//! Ported from: `$TS packages/ui-dom/src/history/modals.tsx`.

use super::logic::{
    EditDraft, ImageSettings, ImportDraft, ImportStatus, can_import, grouped, settings_title_key,
};
use super::render::{ConfirmAnswer, Draw, render_field_label, wid};
use egui::{RichText, Ui};
use std::cell::Cell;
use sx_contracts::message::MessageArg;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, NumberFieldSpec, OverlayCardSpec, SelectOption, SelectSpec, TextFieldSpec,
    TextKind, TileTone, ToggleKind, button, measure_button_ex, number_field, overlay_card, select,
    text_field, toggle,
};

/// What the import overlay asked for this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportEvent {
    /// Open the folder picker.
    Browse,
    /// Import the folder.
    Run,
    /// Close the overlay.
    Cancel,
}

/// What the edit-item overlay answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditAnswer {
    /// Store the fields.
    Save,
    /// Close without storing.
    Cancel,
}

/// What one frame of the settings overlay changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SettingsOutcome {
    /// The remember-search switch changed.
    pub remember_changed: bool,
    /// Done (or Escape) closed the overlay.
    pub closed: bool,
}

/// The card of one overlay (`.overlay-card`): `width` wide, with the tile glyph `icon`, the head's close button when `close` names
/// its id, and Escape and a press outside cancelling.
fn card_spec<'a>(
    id: &'a str,
    title: &'a str,
    width: f32,
    shape: (Icon, Option<&'a str>, &'a str),
) -> OverlayCardSpec<'a> {
    OverlayCardSpec {
        id,
        title,
        width,
        icon: shape.0,
        tone: TileTone::Accent,
        subtitle: None,
        head: true,
        close_id: shape.1,
        close_label: shape.2,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    }
}

/// A one-line text field of an overlay with its label above it (`.field`: 6 px between them); `shape` is its width and whether
/// it takes input.
fn field(
    ui: &mut Ui,
    draw: &Draw<'_>,
    parts: &[&str],
    label: &str,
    text: &mut String,
    shape: (f32, bool),
) -> bool {
    let id = wid(parts);
    // The label and its box form one block
    ui.vertical(|ui| {
        // The block is as wide as its box, so a row of two blocks keeps the width it was given
        ui.set_width(shape.0);
        ui.spacing_mut().item_spacing.y = 6.0;
        render_field_label(ui, draw, label);
        let spec = TextFieldSpec {
            id: &id,
            label,
            hint: "",
            kind: TextKind::Single,
            invalid: false,
            enabled: shape.1,
            width: shape.0,
        };
        text_field(ui, draw.theme, &spec, text).changed()
    })
    .inner
}

/// The import status line: a text with the id `s-hist-import-status`.
fn render_import_status(ui: &mut Ui, draw: &Draw<'_>, status: ImportStatus) {
    // One text per state
    let text = match status {
        ImportStatus::Working => draw.i18n.tr("hist.import.working"),
        ImportStatus::Missing => draw.i18n.tr("hist.import.missing"),
        ImportStatus::Done(n) => draw.i18n.tr_args(
            "hist.import.done",
            &[("count", MessageArg::Text(grouped(n)))],
            None,
        ),
    };
    let response = ui.label(
        RichText::new(&text)
            .size(12.0)
            .color(draw.theme.palette().text_secondary),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Status, true, &text));
    a11y::annotate(ui.ctx(), &response, &wid(&["import", "status"]));
}

/// The import overlay (520 px): the folder with Browse, two switches and a status line in the body; Cancel and Import in the
/// footer.
pub fn render_import(
    ui: &mut Ui,
    draw: &Draw<'_>,
    draft: &mut ImportDraft,
    status: Option<ImportStatus>,
) -> Option<ImportEvent> {
    let title = draw.i18n.tr("hist.import.title");
    let id = wid(&["import"]);
    let close = draw.i18n.tr("hist.close");
    let x = wid(&["import", "x"]);
    let spec = card_spec(&id, &title, 520.0, (Icon::FolderInput, Some(&x), &close));
    // Import needs a folder; the body tells the footer once the box was edited this frame
    let can_run = Cell::new(can_import(draft, status));
    let outcome = overlay_card(
        ui.ctx(),
        draw.theme,
        &spec,
        |ui, _| render_import_body(ui, draw, (draft, status), &can_run),
        |ui, _| render_import_footer(ui, draw, can_run.get()),
    );
    // Browse is read before the footer; Escape, a press outside and the head's X cancel
    outcome
        .body
        .or(outcome.foot)
        .or((outcome.close || outcome.cancelled).then_some(ImportEvent::Cancel))
}

/// The body of the import overlay: the folder box with Browse, the two switches and, once a run started, the status line.
fn render_import_body(
    ui: &mut Ui,
    draw: &Draw<'_>,
    state: (&mut ImportDraft, Option<ImportStatus>),
    can_run: &Cell<bool>,
) -> Option<ImportEvent> {
    let (draft, status) = state;
    let event = render_import_folder(ui, draw, &mut draft.folder);
    toggle(
        ui,
        draw.theme,
        &wid(&["import", "images"]),
        &draw.i18n.tr("hist.import.only-images"),
        &mut draft.only_images,
        ToggleKind::Checkbox,
        true,
    );
    toggle(
        ui,
        draw.theme,
        &wid(&["import", "skip"]),
        &draw.i18n.tr("hist.import.skip"),
        &mut draft.skip_duplicates,
        ToggleKind::Checkbox,
        true,
    );
    // The status line shows once a run started
    if let Some(status) = status {
        render_import_status(ui, draw, status);
    }
    // The footer enables Import by the folder as it is after this frame's typing
    can_run.set(can_import(draft, status));
    event
}

/// The folder box and the Browse button after it, 8 px apart (`.h.g8`); Browse asks the platform's folder picker.
fn render_import_folder(ui: &mut Ui, draw: &Draw<'_>, folder: &mut String) -> Option<ImportEvent> {
    let label = draw.i18n.tr("hist.import.browse");
    let browse_id = wid(&["import", "browse"]);
    let spec = ButtonSpec {
        id: &browse_id,
        label: &label,
        icon: None,
        hint: None,
        variant: ButtonVariant::Default,
        active: false,
        enabled: true,
        height: H_MD,
    };
    // The box takes what Browse leaves of the row
    let box_width = ui.available_width() - measure_button_ex(ui, &spec) - 8.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        field(
            ui,
            draw,
            &["import", "folder"],
            &draw.i18n.tr("hist.import.folder"),
            folder,
            (box_width, true),
        );
        // The button sits on the box's line, under the label's height
        ui.vertical(|ui| {
            ui.add_space(24.0);
            sx_ui_kit::widgets::button_ex(ui, draw.theme, &spec).clicked()
        })
        .inner
    })
    .inner
    .then_some(ImportEvent::Browse)
}

/// Cancel and Import; Import needs a folder and waits while a run is on.
fn render_import_footer(ui: &mut Ui, draw: &Draw<'_>, can_run: bool) -> Option<ImportEvent> {
    // Right to left: Import first, then Cancel to its left
    let run = button(
        ui,
        draw.theme,
        &wid(&["import", "run"]),
        &draw.i18n.tr("hist.import.run"),
        ButtonVariant::Default,
        true,
        can_run,
    );
    let cancel = button(
        ui,
        draw.theme,
        &wid(&["import", "cancel"]),
        &draw.i18n.tr("hist.cancel"),
        ButtonVariant::Default,
        false,
        true,
    );
    run.clicked()
        .then_some(ImportEvent::Run)
        .or(cancel.clicked().then_some(ImportEvent::Cancel))
}

/// The edit-item overlay (560 px): every field of the row in two columns, the date read-only, the tags one `key=value` per line;
/// Cancel and Save in the footer.
pub fn render_edit_item(ui: &mut Ui, draw: &Draw<'_>, draft: &mut EditDraft) -> Option<EditAnswer> {
    let title = draw.i18n.tr("hist.edit.title");
    let id = wid(&["edit"]);
    let close = draw.i18n.tr("hist.close");
    let x = wid(&["edit", "x"]);
    let spec = card_spec(&id, &title, 560.0, (Icon::Pencil, Some(&x), &close));
    let outcome = overlay_card(
        ui.ctx(),
        draw.theme,
        &spec,
        |ui, _| render_edit_fields(ui, draw, draft),
        |ui, _| render_edit_footer(ui, draw),
    );
    // The footer's answer wins; Escape, a press outside and the head's X cancel
    outcome
        .foot
        .or((outcome.close || outcome.cancelled).then_some(EditAnswer::Cancel))
}

/// Two fields side by side (`.grid.cols2`: 8 px between the columns): the labels come first, then the texts and whether each
/// takes input. The second may be absent for an odd last row.
fn render_field_pair(
    ui: &mut Ui,
    draw: &Draw<'_>,
    left: (&[&str], &str, &mut String, bool),
    right: Option<(&[&str], &str, &mut String, bool)>,
) {
    // Each column is half the body less half the gap
    let half = (ui.available_width() - 8.0) / 2.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        field(ui, draw, left.0, left.1, left.2, (half, left.3));
        // An odd last row has one column
        if let Some(right) = right {
            field(ui, draw, right.0, right.1, right.2, (half, right.3));
        }
    });
}

/// The fields of the edit-item overlay.
fn render_edit_fields(ui: &mut Ui, draw: &Draw<'_>, draft: &mut EditDraft) {
    // The labels come from the window's translations
    let t = |key: &str| draw.i18n.tr(key);
    // The date is shown as the list shows it and cannot be edited
    let mut date = super::logic::date_text(&draft.date_time);
    // The file name and path, the date and the type, the host and the URL, the thumbnail and deletion URLs, the short URL
    render_field_pair(
        ui,
        draw,
        (
            &["edit", "filename"],
            &t("hist.col.name"),
            &mut draft.file_name,
            true,
        ),
        Some((
            &["edit", "filepath"],
            &t("hist.edit.filepath"),
            &mut draft.file_path,
            true,
        )),
    );
    render_field_pair(
        ui,
        draw,
        (&["edit", "date"], &t("hist.col.date"), &mut date, false),
        Some((
            &["edit", "type"],
            &t("hist.edit.type"),
            &mut draft.item_type,
            true,
        )),
    );
    render_field_pair(
        ui,
        draw,
        (&["edit", "host"], &t("hist.edit.host"), &mut draft.host, true),
        Some((&["edit", "url"], &t("hist.col.url"), &mut draft.url, true)),
    );
    render_field_pair(
        ui,
        draw,
        (
            &["edit", "thumbnailurl"],
            &t("hist.edit.thumbnail-url"),
            &mut draft.thumbnail_url,
            true,
        ),
        Some((
            &["edit", "deletionurl"],
            &t("hist.edit.deletion-url"),
            &mut draft.deletion_url,
            true,
        )),
    );
    render_field_pair(
        ui,
        draw,
        (
            &["edit", "shorturl"],
            &t("hist.edit.short-url"),
            &mut draft.short_url,
            true,
        ),
        None,
    );
    // The tags are one `key=value` pair per line, with the hint under the box
    render_edit_tags(ui, draw, &mut draft.tags);
}

/// The tags box (full width) and its hint (`.field .hint`: 12 px, tertiary).
fn render_edit_tags(ui: &mut Ui, draw: &Draw<'_>, tags: &mut String) {
    let id = wid(&["edit", "tags"]);
    let label = draw.i18n.tr("hist.edit.tags");
    // The label, the box and the hint form one block with a 6 px gap
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        render_field_label(ui, draw, &label);
        let spec = TextFieldSpec {
            id: &id,
            label: &label,
            hint: "",
            kind: TextKind::Multiline,
            invalid: false,
            enabled: true,
            width: ui.available_width(),
        };
        text_field(ui, draw.theme, &spec, tags);
        ui.label(
            RichText::new(draw.i18n.tr("hist.edit.tags-hint"))
                .size(12.0)
                .color(draw.theme.palette().text_tertiary),
        );
    });
}

/// Cancel and Save of the edit-item overlay.
fn render_edit_footer(ui: &mut Ui, draw: &Draw<'_>) -> Option<EditAnswer> {
    let save = button(
        ui,
        draw.theme,
        &wid(&["edit", "save"]),
        &draw.i18n.tr("hist.save"),
        ButtonVariant::Default,
        true,
        true,
    );
    let cancel = button(
        ui,
        draw.theme,
        &wid(&["edit", "cancel"]),
        &draw.i18n.tr("hist.cancel"),
        ButtonVariant::Default,
        false,
        true,
    );
    save.clicked()
        .then_some(EditAnswer::Save)
        .or(cancel.clicked().then_some(EditAnswer::Cancel))
}

/// "Open file?" before a file the image window cannot show (460 px): the question in the body, Cancel and Open in the footer;
/// Open has the focus when it opens.
pub fn render_open_prompt(ui: &mut Ui, draw: &Draw<'_>, path: &str) -> Option<ConfirmAnswer> {
    let title = draw.i18n.tr("hist.prompt.open.title");
    let message = draw.i18n.tr_args(
        "hist.prompt.open.message",
        &[("path", MessageArg::Text(path.to_owned()))],
        None,
    );
    let id = wid(&["prompt", "open"]);
    let spec = OverlayCardSpec {
        role: egui::accesskit::Role::AlertDialog,
        child_focus: true,
        ..card_spec(&id, &title, 460.0, (Icon::Pencil, None, ""))
    };
    let outcome = overlay_card(
        ui.ctx(),
        draw.theme,
        &spec,
        |ui, _| {
            ui.label(RichText::new(&message).color(draw.theme.palette().text_secondary));
        },
        |ui, opened| render_open_buttons(ui, draw, opened),
    );
    // Escape and a press outside cancel
    outcome
        .foot
        .or(outcome.cancelled.then_some(ConfirmAnswer::Cancel))
}

/// Open at the right end and Cancel before it; Open takes the focus when the question opens.
fn render_open_buttons(ui: &mut Ui, draw: &Draw<'_>, opened: bool) -> Option<ConfirmAnswer> {
    let open = button(
        ui,
        draw.theme,
        &wid(&["prompt", "open", "ok"]),
        &draw.i18n.tr("hist.prompt.open.confirm"),
        ButtonVariant::Default,
        true,
        true,
    );
    let cancel = button(
        ui,
        draw.theme,
        &wid(&["prompt", "open", "cancel"]),
        &draw.i18n.tr("hist.cancel"),
        ButtonVariant::Default,
        false,
        true,
    );
    // The freshly opened question starts with the focus on the default button
    render_open_focus(&open, opened);
    open.clicked()
        .then_some(ConfirmAnswer::Confirm)
        .or(cancel.clicked().then_some(ConfirmAnswer::Cancel))
}

/// Gives the default button the focus when the question just opened.
fn render_open_focus(response: &egui::Response, wanted: bool) {
    // Only a freshly opened question asks
    if wanted {
        response.request_focus();
    }
}

/// The settings overlay (460 px; 520 px for the image window): the image window's own settings first, then the remember-search
/// switch; Done closes.
pub fn render_settings(
    ui: &mut Ui,
    draw: &Draw<'_>,
    remember: &mut bool,
    image: Option<&mut ImageSettings>,
) -> SettingsOutcome {
    // The image window has its own title and a wider card
    let title = draw.i18n.tr(settings_title_key(draw.image));
    let id = wid(&["settings"]);
    let close = draw.i18n.tr("hist.close");
    let x = wid(&["settings", "x"]);
    // The image window's settings card is the wider one
    let width = if draw.image { 520.0 } else { 460.0 };
    let spec = card_spec(&id, &title, width, (Icon::Settings, Some(&x), &close));
    let outcome = overlay_card(
        ui.ctx(),
        draw.theme,
        &spec,
        |ui, _| render_settings_body(ui, draw, remember, image),
        |ui, _| render_done_button(ui, draw),
    );
    SettingsOutcome {
        remember_changed: outcome.body,
        closed: outcome.foot || outcome.close || outcome.cancelled,
    }
}

/// The body of the settings overlay; true when the remember-search switch changed.
fn render_settings_body(
    ui: &mut Ui,
    draw: &Draw<'_>,
    remember: &mut bool,
    image: Option<&mut ImageSettings>,
) -> bool {
    // Only the image window has the thumbnail and batch options
    if let Some(image) = image {
        render_image_settings(ui, draw, image);
    }
    toggle(
        ui,
        draw.theme,
        &wid(&["settings", "remember"]),
        &draw.i18n.tr("hist.settings.remember"),
        remember,
        ToggleKind::Switch,
        true,
    )
    .changed()
}

/// The primary Done button of the settings footer; true when pressed.
fn render_done_button(ui: &mut Ui, draw: &Draw<'_>) -> bool {
    button(
        ui,
        draw.theme,
        &wid(&["settings", "done"]),
        &draw.i18n.tr("hist.settings.done"),
        ButtonVariant::Default,
        true,
        true,
    )
    .clicked()
}

/// One number field of the settings overlay.
fn number(ui: &mut Ui, draw: &Draw<'_>, part: &str, label: &str, range: (f64, f64, f64), value: &mut f64) {
    let id = wid(&["settings", part]);
    let spec = NumberFieldSpec {
        id: &id,
        label,
        min: range.0,
        max: range.1,
        step: range.2,
        enabled: true,
        width: 200.0,
        suffix: None,
    };
    // The label sits above its control (`.field`: 6 px between them)
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        render_field_label(ui, draw, label);
        number_field(ui, draw.theme, &spec, value);
    });
}

/// One switch of the settings overlay.
fn switch(ui: &mut Ui, draw: &Draw<'_>, part: &str, label: &str, on: &mut bool) {
    toggle(
        ui,
        draw.theme,
        &wid(&["settings", part]),
        label,
        on,
        ToggleKind::Switch,
        true,
    );
}

/// The thumbnail and batch options only the image history has.
fn render_image_settings(ui: &mut Ui, draw: &Draw<'_>, image: &mut ImageSettings) {
    // The labels come from the window's translations
    let t = |key: &str| draw.i18n.tr(key);
    // Tile size, header, batch size, then the three loading switches
    number(
        ui,
        draw,
        "width",
        &t("hist.settings.width"),
        (32.0, 800.0, 10.0),
        &mut image.width,
    );
    number(
        ui,
        draw,
        "height",
        &t("hist.settings.height"),
        (32.0, 800.0, 10.0),
        &mut image.height,
    );
    render_header_select(ui, draw, &mut image.header);
    number(
        ui,
        draw,
        "batch",
        &t("hist.settings.batch"),
        (0.0, 100_000.0, 50.0),
        &mut image.batch,
    );
    switch(
        ui,
        draw,
        "autoload",
        &t("hist.settings.autoload"),
        &mut image.autoload,
    );
    switch(
        ui,
        draw,
        "hide-missing",
        &t("hist.settings.hide-missing"),
        &mut image.hide_missing,
    );
    switch(
        ui,
        draw,
        "image-only",
        &t("hist.settings.image-only"),
        &mut image.image_only,
    );
}

/// The header position: None, Top or Bottom.
fn render_header_select(ui: &mut Ui, draw: &Draw<'_>, header: &mut String) {
    // The stored values and the labels they show, in menu order
    let values = ["None", "Top", "Bottom"];
    let labels = [
        draw.i18n.tr("hist.settings.header-none"),
        draw.i18n.tr("hist.settings.header-top"),
        draw.i18n.tr("hist.settings.header-bottom"),
    ];
    let options: Vec<SelectOption<'_>> = labels
        .iter()
        .map(|l| SelectOption {
            label: l,
            enabled: true,
        })
        .collect();
    let mut index = values.iter().position(|v| *v == header.as_str());
    let id = wid(&["settings", "header"]);
    let label = draw.i18n.tr("hist.settings.header");
    let spec = SelectSpec {
        id: &id,
        label: &label,
        options: &options,
        placeholder: "",
        enabled: true,
        width: 240.0,
    };
    // The label sits above its control, then a pick writes the stored value back
    let picked = ui
        .vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            render_field_label(ui, draw, &label);
            select(ui, draw.theme, &spec, &mut index).changed()
        })
        .inner;
    // A pick writes the stored value of the chosen entry
    if picked && let Some(value) = index.and_then(|i| values.get(i)) {
        *header = (*value).to_owned();
    }
}
