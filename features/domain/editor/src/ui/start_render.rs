//! Drawing of the start screen and the New image dialog. Every branch is one `render_*` call (convention §8); the
//! decisions are in `start`.

use super::render::{Action, Draw, Frame};
use super::start::{NewImageView, StartAction, StartView, UrlView};
use egui::{Context, Sense, Ui};
use sx_contracts::message::MessageArg;
use sx_ui_kit::a11y;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::generated::RADIUS_MD;
use sx_ui_kit::widgets::{
    BigButtonSpec, ButtonVariant, OverlayCardSpec, RadioOption, TextFieldSpec, TextKind, TileTone,
    big_button, button, overlay_card, overlay_card_plain, radio_group, text_field,
};

/// A translation with its English fallback.
fn text(draw: &Draw<'_>, key: &str, default: &str) -> String {
    draw.i18n.tr_or(key, default)
}

/// Reports an action.
fn push(frame: &mut Frame, action: StartAction) {
    frame.actions.push(Action::Start(action));
}

/// The width of the column of entry rows (`dialogs.tsx:176`: `style={{ width: 300 }}`).
const ENTRY_WIDTH: f32 = 300.0;
/// The space between the two columns (`.h.g16`) and between the rows of a column (`.v.g8`).
const COLUMN_GAP: f32 = 16.0;
/// The space between the rows of a column.
const ROW_GAP: f32 = 8.0;
/// The line height of the caption above the list (`--sx-text-caption-line`).
const CAPTION_LINE: f32 = 14.0;
/// The least height of the recent files list (`minHeight: 220`).
const RECENT_MIN_HEIGHT: f32 = 220.0;

/// S-ED-02 (`session/dialogs.tsx:176`): a 720 wide card with the head "Start Screen" and a close button; the error line, the
/// entry rows and the recent files in its body. The close button, Escape and a press on the scrim leave the editor.
pub fn render_start_screen(ui: &mut Ui, draw: &Draw<'_>, view: &StartView, frame: &mut Frame) {
    // The window's own node says which screen is up
    let root = ui.interact(ui.max_rect(), ui.scope_id().with("editor-start"), Sense::hover());
    a11y::annotate(ui.ctx(), &root, "editor-start");
    let title = text(draw, "editor-start-card-title", "Start Screen");
    let close = text(draw, "editor-start-close", "Close");
    let spec = OverlayCardSpec {
        id: "s-ed-02",
        title: &title,
        width: 720.0,
        icon: Icon::Image,
        tone: TileTone::Accent,
        subtitle: None,
        head: true,
        close_id: Some("editor-start-close"),
        close_label: &close,
        dismissable: true,
        role: egui::accesskit::Role::Dialog,
        child_focus: false,
    };
    let shown = overlay_card_plain(ui.ctx(), draw.theme, &spec, |ui, _| {
        render_start_body(ui, draw, view, frame);
    });
    // The close button, Escape and the scrim all mean Exit
    if shown.close || shown.cancelled {
        push(frame, StartAction::Exit);
    }
}

/// The body: the error line, the entries beside the recent files, and the URL box under them when it is open.
fn render_start_body(ui: &mut Ui, draw: &Draw<'_>, view: &StartView, frame: &mut Frame) {
    render_error_line(ui, draw, view.error.as_ref());
    ui.horizontal_top(|ui| {
        // The columns sit a gap apart
        ui.spacing_mut().item_spacing.x = COLUMN_GAP;
        render_entries(ui, draw, frame);
        render_recent(ui, draw, view, frame);
    });
    render_url_box_row(ui, draw, view.url.as_ref(), frame);
}

/// The error line, when a load failed.
fn render_error_line(ui: &mut Ui, draw: &Draw<'_>, error: Option<&(&'static str, String)>) {
    // Only a failed attempt shows it
    if let Some(error) = error {
        render_error(ui, draw, error);
    }
}

/// The column of the five entry rows.
fn render_entries(ui: &mut Ui, draw: &Draw<'_>, frame: &mut Frame) {
    ui.vertical(|ui| {
        // The rows are the column wide and a row gap apart
        ui.set_width(ENTRY_WIDTH);
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        render_entry(
            ui,
            draw,
            ("editor-start-new", "Create new image…", Icon::ImagePlus),
            StartAction::NewDialog,
            frame,
        );
        render_entry(
            ui,
            draw,
            ("editor-start-open", "Open image file…", Icon::FolderOpen),
            StartAction::OpenFile,
            frame,
        );
        render_entry(
            ui,
            draw,
            (
                "editor-start-clipboard",
                "Load image from clipboard",
                Icon::ClipboardPaste,
            ),
            StartAction::Clipboard,
            frame,
        );
        render_entry(
            ui,
            draw,
            ("editor-start-url", "Load image from URL…", Icon::Link),
            StartAction::UrlOpen,
            frame,
        );
        render_entry(
            ui,
            draw,
            ("editor-start-exit", "Exit", Icon::LogOut),
            StartAction::Exit,
            frame,
        );
    });
}

