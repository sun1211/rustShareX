//! Drawing of the start screen and the New image dialog. Every branch is one `render_*` call (convention §8); the
//! decisions are in `start`.

use super::render::{Action, Draw, Frame};
use super::start::{NewImageView, StartAction, StartView, UrlView};
use egui::{Context, Ui};
use sx_contracts::message::MessageArg;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{
    ButtonVariant, OverlayCardSpec, RadioOption, TextFieldSpec, TextKind, TileTone, button, empty_block,
    overlay_card, radio_group, text_field,
};

/// A translation with its English fallback.
fn text(draw: &Draw<'_>, key: &str, default: &str) -> String {
    draw.i18n.tr_or(key, default)
}

/// Reports an action.
fn push(frame: &mut Frame, action: StartAction) {
    frame.actions.push(Action::Start(action));
}

/// S-ED-02: the entries, the error line and the recent files.
pub fn render_start_screen(ui: &mut Ui, draw: &Draw<'_>, view: &StartView, frame: &mut Frame) {
    ui.columns(2, |cols| {
        render_entries(&mut cols[0], draw, view, frame);
        render_recent(&mut cols[1], draw, view, frame);
    });
}

/// The title, the error and the buttons.
fn render_entries(ui: &mut Ui, draw: &Draw<'_>, view: &StartView, frame: &mut Frame) {
    ui.vertical(|ui| {
        ui.add_space(24.0);
        empty_block(
            ui,
            draw.theme,
            "editor-start",
            Icon::ImagePlus,
            &draw.i18n.tr("editor-start-title"),
            &draw.i18n.tr("editor-start-description"),
        );
        // `if let Some(error) = &view.error`: decided here
        if let Some(error) = &view.error {
            render_error(ui, draw, error);
        }
        render_entry(
            ui,
            draw,
            ("editor-start-new", "New image…"),
            StartAction::NewDialog,
            frame,
        );
        render_entry(
            ui,
            draw,
            ("editor-start-open", "Open image file…"),
            StartAction::OpenFile,
            frame,
        );
        render_entry(
            ui,
            draw,
            ("editor-start-clipboard", "Load image from clipboard"),
            StartAction::Clipboard,
            frame,
        );
        render_url(ui, draw, view.url.as_ref(), frame);
        render_entry(ui, draw, ("editor-start-exit", "Exit"), StartAction::Exit, frame);
    });
}

/// The error line.
fn render_error(ui: &mut Ui, draw: &Draw<'_>, (key, detail): &(&'static str, String)) {
    let args = [("detail", MessageArg::Text(detail.clone()))];
    let message = draw.i18n.tr_args(key, &args, Some(detail.as_str()));
    ui.colored_label(draw.theme.palette().error, message);
}

/// One start button.
fn render_entry(
    ui: &mut Ui,
    draw: &Draw<'_>,
    (id, label): (&str, &str),
    action: StartAction,
    frame: &mut Frame,
) {
    let label = text(draw, id, label);
    // A click reports its action
    if button(ui, draw.theme, id, &label, ButtonVariant::Default, false, true).clicked() {
        push(frame, action);
    }
}

/// The URL button, or the inline box when it is open.
fn render_url(ui: &mut Ui, draw: &Draw<'_>, url: Option<&UrlView>, frame: &mut Frame) {
    // The box replaces the button while open
    match url {
        Some(view) => render_url_box(ui, draw, view, frame),
        None => render_entry(
            ui,
            draw,
            ("editor-start-url", "Load image from URL…"),
            StartAction::UrlOpen,
            frame,
        ),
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

/// The recent files, or the empty note.
fn render_recent(ui: &mut Ui, draw: &Draw<'_>, view: &StartView, frame: &mut Frame) {
    ui.add_space(24.0);
    ui.strong(text(draw, "editor-start-recent", "Recent files"));
    // The empty note replaces the list
    if view.recent.is_empty() {
        ui.label(text(
            draw,
            "editor-start-recent-empty",
            "No recent image files yet.",
        ));
    }
    // One button per recent path
    for (index, path) in view.recent.iter().enumerate() {
        let id = format!("editor-start-recent-{index}");
        // A click opens the file
        if button(ui, draw.theme, &id, path, ButtonVariant::Picker, false, true).clicked() {
            push(frame, StartAction::Recent(path.clone()));
        }
    }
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
