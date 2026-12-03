//! The in-window overlays besides the statistics and the prompts: import, edit item, the open-file question and the
//! settings (S-HIST-01, S-HIST-02). Each function draws one overlay and returns what the user did this frame.
//!
//! Original: `HistoryImportOverlay`, `HistoryItemEditOverlay`, `HistorySettingsOverlay`, `ImageHistorySettingsOverlay`.
//! Ported from: `$TS packages/ui-dom/src/history/modals.tsx`.

use super::logic::{
    EditDraft, ImageSettings, ImportDraft, ImportStatus, can_import, grouped, settings_title_key,
};
use super::render::{ConfirmAnswer, Draw, wid};
use egui::{Align, Layout, RichText, Ui};
use sx_contracts::message::MessageArg;
use sx_ui_kit::a11y;
use sx_ui_kit::widgets::{
    ButtonVariant, DialogButton, DialogSpec, MessageDialogSpec, MessageKind, NumberFieldSpec, SelectOption,
    SelectSpec, TextFieldSpec, TextKind, ToggleKind, button, dialog, message_dialog, number_field, select,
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

/// A standard dialog spec of this window's overlays.
fn spec<'a>(id: &'a str, title: &'a str, width: f32, child_focus: bool) -> DialogSpec<'a> {
    DialogSpec {
        id,
        title,
        width,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus,
    }
}

/// A one-line text field of an overlay.
fn field(
    ui: &mut Ui,
    draw: &Draw<'_>,
    parts: &[&str],
    label: &str,
    text: &mut String,
    enabled: bool,
) -> bool {
    let id = wid(parts);
    let spec = TextFieldSpec {
        id: &id,
        label,
        hint: "",
        kind: TextKind::Single,
        invalid: false,
        enabled,
        width: 440.0,
    };
    text_field(ui, draw.theme, &spec, text).changed()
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
    let response = ui.label(RichText::new(&text).color(draw.theme.palette().text_secondary));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Status, true, &text));
    a11y::annotate(ui.ctx(), &response, &wid(&["import", "status"]));
}

/// The import overlay: a folder, Browse, two switches, a status line, Cancel and Import.
pub fn render_import(
    ui: &mut Ui,
    draw: &Draw<'_>,
    draft: &mut ImportDraft,
    status: Option<ImportStatus>,
) -> Option<ImportEvent> {
    let title = draw.i18n.tr("hist.import.title");
    let id = wid(&["import"]);
    let outcome = dialog(ui.ctx(), draw.theme, &spec(&id, &title, 520.0, false), |ui| {
        ui.label(RichText::new(&title).strong());
        let mut event = None;
        ui.horizontal(|ui| {
            field(
                ui,
                draw,
                &["import", "folder"],
                &draw.i18n.tr("hist.import.folder"),
                &mut draft.folder,
                true,
            );
            // Browse asks the platform's folder picker
            let browse = button(
                ui,
                draw.theme,
                &wid(&["import", "browse"]),
                &draw.i18n.tr("hist.import.browse"),
                ButtonVariant::Default,
                false,
                true,
            );
            event = browse.clicked().then_some(ImportEvent::Browse);
        });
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
        event.or(render_import_footer(ui, draw, can_import(draft, status)))
    });
    // The footer's answer wins; Escape or a press outside cancels
    outcome.inner.or(outcome.cancelled.then_some(ImportEvent::Cancel))
}

/// Cancel and Import; Import needs a folder and waits while a run is on.
fn render_import_footer(ui: &mut Ui, draw: &Draw<'_>, can_run: bool) -> Option<ImportEvent> {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
    })
    .inner
}

/// The edit-item overlay: every field of the row, the date read-only, the tags one `key=value` per line.
pub fn render_edit_item(ui: &mut Ui, draw: &Draw<'_>, draft: &mut EditDraft) -> Option<EditAnswer> {
    let title = draw.i18n.tr("hist.edit.title");
    let id = wid(&["edit"]);
    let outcome = dialog(ui.ctx(), draw.theme, &spec(&id, &title, 560.0, false), |ui| {
        ui.label(RichText::new(&title).strong());
        render_edit_fields(ui, draw, draft);
        render_edit_footer(ui, draw)
    });
    // The footer's answer wins; Escape or a press outside cancels
    outcome.inner.or(outcome.cancelled.then_some(EditAnswer::Cancel))
}

