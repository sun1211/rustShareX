//! Drawing of the directory indexer window (S-TOOL-21). Every branch is one `render_*` call (convention §8).

use super::model::{IndexerAction, IndexerView};
use crate::data_tools::ui::kit::{
    AreaLook, FieldLook, Look, render_area, render_button, render_card, render_check, render_field,
    render_muted, render_number, render_progress, render_radio, render_text,
};
use egui::Ui;

/// The folder field with Browse and Generate.
fn render_folder(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    // The steps below run in order in `render_folder`
    ui.horizontal(|ui| {
        let field = FieldLook {
            id: "s-ix-folder",
            label: "indexer-folder",
            hint: "",
            enabled: !view.generating,
            width: 420.0,
        };
        render_field(ui, look, out, &field, &view.folder, IndexerAction::Folder);
        let browse = ("s-ix-browse", "indexer-browse");
        render_button(ui, look, out, browse, IndexerAction::Browse, !view.generating);
        let generate = ("s-ix-generate", "indexer-generate");
        render_button(
            ui,
            look,
            out,
            generate,
            IndexerAction::Generate,
            view.can_generate,
        );
    });
}

/// The format picker and the options every format has.
fn render_common(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    // The steps below run in order in `render_common`
    let s = &view.settings;
    let ids = [
        "s-ix-format-html",
        "s-ix-format-txt",
        "s-ix-format-xml",
        "s-ix-format-json",
    ];
    let options: Vec<(&str, String)> = ids.iter().copied().zip(view.formats.iter().cloned()).collect();
    render_radio(
        ui,
        look,
        out,
        ("s-ix-format", "indexer-format"),
        &options,
        view.format,
        IndexerAction::Format,
    );
    let depth = f64::from(s.max_depth_level);
    render_number(
        ui,
        look,
        out,
        ("s-ix-depth", "indexer-depth"),
        (0.0, 64.0, 1.0),
        depth,
        IndexerAction::Depth,
    );
    render_check(
        ui,
        look,
        out,
        ("s-ix-skip-hidden-folders", "indexer-skip-hidden-folders"),
        s.skip_hidden_folders,
        IndexerAction::SkipHiddenFolders,
        true,
    );
    render_check(
        ui,
        look,
        out,
        ("s-ix-skip-hidden-files", "indexer-skip-hidden-files"),
        s.skip_hidden_files,
        IndexerAction::SkipHiddenFiles,
        true,
    );
    render_check(
        ui,
        look,
        out,
        ("s-ix-folders-only", "indexer-folders-only"),
        s.skip_files,
        IndexerAction::FoldersOnly,
        true,
    );
    render_check(
        ui,
        look,
        out,
        ("s-ix-show-sizes", "indexer-show-sizes"),
        s.show_size_info,
        IndexerAction::ShowSizes,
        true,
    );
    render_check(
        ui,
        look,
        out,
        ("s-ix-footer", "indexer-footer"),
        s.add_footer,
        IndexerAction::Footer,
        true,
    );
}

/// The options of the text format.
fn render_text_options(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    let s = &view.settings;
    let field = FieldLook {
        id: "s-ix-indentation",
        label: "indexer-indentation",
        hint: "",
        enabled: true,
        width: 160.0,
    };
    render_field(
        ui,
        look,
        out,
        &field,
        &s.indentation_text,
        IndexerAction::Indentation,
    );
    render_check(
        ui,
        look,
        out,
        ("s-ix-empty-line", "indexer-empty-line"),
        s.add_empty_line_after_folders,
        IndexerAction::EmptyLine,
        true,
    );
}

/// The option of the XML format.
fn render_xml_options(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    render_check(
        ui,
        look,
        out,
        ("s-ix-attributes", "indexer-attributes"),
        view.settings.use_attribute,
        IndexerAction::Attributes,
        true,
    );
}

/// The option of the JSON format.
fn render_json_options(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    render_check(
        ui,
        look,
        out,
        ("s-ix-parseable", "indexer-parseable"),
        view.settings.create_parseable_json,
        IndexerAction::Parseable,
        true,
    );
}

/// The options of the HTML format.
fn render_html_options(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    // The steps below run in order in `render_html_options`
    let s = &view.settings;
    render_check(
        ui,
        look,
        out,
        ("s-ix-display-path", "indexer-display-path"),
        s.display_path,
        IndexerAction::DisplayPath,
        true,
    );
    render_check(
        ui,
        look,
        out,
        ("s-ix-limit-path", "indexer-limit-path"),
        s.display_path_limited,
        IndexerAction::LimitPath,
        true,
    );
    render_check(
        ui,
        look,
        out,
        ("s-ix-custom-css", "indexer-custom-css"),
        s.use_custom_css_file,
        IndexerAction::CustomCss,
        true,
    );
    let field = FieldLook {
        id: "s-ix-css-path",
        label: "indexer-css-path",
        hint: "",
        enabled: s.use_custom_css_file,
        width: 360.0,
    };
    render_field(
        ui,
        look,
        out,
        &field,
        &s.custom_css_file_path,
        IndexerAction::CssPath,
    );
}

