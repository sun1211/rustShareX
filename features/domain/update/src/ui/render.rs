//! Drawing of the update window (S-COM-08). Every branch is one `render_*` call (convention §8).
//!
//! Original: `UpdateMessageWindow`. Ported from: `$TS packages/ui-dom/src/update/update-message-window.tsx`: the head with its
//! tile and title, the two version rows, the question (replaced by the download status after Yes), the changelog link, the
//! progress bar and the footer with No then Yes.

use super::model::UpdateView;
use egui::{Align, Layout, RichText, Ui, vec2};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::{annotate, set_label};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::theme::generated::H_MD;
use sx_ui_kit::widgets::{
    ButtonSpec, ButtonVariant, DialogHead, DialogWindowSpec, HeadTile, TileTone, button_ex, dialog_window,
    progress_bar, text_link,
};

/// The theme and the translations the window is drawn with.
pub struct Look<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Translations.
    pub i18n: &'a I18n,
}

/// What the user asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateAction {
    /// Yes: download and install.
    Yes,
    /// No: stop the checks of this session.
    No,
    /// The changelog link: open the release page.
    OpenChangelog,
}

/// The width of the label column of the version list and the gap after it (`.kv { grid-template-columns: 180px 1fr; gap: 6px 14px }`).
const LABEL_WIDTH: f32 = 180.0;
const COLUMN_GAP: f32 = 14.0;
/// The space between the two rows of the list, and the margin the list has above and below (`dl { margin: 1em 0 }`).
const ROW_GAP: f32 = 6.0;
const LIST_MARGIN: f32 = 13.0;
/// The line of every text of the body (13 px on the body line).
const LINE: f32 = 18.0;
/// The size of the link (`button.link`).
const LINK_SIZE: f32 = 13.0;

/// The text of the question or, once answered, of the download status.
fn get_status_key(view: &UpdateView) -> &'static str {
    // After Yes the status replaces the question; a portable build only downloads the file
    match (view.progress, view.portable) {
        (Some(_), _) => "update-downloading",
        (None, true) => "update-ask-portable",
        (None, false) => "update-ask",
    }
}

/// The share of the download, 0.0 to 1.0.
fn get_fraction(percent: u8) -> f32 {
    f32::from(percent) / 100.0
}

/// Whether Yes was answered and the install runs.
fn is_downloading(view: &UpdateView) -> bool {
    view.progress.is_some()
}

/// A text node with a stable id: 13 px on the body line, in the text colour or (`muted`) the secondary one.
fn render_text(ui: &mut Ui, look: &Look<'_>, (id, text): (&str, &str), muted: bool) {
    // The words are a node with an id, in the body's line
    let p = look.theme.palette();
    // A muted text is in the secondary colour
    let ink = match muted {
        true => p.text_secondary,
        false => p.text,
    };
    let label = ui.label(RichText::new(text).size(13.0).line_height(Some(LINE)).color(ink));
    annotate(ui.ctx(), &label, id);
    set_label(ui.ctx(), &label, text);
}

/// The "(Pre-release)" marker after the latest version.
fn render_marker(ui: &mut Ui, look: &Look<'_>, view: &UpdateView) {
    // Stable releases carry no marker
    if !view.info.is_pre_release {
        return;
    }
    let text = look.i18n.tr("update-pre-release");
    let label = ui.label(
        RichText::new(&text)
            .size(13.0)
            .line_height(Some(LINE))
            .color(look.theme.palette().warning),
    );
    annotate(ui.ctx(), &label, "s-com-08-pre-release");
    set_label(ui.ctx(), &label, &text);
}

/// One row: the name of the version in its column, then the number.
fn render_version(ui: &mut Ui, look: &Look<'_>, (key, id): (&str, &str), value: &str) {
    ui.allocate_ui_with_layout(vec2(LABEL_WIDTH, LINE), Layout::left_to_right(Align::Min), |ui| {
        // The column keeps its width whatever the label is
        ui.set_min_width(LABEL_WIDTH);
        render_text(ui, look, (id, &look.i18n.tr(key)), true);
    });
    render_text(ui, look, (&format!("{id}-value"), value), false);
}