/// The fields of the edit-item overlay.
fn render_edit_fields(ui: &mut Ui, draw: &Draw<'_>, draft: &mut EditDraft) {
    // The labels come from the window's translations
    let t = |key: &str| draw.i18n.tr(key);
    // The file name and path come first
    field(
        ui,
        draw,
        &["edit", "filename"],
        &t("hist.col.name"),
        &mut draft.file_name,
        true,
    );
    field(
        ui,
        draw,
        &["edit", "filepath"],
        &t("hist.edit.filepath"),
        &mut draft.file_path,
        true,
    );
    // The date is shown as the list shows it and cannot be edited
    let mut date = super::logic::date_text(&draft.date_time);
    field(ui, draw, &["edit", "date"], &t("hist.col.date"), &mut date, false);
    // Then the type and the upload result: host, URL, thumbnail, deletion and shortened URLs
    field(
        ui,
        draw,
        &["edit", "type"],
        &t("hist.edit.type"),
        &mut draft.item_type,
        true,
    );
    field(
        ui,
        draw,
        &["edit", "host"],
        &t("hist.edit.host"),
        &mut draft.host,
        true,
    );
    field(
        ui,
        draw,
        &["edit", "url"],
        &t("hist.col.url"),
        &mut draft.url,
        true,
    );
    field(
        ui,
        draw,
        &["edit", "thumbnailurl"],
        &t("hist.edit.thumbnail-url"),
        &mut draft.thumbnail_url,
        true,
    );
    field(
        ui,
        draw,
        &["edit", "deletionurl"],
        &t("hist.edit.deletion-url"),
        &mut draft.deletion_url,
        true,
    );
    field(
        ui,
        draw,
        &["edit", "shorturl"],
        &t("hist.edit.short-url"),
        &mut draft.short_url,
        true,
    );
    // The tags are one `key=value` pair per line
    let tags_id = wid(&["edit", "tags"]);
    let tags = TextFieldSpec {
        id: &tags_id,
        label: &t("hist.edit.tags"),
        hint: "",
        kind: TextKind::Multiline,
        invalid: false,
        enabled: true,
        width: 440.0,
    };
    text_field(ui, draw.theme, &tags, &mut draft.tags);
    ui.label(RichText::new(t("hist.edit.tags-hint")).color(draw.theme.palette().text_secondary));
}

/// Cancel and Save of the edit-item overlay.
fn render_edit_footer(ui: &mut Ui, draw: &Draw<'_>) -> Option<EditAnswer> {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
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
    })
    .inner
}

/// "Open file?" before a file the image window cannot show: Open or Cancel.
pub fn render_open_prompt(ui: &mut Ui, draw: &Draw<'_>, path: &str) -> Option<ConfirmAnswer> {
    let title = draw.i18n.tr("hist.prompt.open.title");
    let message = draw.i18n.tr_args(
        "hist.prompt.open.message",
        &[("path", MessageArg::Text(path.to_owned()))],
        None,
    );
    let confirm = draw.i18n.tr("hist.prompt.open.confirm");
    let cancel = draw.i18n.tr("hist.cancel");
    let buttons = [
        DialogButton {
            id: &wid(&["prompt", "open", "ok"]),
            label: &confirm,
            primary: true,
        },
        DialogButton {
            id: &wid(&["prompt", "open", "cancel"]),
            label: &cancel,
            primary: false,
        },
    ];
    let spec = MessageDialogSpec {
        id: &wid(&["prompt", "open"]),
        title: &title,
        message: &message,
        kind: MessageKind::Info,
        buttons: &buttons,
        default: 0,
        cancel: Some(1),
    };
    // The first button confirms, the other cancels
    message_dialog(ui.ctx(), draw.theme, &spec).map(|i| {
        // Button 0 is Open
        if i == 0 {
            ConfirmAnswer::Confirm
        } else {
            ConfirmAnswer::Cancel
        }
    })
}

/// The settings overlay: the image window's own settings first, then the remember-search switch; Done closes.
pub fn render_settings(
    ui: &mut Ui,
    draw: &Draw<'_>,
    remember: &mut bool,
    image: Option<&mut ImageSettings>,
) -> SettingsOutcome {
    // The image window has its own title
    let title = draw.i18n.tr(settings_title_key(draw.image));
    let id = wid(&["settings"]);
    let outcome = dialog(ui.ctx(), draw.theme, &spec(&id, &title, 520.0, false), |ui| {
        ui.label(RichText::new(&title).strong());
        // Only the image window has the thumbnail and batch options
        if let Some(image) = image {
            render_image_settings(ui, draw, image);
        }
        let changed = toggle(
            ui,
            draw.theme,
            &wid(&["settings", "remember"]),
            &draw.i18n.tr("hist.settings.remember"),
            remember,
            ToggleKind::Switch,
            true,
        )
        .changed();
        let done = button(
            ui,
            draw.theme,
            &wid(&["settings", "done"]),
            &draw.i18n.tr("hist.settings.done"),
            ButtonVariant::Default,
            true,
            true,
        )
        .clicked();
        (changed, done)
    });
    SettingsOutcome {
        remember_changed: outcome.inner.0,
        closed: outcome.inner.1 || outcome.cancelled,
    }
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
    };
    number_field(ui, draw.theme, &spec, value);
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
    let spec = SelectSpec {
        id: &id,
        label: &draw.i18n.tr("hist.settings.header"),
        options: &options,
        placeholder: "",
        enabled: true,
        width: 240.0,
    };
    // A pick writes the stored value back
    if select(ui, draw.theme, &spec, &mut index).changed()
        && let Some(value) = index.and_then(|i| values.get(i))
    {
        *header = (*value).to_owned();
    }
}
