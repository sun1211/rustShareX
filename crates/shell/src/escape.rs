//! Escape in a screen where the user selects or executes something: a popup asks before it exits and cancels
//! (owner review 2026-12-28 #6). The screens that are questions themselves, viewers and dialogs keep their plain Escape.

use egui::{Context, Id, Key, Modifiers};
use sx_kernel::i18n::I18n;
use sx_ui_kit::icons::Icon;
use sx_ui_kit::theme::Theme;
use sx_ui_kit::widgets::{ButtonVariant, ConfirmButton, ConfirmSpec, TileTone, confirm_dialog};

/// The width of the question.
const WIDTH: f32 = 400.0;
/// The room the question keeps to the sides of a narrow window.
const SIDE: f32 = 8.0;
/// The height a window needs to show the question.
pub const ESCAPE_QUESTION_HEIGHT: f32 = 220.0;

/// Where the open question of the current window is remembered.
fn open_id(ctx: &Context) -> Id {
    Id::unique(("escape-question", ctx.viewport_id()))
}

/// Whether the current window shows the question: the screen under it takes no input then.
pub fn is_escape_asked(ctx: &Context) -> bool {
    // The id is read first: the context is locked inside `data`
    let id = open_id(ctx);
    ctx.data(|d| d.get_temp(id)).unwrap_or(false)
}

/// Whether Escape was pressed this frame; the repeats of a held key do not count.
pub fn is_escape_pressed(ctx: &Context) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    repeat: false,
                    ..
                }
            )
        })
    })
}

/// Shows the question from the frame in which `escape` is true until it is answered; true in the frame the user answers Yes.
pub fn confirm_escape(ctx: &Context, theme: &Theme, i18n: &I18n, escape: bool) -> bool {
    let was_open = is_escape_asked(ctx);
    // Nothing is asked
    if !was_open && !escape {
        return false;
    }
    // The key press that opens the question must not answer it, and neither may its repeats while it is held
    if !was_open || !is_escape_pressed(ctx) {
        ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    }
    let (no, yes) = (i18n.tr("common.no"), i18n.tr("common.yes"));
    let buttons = [
        ("s-escape-no", &no, ButtonVariant::Default),
        ("s-escape-yes", &yes, ButtonVariant::Primary),
    ]
    .map(|(id, label, variant)| ConfirmButton {
        id,
        label,
        variant,
        icon: None,
    });
    let answer = confirm_dialog(
        ctx,
        theme,
        &ConfirmSpec {
            id: "s-escape",
            title: &i18n.tr("escape.title"),
            message: &i18n.tr("escape.message"),
            icon: Icon::TriangleAlert,
            tone: TileTone::Warning,
            width: WIDTH.min(ctx.content_rect().width() - 2.0 * SIDE),
            size: 14.0,
            muted: true,
            buttons: &buttons,
            // Escape again keeps going, Enter exits
            cancel: Some(0),
            focus: Some(1),
        },
    );
    let id = open_id(ctx);
    ctx.data_mut(|d| d.insert_temp(id, answer.is_none()));
    // Opening and closing change what the screen under it does, so it is drawn again
    if answer.is_some() || !was_open {
        sx_ui_kit::repaint::for_change(ctx);
    }
    answer == Some(1)
}

/// The actions of a frame with the question in front of the one Escape stands for: none while it is open, `escape` alone when
/// the user answers Yes, and `actions` unchanged when nothing is asked.
pub fn ask_before_escape<A: PartialEq>(
    ctx: &Context,
    theme: &Theme,
    i18n: &I18n,
    actions: Vec<A>,
    escape: A,
) -> Vec<A> {
    let pressed = is_escape_pressed(ctx) && actions.contains(&escape);
    // Nothing is asked: the actions pass
    if !pressed && !is_escape_asked(ctx) {
        return actions;
    }
    confirm_escape(ctx, theme, i18n, pressed)
        .then_some(escape)
        .into_iter()
        .collect()
}
