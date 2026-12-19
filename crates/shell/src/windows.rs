//! Window contents: what each viewport draws, registered by kind (architect §7.10, plan R5-06).
//!
//! Original: one WinForms `Form` class per window. Ported from: `$TS` `windows/registry.ts` (a map from window kind
//! to its component, with a duplicate check). The shell owns the OS windows; a feature's UI only supplies the
//! content, so a window the feature does not register simply has nothing to draw.

use crate::intents::Intents;
use crate::kinds::ViewportKind;
use eframe::egui::{Context, Ui, ViewportBuilder};
use std::collections::HashMap;
use sx_contracts::contrib::viewport::ViewportDecl;
use sx_kernel::i18n::I18n;
use sx_kernel::{ReadView, Registry};
use sx_ui_kit::theme::Theme;

/// What a window's content may read and ask for while it draws.
pub struct WindowCx<'a> {
    /// The theme.
    pub theme: &'a Theme,
    /// Read-only view of the store.
    pub view: &'a ReadView,
    /// Translations.
    pub i18n: &'a I18n,
    /// Where the content reports what the user asked for.
    pub intents: &'a mut Intents,
}

/// The content of one window.
pub trait WindowContent {
    /// Draws the window's content. Called only while the window is open.
    fn show(&mut self, ui: &mut Ui, cx: &mut WindowCx<'_>);

    /// Whether the store asks for this window to be open (`Some`) or closed (`Some(false)`); `None` leaves it to the
    /// user's own open and close requests.
    fn wants_open(&self, _view: &ReadView) -> Option<bool> {
        None
    }

    /// Adjusts the OS window the shell creates for this content (decorations, transparency, always on top).
    fn configure(&self, builder: ViewportBuilder) -> ViewportBuilder {
        builder
    }

    /// Called once, a minute after the window closed (`viewports::IDLE_RELEASE`): the content drops the pictures it holds
    /// (textures, decoded images, the URIs it owns in the kit's `ThumbCache`) and keeps what the user would miss, such as the
    /// fields of a form (plan v6 card L5). Opening the window again draws them anew.
    fn on_release(&mut self, _ctx: &Context) {}

    /// [`WindowContent::configure`] for a content that also needs the store (the saved size and place of a window).
    fn configure_with(&self, builder: ViewportBuilder, _view: &ReadView) -> ViewportBuilder {
        // Most contents need only the builder
        self.configure(builder)
    }
}

/// A second content was registered for a kind.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("window `{}` already has content", .kind.id())]
pub struct DuplicateWindow {
    /// The kind registered twice.
    pub kind: ViewportKind,
}

/// The contents by window kind.
#[derive(Default)]
pub struct WindowRegistry {
    contents: HashMap<ViewportKind, Box<dyn WindowContent>>,
}

impl WindowRegistry {
    /// Registers the content of `kind`; a second registration for the same kind is an error.
    pub fn register(
        &mut self,
        kind: ViewportKind,
        content: Box<dyn WindowContent>,
    ) -> Result<(), DuplicateWindow> {
        // Two contents for one window would hide a wiring mistake
        if self.contents.contains_key(&kind) {
            return Err(DuplicateWindow { kind });
        }
        self.contents.insert(kind, content);
        Ok(())
    }

    /// Whether `kind` has content.
    pub fn has(&self, kind: ViewportKind) -> bool {
        self.contents.contains_key(&kind)
    }

    /// The kinds whose content asks for a change of visibility, with the wish.
    pub fn wishes(&self, view: &ReadView) -> Vec<(ViewportKind, bool)> {
        self.contents
            .iter()
            .filter_map(|(kind, content)| content.wants_open(view).map(|open| (*kind, open)))
            .collect()
    }

    /// The builder of `kind`'s OS window after its content adjusted it (unchanged without content).
    pub fn configure(&self, kind: ViewportKind, builder: ViewportBuilder) -> ViewportBuilder {
        match self.contents.get(&kind) {
            Some(content) => content.configure(builder),
            None => builder,
        }
    }

    /// [`WindowRegistry::configure`] for a window that is created while the store can be read.
    pub fn configure_with_view(
        &self,
        kind: ViewportKind,
        builder: ViewportBuilder,
        view: &ReadView,
    ) -> ViewportBuilder {
        match self.contents.get(&kind) {
            Some(content) => content.configure_with(builder, view),
            None => builder,
        }
    }

    /// Tells the content of `kind`, if it has any, that its window has been closed for a minute.
    pub fn release(&mut self, kind: ViewportKind, ctx: &Context) {
        // A kind with no content has nothing to let go
        if let Some(content) = self.contents.get_mut(&kind) {
            content.on_release(ctx);
        }
    }

    /// Draws the content of `kind`, if it has any, on the window background.
    pub fn show(&mut self, kind: ViewportKind, ui: &mut Ui, cx: &mut WindowCx<'_>) {
        // A kind with no content has no window to fill
        if let Some(content) = self.contents.get_mut(&kind) {
            render_content(ui, content.as_mut(), cx);
        }
    }
}

/// Whether the OS close button (the X of the title bar) of the window `ui` belongs to was pressed in this pass. The shell
/// closes the windows the user opened by itself; the content of a window the store keeps open answers it with what its own
/// Cancel or Close button does.
pub fn is_close_requested(ui: &Ui) -> bool {
    ui.ctx().input(|i| i.viewport().close_requested())
}

/// Draws one window's content on the window background.
fn render_content(ui: &mut Ui, content: &mut dyn WindowContent, cx: &mut WindowCx<'_>) {
    // The background goes down first, so the content draws on it and not on the clear colour
    render_window_background(ui, cx.theme);
    content.show(ui, cx);
}

/// Fills the whole window with the theme's background (`.win { background: var(--sx-color-bg-app) }`), under whatever
/// its content draws.
pub(crate) fn render_window_background(ui: &Ui, theme: &Theme) {
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, theme.palette().bg_app);
}

/// The ids of the windows features declared that are no [`ViewportKind`], so a typo fails a test, not a user.
pub fn unknown_decls(registry: &Registry) -> Vec<&'static str> {
    registry
        .contributions()
        .all::<ViewportDecl>()
        .into_iter()
        .map(|(_, _, decl)| decl.id)
        .filter(|id| ViewportKind::from_id(id).is_none())
        .collect()
}