/// The error line.
fn render_error(ui: &mut Ui, draw: &Draw<'_>, (key, detail): &(&'static str, String)) {
    let args = [("detail", MessageArg::Text(detail.clone()))];
    let message = draw.i18n.tr_args(key, &args, Some(detail.as_str()));
    ui.colored_label(draw.theme.palette().error, message);
}

/// One entry row: a tile with its glyph, then the title (`.btn.big.block`).
fn render_entry(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (id, label, icon): (&str, &str, Icon),
    action: StartAction,
    frame: &mut Frame,
) {
    let label = text(draw, id, label);
    let spec = BigButtonSpec {
        id,
        title: &label,
        line: None,
        icon,
        hint: None,
        primary: false,
        enabled: true,
        width: ENTRY_WIDTH,
    };
    // A click reports its action
    if big_button(ui, draw.theme, &spec).clicked() {
        push(frame, action);
    }
}

/// The inline URL box under the columns, once the URL row opened it.
fn render_url_box_row(ui: &mut Ui, draw: &Draw<'_>, url: Option<&UrlView>, frame: &mut Frame) {
    // Closed: nothing under the columns
    if let Some(view) = url {
        render_url_box(ui, draw, view, frame);
    }
}

/// The URL field with Load and Cancel.
fn render_url_box(ui: &mut Ui, draw: &Draw<'_>, view: &UrlView, frame: &mut Frame) {
    let label = text(draw, "editor-start-url", "Load image from URL…");
    let hint = text(draw, "editor-start-url-hint", "https://example.com/image.png");
    let spec = TextFieldSpec {
        id: "editor-start-url-field",
        label: &label,
        hint: &hint,
        kind: TextKind::Single,
        invalid: false,
        enabled: !view.busy,
        width: 320.0,
    };
    let mut next = view.text.clone();
    // Typing reports the text
    if text_field(ui, draw.theme, &spec, &mut next).changed() {
        push(frame, StartAction::UrlText(next));
    }
    render_url_footer(ui, draw, view.can_load, frame);
}

/// Load and Cancel of the URL box.
fn render_url_footer(ui: &mut Ui, draw: &Draw<'_>, can_load: bool, frame: &mut Frame) {
    let (load, cancel) = (
        text(draw, "editor-start-load", "Load"),
        text(draw, "editor-cancel", "Cancel"),
    );
    ui.horizontal(|ui| {
        // Load needs a valid URL
        if button(
            ui,
            draw.theme,
            "editor-start-load",
            &load,
            ButtonVariant::Default,
            true,
            can_load,
        )
        .clicked()
        {
            push(frame, StartAction::UrlLoad);
        }
        // Cancel hides the box
        if button(
            ui,
            draw.theme,
            "editor-start-url-cancel",
            &cancel,
            ButtonVariant::Default,
            false,
            true,
        )
        .clicked()
        {
            push(frame, StartAction::UrlCancel);
        }
    });
}

/// The caption above the list: a history glyph and the upper-case words (`.caption`: 11 px, 600, tertiary).
fn render_recent_caption(ui: &mut Ui, draw: &Draw<'_>) {
    let colour = draw.theme.palette().text_tertiary;
    let words = text(draw, "editor-start-recent", "Recent files");
    ui.scope(|ui| {
        // The row is the caption's 14 px line, not the theme's control height; the glyph and the words sit 6 px apart
        ui.spacing_mut().interact_size.y = CAPTION_LINE;
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.horizontal(|ui| {
            ui.add(Icon::History.image(12.0).tint(colour));
            let label = ui.label(
                egui::RichText::new(words.to_uppercase())
                    .size(11.0)
                    .strong()
                    .color(colour),
            );
            // The accessible name keeps the words as written
            a11y::annotate(ui.ctx(), &label, "editor-start-recent");
            a11y::set_label(ui.ctx(), &label, &words);
        });
    });
}

/// The name a recent row shows: the last segment of the path, whichever separator it uses (`getFileName`).
fn get_file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// One row of the list: the file name, with the whole path as its hint; a click opens the file.
fn render_recent_row(ui: &mut Ui, draw: &Draw<'_>, (index, path): (usize, &str), frame: &mut Frame) {
    let id = format!("editor-start-recent-{index}");
    // A click opens the file
    if button(
        ui,
        draw.theme,
        &id,
        get_file_name(path),
        ButtonVariant::Picker,
        false,
        true,
    )
    .on_hover_text(path)
    .clicked()
    {
        push(frame, StartAction::Recent(path.to_owned()));
    }
}

/// The framed list of recent files, at least 220 high even when empty.
fn render_recent_list(ui: &mut Ui, draw: &Draw<'_>, view: &StartView, frame: &mut Frame) {
    let p = draw.theme.palette();
    egui::Frame::new()
        .fill(p.bg_app)
        .stroke(egui::Stroke::new(1.0, p.border))
        .corner_radius(RADIUS_MD)
        .show(ui, |ui| {
            // The frame fills the column and keeps its height without rows
            ui.set_width(ui.available_width());
            ui.set_min_height(RECENT_MIN_HEIGHT);
            // One row per recent path, newest first
            for (index, path) in view.recent.iter().enumerate() {
                render_recent_row(ui, draw, (index, path), frame);
            }
        });
}

