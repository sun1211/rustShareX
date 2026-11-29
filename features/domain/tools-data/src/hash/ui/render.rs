//! Drawing of the hash checker window (S-TOOL-20). Every branch is one `render_*` call (convention §8).

use super::model::{HashAction, HashView, Match};
use crate::data_tools::ui::kit::{
    FieldLook, Look, SelectLook, render_button, render_card, render_check, render_field, render_muted,
    render_progress, render_select, render_text,
};
use egui::Ui;
use sx_ui_kit::a11y;

/// The translation key of the second/first box label by mode.
fn pick<'a>(compare: bool, when_on: &'a str, when_off: &'a str) -> &'a str {
    // Compare mode relabels the boxes
    match compare {
        true => when_on,
        false => when_off,
    }
}

/// One file row of the window.
struct Row<'a> {
    id: &'a str,
    browse_id: &'a str,
    label: &'a str,
    hint: &'a str,
    path: &'a str,
    edit: fn(String) -> HashAction,
    browse: HashAction,
    enabled: bool,
}

/// One file row: the path field and its Browse button.
fn render_file_row(ui: &mut Ui, look: Look<'_>, out: &mut Vec<HashAction>, row: Row<'_>) {
    ui.horizontal(|ui| {
        let field = FieldLook {
            id: row.id,
            label: row.label,
            hint: &look.i18n.tr(row.hint),
            enabled: row.enabled,
            width: 420.0,
        };
        render_field(ui, look, out, &field, row.path, row.edit);
        render_button(
            ui,
            look,
            out,
            (row.browse_id, "hash-browse"),
            row.browse,
            row.enabled,
        );
    });
}

/// The files card: compare box, the first file, the second file in compare mode, the algorithm.
fn render_files(ui: &mut Ui, look: Look<'_>, view: &HashView, out: &mut Vec<HashAction>) {
    // The steps below run in order in `render_files`
    let s = &view.state;
    let idle = !s.is_working;
    render_check(
        ui,
        look,
        out,
        ("s-hc-compare", "hash-compare"),
        s.compare_two_files,
        HashAction::Compare,
        idle,
    );
    let first = Row {
        id: "s-hc-first",
        browse_id: "s-hc-browse-first",
        label: "hash-file",
        hint: "hash-file-placeholder",
        path: &s.first_file_path,
        edit: HashAction::First,
        browse: HashAction::BrowseFirst,
        enabled: idle,
    };
    render_file_row(ui, look, out, first);
    render_second(ui, look, view, out);
    let ty = SelectLook {
        id: "s-hc-type",
        label: "hash-type",
        options: &view.algorithms,
        value: view.algorithm,
        enabled: idle,
    };
    render_select(ui, look, out, &ty, HashAction::Type);
}

/// The second file row, only in compare mode.
fn render_second(ui: &mut Ui, look: Look<'_>, view: &HashView, out: &mut Vec<HashAction>) {
    // Without compare mode there is no second file
    if !view.state.compare_two_files {
        return;
    }
    let s = &view.state;
    let row = Row {
        id: "s-hc-second",
        browse_id: "s-hc-browse-second",
        label: "hash-second",
        hint: "hash-second-placeholder",
        path: &s.second_file_path,
        edit: HashAction::Second,
        browse: HashAction::BrowseSecond,
        enabled: !s.is_working,
    };
    render_file_row(ui, look, out, row);
}

/// The result box (read-only) and the target box.
fn render_hashes(ui: &mut Ui, look: Look<'_>, view: &HashView, out: &mut Vec<HashAction>) {
    let s = &view.state;
    let compare = s.compare_two_files;
    let result = FieldLook {
        id: "s-hc-result",
        label: pick(compare, "hash-first-hash", "hash-result"),
        hint: &look.i18n.tr("hash-result-placeholder"),
        enabled: false,
        width: 520.0,
    };
    render_field(ui, look, out, &result, &s.result_hash, HashAction::Target);
    // The target is typed only against a single file and while idle
    let target = FieldLook {
        id: "s-hc-target",
        label: pick(compare, "hash-second-hash", "hash-target"),
        hint: &look.i18n.tr("hash-target-placeholder"),
        enabled: !compare && !s.is_working,
        width: 520.0,
    };
    render_field(ui, look, out, &target, &s.target_hash, HashAction::Target);
    render_match(ui, look, view.matching);
}

/// The marker of how the hashes compare.
fn render_match(ui: &mut Ui, look: Look<'_>, matching: Match) {
    // Each case has its own outcome
    let key = match matching {
        Match::Same => "hash-match-match",
        Match::Differ => "hash-match-differ",
        Match::None => "hash-match-none",
    };
    let marker = render_muted(ui, look, "s-hc-target-box", &look.i18n.tr(key));
    a11y::set_value(ui.ctx(), &marker, matching.marker());
}

/// The status line, green when matching and red when differing.
fn render_status(ui: &mut Ui, look: Look<'_>, view: &HashView) {
    render_text(ui, look, "s-hc-status", &view.status);
}

/// The Check button, or Stop while a check runs.
fn render_run(ui: &mut Ui, look: Look<'_>, view: &HashView, out: &mut Vec<HashAction>) {
    // While working the button stops the check
    match view.state.is_working {
        true => render_button(ui, look, out, ("s-hc-stop", "hash-stop"), HashAction::Stop, true),
        false => render_button(
            ui,
            look,
            out,
            ("s-hc-check", "hash-check"),
            HashAction::Check,
            true,
        ),
    }
}

/// Draws the whole window and returns what the user asked for.
pub fn show_hash(ui: &mut Ui, look: Look<'_>, view: &HashView) -> Vec<HashAction> {
    // The steps below run in order in `show_hash`
    let mut out = Vec::new();
    let files = look.i18n.tr("hash-files");
    render_card(ui, look, "s-hc-files", &files, |ui| {
        render_files(ui, look, view, &mut out)
    });
    let results = look.i18n.tr("hash-results");
    render_card(ui, look, "s-hc-results", &results, |ui| {
        render_hashes(ui, look, view, &mut out)
    });
    render_progress(ui, look, "s-hc-progress", Some(view.state.progress));
    render_status(ui, look, view);
    render_run(ui, look, view, &mut out);
    out
}