/// The card of the chosen format.
fn render_format_card(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    // One card per format, named by the format
    match view.format {
        1 => render_card(
            ui,
            look,
            "s-ix-card-txt",
            &look.i18n.tr("indexer-text-output"),
            |ui| render_text_options(ui, look, view, out),
        ),
        2 => render_card(
            ui,
            look,
            "s-ix-card-xml",
            &look.i18n.tr("indexer-xml-output"),
            |ui| render_xml_options(ui, look, view, out),
        ),
        3 => render_card(
            ui,
            look,
            "s-ix-card-json",
            &look.i18n.tr("indexer-json-output"),
            |ui| render_json_options(ui, look, view, out),
        ),
        _ => render_card(
            ui,
            look,
            "s-ix-card-html",
            &look.i18n.tr("indexer-html-output"),
            |ui| render_html_options(ui, look, view, out),
        ),
    }
}

/// The options card: the common options and those of the chosen format.
fn render_options(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    render_card(ui, look, "s-ix-options", &look.i18n.tr("indexer-options"), |ui| {
        render_common(ui, look, view, out)
    });
    render_format_card(ui, look, view, out);
}

/// The progress bar and the state line while generating.
fn render_progress_state(ui: &mut Ui, look: Look<'_>, view: &IndexerView) {
    // The bar only moves while generating
    if view.generating {
        render_progress(ui, look, "s-ix-progress", None);
    }
    render_muted(ui, look, "s-ix-state", &view.state);
}

/// The generated text as source.
fn render_source(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    let area = AreaLook {
        id: "s-ix-source",
        label: "indexer-output",
        hint: "",
        rows: 12,
        read_only: true,
        mono: true,
    };
    render_area(ui, look, out, &area, &view.source, |_| IndexerAction::Generate);
}

/// What replaces the source of an HTML index.
fn render_html_note(ui: &mut Ui, look: Look<'_>) {
    render_muted(ui, look, "s-ix-note", &look.i18n.tr("indexer-html-note"));
}

/// The output: source or the HTML note.
fn render_output(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    // HTML cannot be previewed, anything else is shown as text
    match view.html {
        true => render_html_note(ui, look),
        false => render_source(ui, look, view, out),
    }
}

/// Save as and Upload.
fn render_output_actions(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    ui.horizontal(|ui| {
        render_button(
            ui,
            look,
            out,
            ("s-ix-save", "indexer-save-as"),
            IndexerAction::Save,
            view.ready,
        );
        render_button(
            ui,
            look,
            out,
            ("s-ix-upload", "indexer-upload"),
            IndexerAction::Upload,
            view.ready,
        );
    });
}

/// The output card when there is output.
fn render_ready(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    render_card(ui, look, "s-ix-output", &look.i18n.tr("indexer-output"), |ui| {
        render_output(ui, look, view, out)
    });
}

/// The failure or the hint that says what to do.
fn render_hint(ui: &mut Ui, look: Look<'_>, view: &IndexerView) {
    // A failure replaces the hint
    match view.error.is_empty() {
        true => {
            render_text(ui, look, "s-ix-empty", &look.i18n.tr("indexer-hint-title"));
            render_muted(ui, look, "s-ix-hint", &look.i18n.tr("indexer-hint-body"));
        }
        false => {
            render_text(ui, look, "s-ix-error", &view.error);
        }
    }
}

/// The output, or the hint while there is none.
fn render_result(ui: &mut Ui, look: Look<'_>, view: &IndexerView, out: &mut Vec<IndexerAction>) {
    // Without output nothing can be saved
    match view.ready {
        true => render_ready(ui, look, view, out),
        false => render_hint(ui, look, view),
    }
}

/// Draws the whole window and returns what the user asked for.
pub fn show_indexer(ui: &mut Ui, look: Look<'_>, view: &IndexerView) -> Vec<IndexerAction> {
    // The steps below run in order in `show_indexer`
    let mut out = Vec::new();
    // Save as, Upload and the notice stay pinned so they are reachable however tall the options are
    egui::Panel::bottom("s-ix-actions").show(ui, |ui| {
        render_output_actions(ui, look, view, &mut out);
        render_muted(ui, look, "s-ix-notice", &view.notice);
    });
    egui::ScrollArea::vertical().show(ui, |ui| {
        render_folder(ui, look, view, &mut out);
        render_options(ui, look, view, &mut out);
        render_progress_state(ui, look, view);
        render_result(ui, look, view, &mut out);
    });
    out
}
