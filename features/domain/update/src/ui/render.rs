//! Drawing of the update window (S-COM-08). Every branch is one `render_*` call (convention §8).
//!
//! Original: `UpdateMessageWindow`. Ported from: `$TS packages/ui-dom/src/update/update-message-window.tsx`: the title,
//! the two version rows, the question (replaced by the download status after Yes), the changelog link, the progress bar
//! and the footer with No then Yes.

use super::model::UpdateView;
use egui::{RichText, Ui, accesskit};
use sx_kernel::i18n::I18n;
use sx_ui_kit::a11y::{annotate, describe_ui, set_label};
use sx_ui_kit::icons::{self, Icon};
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, button, progress_bar};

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

/// The size of the title glyph.
const HEAD_ICON: f32 = 20.0;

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

/// A text node with a stable id.
fn render_text(ui: &mut Ui, look: &Look<'_>, id: &str, text: &str) {
    let label = ui.label(RichText::new(text).color(look.theme.palette().text));
    annotate(ui.ctx(), &label, id);
    set_label(ui.ctx(), &label, text);
}

/// The title with its glyph.
fn render_head(ui: &mut Ui, look: &Look<'_>) {
    let title = look.i18n.tr("update-title");
    // The whole window is one group named by its title
    describe_ui(ui, accesskit::Role::Group, &title, "s-com-08");
    ui.horizontal(|ui| {
        // The glyph and the heading share a line
        icons::show(ui, Icon::Download, HEAD_ICON, look.theme.accent.start);
        let label = ui.heading(RichText::new(&title).color(look.theme.palette().text));
        annotate(ui.ctx(), &label, "s-com-08-title");
        set_label(ui.ctx(), &label, &title);
    });
}

/// The "(Pre-release)" marker after the latest version.
fn render_marker(ui: &mut Ui, look: &Look<'_>, view: &UpdateView) {
    // Stable releases carry no marker
    if !view.info.is_pre_release {
        return;
    }
    let text = look.i18n.tr("update-pre-release");
    let label = ui.label(RichText::new(&text).color(look.theme.palette().warning));
    annotate(ui.ctx(), &label, "s-com-08-pre-release");
    set_label(ui.ctx(), &label, &text);
}

/// One row: the name of the version and its number.
fn render_version(ui: &mut Ui, look: &Look<'_>, (key, id): (&str, &str), value: &str) {
    render_text(ui, look, id, &look.i18n.tr(key));
    render_text(ui, look, &format!("{id}-value"), value);
}

/// The running and the offered version.
fn render_versions(ui: &mut Ui, look: &Look<'_>, view: &UpdateView) {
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
}

/// The question, or the download status once Yes was answered.
fn render_status(ui: &mut Ui, look: &Look<'_>, view: &UpdateView) {
    render_text(ui, look, "s-com-08-question", &look.i18n.tr(get_status_key(view)));
}

/// The changelog link; it stays for the whole life of the window.
fn render_changelog(ui: &mut Ui, look: &Look<'_>) -> Option<UpdateAction> {
    let text = look.i18n.tr("update-changelog");
    button(
        ui,
        look.theme,
        "s-com-08-changelog",
        &text,
        ButtonVariant::Transparent,
        false,
        true,
    )
    .clicked()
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

/// One footer button; reports `action` when pressed.
fn render_answer(
    ui: &mut Ui,
    look: &Look<'_>,
    (id, key): (&str, &str),
    primary: bool,
    action: UpdateAction,
) -> Option<UpdateAction> {
    let text = look.i18n.tr(key);
    button(ui, look.theme, id, &text, ButtonVariant::Default, primary, true)
        .clicked()
        .then_some(action)
}

/// The footer: No, then Yes as the primary button; gone once Yes was answered.
fn render_footer(ui: &mut Ui, look: &Look<'_>, view: &UpdateView) -> Option<UpdateAction> {
    // After Yes the footer disappears and the download runs on
    if is_downloading(view) {
        return None;
    }
    ui.horizontal(|ui| {
        let no = render_answer(ui, look, ("s-com-08-no", "update-no"), false, UpdateAction::No);
        let yes = render_answer(ui, look, ("s-com-08-yes", "update-yes"), true, UpdateAction::Yes);
        no.or(yes)
    })
    .inner
}

/// The whole window contents; returns what the user asked for (at most one action per frame).
pub fn render_update(ui: &mut Ui, look: &Look<'_>, view: &UpdateView) -> Option<UpdateAction> {
    // Title, versions and the question (or the download status), in the order of the `$TS` window
    render_head(ui, look);
    render_versions(ui, look, view);
    render_status(ui, look, view);
    let link = render_changelog(ui, look);
    render_progress(ui, look, view);
    let answer = render_footer(ui, look, view);
    link.or(answer)
}