/// The note under the list while nothing was opened before.
fn render_recent_empty(ui: &mut Ui, draw: &Draw<'_>, view: &StartView) {
    // A list with rows needs no note
    if view.recent.is_empty() {
        let words = text(draw, "editor-start-recent-empty", "No recent image files yet.");
        ui.label(
            egui::RichText::new(words)
                .size(12.0)
                .color(draw.theme.palette().text_tertiary),
        );
    }
}

/// The right column: the caption, the list and the empty note.
fn render_recent(ui: &mut Ui, draw: &Draw<'_>, view: &StartView, frame: &mut Frame) {
    ui.vertical(|ui| {
        // The blocks are a row gap apart
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        render_recent_caption(ui, draw);
        render_recent_list(ui, draw, view, frame);
        render_recent_empty(ui, draw, view);
    });
}

/// S-ED-03 (`session/dialogs.tsx:36`): 420 wide, an `image-plus` tile with the title, the fields in the body and a footer with
/// Cancel then the primary OK; Escape and a press on the scrim cancel.
pub fn render_new_image(ctx: &Context, draw: &Draw<'_>, view: &NewImageView, frame: &mut Frame) {
    let title = text(draw, "editor-new-title", "New image");
    let spec = OverlayCardSpec {
        id: "s-ed-03",
        title: &title,
        width: 420.0,
        icon: Icon::ImagePlus,
        tone: TileTone::Accent,
        subtitle: None,
        head: true,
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
        |ui, _| render_new_body(ui, draw, view, frame),
        |ui, _| render_new_footer(ui, draw, view.can_ok),
    );
    // The footer's answer comes after the body's; Escape or a scrim press cancels
    shown.foot.into_iter().for_each(|action| push(frame, action));
    // A cancelled card closes the dialog
    if shown.cancelled {
        push(frame, StartAction::NewCancel);
    }
}

/// One text field of the dialog.
fn render_new_field(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (id, label): (&str, &str),
    value: &str,
    make: fn(String) -> StartAction,
    frame: &mut Frame,
) {
    let label = text(draw, id, label);
    let spec = TextFieldSpec {
        id,
        label: &label,
        hint: &label,
        kind: TextKind::Single,
        invalid: false,
        enabled: true,
        width: 200.0,
    };
    let mut next = value.to_owned();
    // Typing reports the text
    if text_field(ui, draw.theme, &spec, &mut next).changed() {
        push(frame, make(next));
    }
}

/// The fields, the background choice and the footer.
fn render_new_body(ui: &mut Ui, draw: &Draw<'_>, view: &NewImageView, frame: &mut Frame) {
    let d = &view.draft;
    render_new_field(
        ui,
        draw,
        ("editor-new-width", "Width"),
        &d.width,
        StartAction::NewWidth,
        frame,
    );
    render_new_field(
        ui,
        draw,
        ("editor-new-height", "Height"),
        &d.height,
        StartAction::NewHeight,
        frame,
    );
    let transparent = text(draw, "editor-new-transparent", "Transparent");
    let solid = text(draw, "editor-new-solid", "Solid color");
    let options = [
        RadioOption {
            id: "editor-new-transparent",
            label: &transparent,
            enabled: true,
        },
        RadioOption {
            id: "editor-new-solid",
            label: &solid,
            enabled: true,
        },
    ];
    let mut chosen = usize::from(d.solid);
    // A changed choice reports solid or transparent
    if radio_group(
        ui,
        draw.theme,
        "editor-new-background",
        &solid,
        &options,
        &mut chosen,
    ) {
        push(frame, StartAction::NewSolid(chosen == 1));
    }
    // The colour box exists only for a solid background (the original shows its colour button then)
    if d.solid {
        render_new_field(
            ui,
            draw,
            ("editor-new-color", "Color"),
            &d.color,
            StartAction::NewColor,
            frame,
        );
    }
}

/// The footer: Cancel then the primary OK, laid out right to left; OK needs a valid draft.
fn render_new_footer(ui: &mut Ui, draw: &Draw<'_>, can_ok: bool) -> Vec<StartAction> {
    let (ok, cancel) = (
        text(draw, "editor-ok", "OK"),
        text(draw, "editor-cancel", "Cancel"),
    );
    let mut out = Vec::new();
    // The right-most button is added first
    if button(
        ui,
        draw.theme,
        "editor-new-ok",
        &ok,
        ButtonVariant::Default,
        true,
        can_ok,
    )
    .clicked()
    {
        out.push(StartAction::NewOk);
    }
    // Cancel closes
    if button(
        ui,
        draw.theme,
        "editor-new-cancel",
        &cancel,
        ButtonVariant::Default,
        false,
        true,
    )
    .clicked()
    {
        out.push(StartAction::NewCancel);
    }
    out
}