/// The running and the offered version, 6 px apart.
fn render_versions(ui: &mut Ui, look: &Look<'_>, view: &UpdateView) {
    ui.scope(|ui| {
        // The rows are 6 px apart and the cells of a row 14 px
        ui.spacing_mut().item_spacing = vec2(COLUMN_GAP, ROW_GAP);
        // A row is as high as its text, not as a control
        ui.spacing_mut().interact_size.y = LINE;
        // The running version on one line, the offered one (with its marker) on the next
        ui.horizontal(|ui| {
            render_version(
                ui,
                look,
                ("update-current", "s-com-08-current"),
                &view.info.current_version,
            );
        });
        ui.horizontal(|ui| {
            render_version(
                ui,
                look,
                ("update-latest", "s-com-08-latest"),
                &view.info.latest_version,
            );
            render_marker(ui, look, view);
        });
    });
}

/// The question, or the download status once Yes was answered.
fn render_status(ui: &mut Ui, look: &Look<'_>, view: &UpdateView) {
    render_text(
        ui,
        look,
        ("s-com-08-question", &look.i18n.tr(get_status_key(view))),
        true,
    );
}

/// The changelog link in the middle of the window's width; it stays for the whole life of the window.
fn render_changelog(ui: &mut Ui, look: &Look<'_>) -> Option<UpdateAction> {
    let text = look.i18n.tr("update-changelog");
    ui.vertical_centered(|ui| text_link(ui, look.theme, "s-com-08-changelog", &text, LINK_SIZE).clicked())
        .inner
        .then_some(UpdateAction::OpenChangelog)
}

/// The progress bar, only while the install runs.
fn render_progress(ui: &mut Ui, look: &Look<'_>, view: &UpdateView) {
    // Before Yes there is no download to show
    let Some(percent) = view.progress else {
        return;
    };
    let width = ui.available_width();
    progress_bar(
        ui,
        look.theme,
        "s-com-08-progress",
        Some(get_fraction(percent)),
        width,
    );
}

/// The body: the version list between its margins, the question, the link and the progress.
fn render_body(ui: &mut Ui, look: &Look<'_>, view: &UpdateView) -> Option<UpdateAction> {
    // The list has 13 px of margin above and below it, besides the body's 14 px between blocks
    ui.add_space(LIST_MARGIN);
    render_versions(ui, look, view);
    ui.add_space(LIST_MARGIN);
    render_status(ui, look, view);
    let link = render_changelog(ui, look);
    render_progress(ui, look, view);
    link
}

/// One footer button; reports `action` when pressed. `primary` makes it the accent button.
fn render_answer(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, key): (&str, &str),
    primary: bool,
    action: UpdateAction,
) -> Option<UpdateAction> {
    let text = look.i18n.tr(key);
    // The accent button is the primary one
    let variant = match primary {
        true => ButtonVariant::Primary,
        false => ButtonVariant::Default,
    };
    let spec = ButtonSpec {
        id,
        label: &text,
        icon: None,
        hint: None,
        variant,
        active: false,
        enabled: true,
        height: H_MD,
    };
    button_ex(ui, look.theme, &spec).clicked().then_some(action)
}

/// The footer buttons, right to left: Yes (the accent one) at the edge, then No.
fn render_footer(ui: &mut Ui, look: &Look<'_>) -> Option<UpdateAction> {
    let yes = render_answer(ui, look, ("s-com-08-yes", "update-yes"), true, UpdateAction::Yes);
    let no = render_answer(ui, look, ("s-com-08-no", "update-no"), false, UpdateAction::No);
    no.or(yes)
}

/// The whole window contents; returns what the user asked for (at most one action per frame).
pub fn render_update(ui: &mut Ui, look: &Look<'_>, view: &UpdateView) -> Option<UpdateAction> {
    let title = look.i18n.tr("update-title");
    // The head is the 44 px tile and the title; after Yes the footer disappears and the download runs on
    let spec = DialogWindowSpec {
        id: "s-com-08",
        title: &title,
        head: Some(DialogHead {
            text: &title,
            text_id: Some("s-com-08-title"),
            subtitle: None,
            tile: Some(HeadTile {
                icon: Icon::Download,
                tone: TileTone::Accent,
                id: Some("s-com-08-icon"),
                label: "download",
            }),
        }),
        dismissable: false,
        footer: !is_downloading(view),
    };
    let shown = dialog_window(
        ui,
        look.theme,
        &spec,
        |ui, _| render_body(ui, look, view),
        |ui, _| render_footer(ui, look),
    );
    shown.body.or(shown.foot.flatten())
}
