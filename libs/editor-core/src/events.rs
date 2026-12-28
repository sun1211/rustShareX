//! What the editor tells its host, and what the host tells the editor (pointer and key input).
//!
//! Original: `EditorEmitter` events of the `$TS` editor core. The host drains the queue with `EditorCore::take_events`.

use crate::options::ImageEditorOptions;
use sx_annotations::{Annotation, Pt};

/// A notification of the editor core, in the order it happened.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub enum EditorEvent {
    /// The picture must be redrawn.
    Invalidate,
    /// The annotation list was replaced (undo, redo, renumbering): rebuild views.
    AnnotationsRestored,
    /// The drawing order changed.
    AnnotationOrderChanged,
    /// The base picture changed.
    ImageChanged,
    /// Undo or redo availability may have changed.
    HistoryChanged,
    /// The host should open the text box of this annotation.
    EditAnnotation(Annotation),
    /// The text tool was released: the host shows an editor and calls `commit_text_creation` with the draft. A drag gives the
    /// draft the box that was drawn; after a click its start and end are both `point`.
    TextCreationRequested { draft: Annotation, point: Pt },
    /// The image tool was pressed: the host picks a picture.
    ImageRequested { point: Pt },
    /// The emoji tool was pressed: the host picks an emoji.
    EmojiRequested { point: Pt },
    /// Right click: the annotation under the pointer (if any) and where to open the menu.
    ContextMenuRequested {
        annotation: Option<Annotation>,
        point: Pt,
    },
    /// The selection changed.
    SelectionChanged(Option<Annotation>),
    /// The active tool changed.
    ToolChanged(crate::tools::EditorTool),
    /// A non-tool toolbar item was triggered by its hotkey (the item id).
    ToolbarItemRequested(String),
    /// The saved tool options changed: the host persists them.
    ToolOptionsChanged(Box<ImageEditorOptions>),
}

/// Which mouse button was pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub enum PointerButton {
    #[default]
    Left,
    Right,
    Middle,
}

/// One pointer event in canvas coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerInput {
    /// Where the pointer is.
    pub point: Pt,
    /// The button of a press.
    pub button: PointerButton,
    /// Shift is held.
    pub shift: bool,
    /// Ctrl is held.
    pub ctrl: bool,
    /// Alt is held.
    pub alt: bool,
    /// 2 for a double click.
    pub click_count: u32,
}

impl PointerInput {
    /// A plain left-button event at `point`.
    #[must_use]
    pub const fn at(point: Pt) -> Self {
        Self {
            point,
            button: PointerButton::Left,
            shift: false,
            ctrl: false,
            alt: false,
            click_count: 1,
        }
    }
}

/// The modifier keys held with a key press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub struct KeyModifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}
