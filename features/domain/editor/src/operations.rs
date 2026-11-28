//! The image operations of the editor: what each one needs from the user, how it runs on the core and the notice it
//! raises (Original: the Manipulations of the effects panel hosted by `EditorView.EffectsHost`).
//!
//! Ported from: `$TS packages/ui-dom/src/editor/operations/{operations.ts,operation-dialogs.tsx,operations-panel.tsx}`.

use sx_editor_core::EditorCore;
use sx_raster::RgbaImage;

/// One image operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationId {
    /// Resize image…
    ResizeImage,
    /// Resize canvas…
    ResizeCanvas,
    /// Rotate 90° clockwise.
    RotateCw,
    /// Rotate 90° counterclockwise.
    RotateCcw,
    /// Rotate 180°.
    Rotate180,
    /// Rotate custom angle…
    RotateCustom,
    /// Flip horizontally.
    FlipH,
    /// Flip vertically.
    FlipV,
    /// Auto crop…
    AutoCrop,
    /// Flatten.
    Flatten,
}

impl OperationId {
    /// The id the `$TS` test ids and the effect browser use (`resize-image`).
    #[must_use]
    pub const fn key(self) -> &'static str {
        // One key per operation
        match self {
            Self::ResizeImage => "resize-image",
            Self::ResizeCanvas => "resize-canvas",
            Self::RotateCw => "rotate-cw",
            Self::RotateCcw => "rotate-ccw",
            Self::Rotate180 => "rotate-180",
            Self::RotateCustom => "rotate-custom",
            Self::FlipH => "flip-h",
            Self::FlipV => "flip-v",
            Self::AutoCrop => "auto-crop",
            Self::Flatten => "flatten",
        }
    }

    /// The operation of a key; `None` for an unknown one.
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        IMAGE_OPERATIONS.iter().map(|o| o.id).find(|id| id.key() == key)
    }
}

/// What the list shows of an operation.
#[derive(Debug, Clone, Copy)]
pub struct OperationDefinition {
    /// The operation.
    pub id: OperationId,
    /// Lucide icon name.
    pub icon: &'static str,
    /// English name (i18n key `editor-op-<id>`).
    pub label: &'static str,
    /// Opens a dialog for its parameters first.
    pub dialog: bool,
}

const fn op(id: OperationId, icon: &'static str, label: &'static str, dialog: bool) -> OperationDefinition {
    OperationDefinition {
        id,
        icon,
        label,
        dialog,
    }
}

/// The operations in the order of the panel.
pub const IMAGE_OPERATIONS: [OperationDefinition; 10] = [
    op(OperationId::ResizeImage, "scaling", "Resize image…", true),
    op(OperationId::ResizeCanvas, "expand", "Resize canvas…", true),
    op(OperationId::RotateCw, "rotate-cw", "Rotate 90° clockwise", false),
    op(
        OperationId::RotateCcw,
        "rotate-ccw",
        "Rotate 90° counterclockwise",
        false,
    ),
    op(OperationId::Rotate180, "refresh-cw", "Rotate 180°", false),
    op(
        OperationId::RotateCustom,
        "rotate-3d",
        "Rotate custom angle…",
        true,
    ),
    op(OperationId::FlipH, "flip-horizontal", "Flip horizontally", false),
    op(OperationId::FlipV, "flip-vertical", "Flip vertically", false),
    op(OperationId::AutoCrop, "crop", "Auto crop…", true),
    op(OperationId::Flatten, "layers", "Flatten", false),
];

/// What an operation was given.
#[derive(Debug, Clone, PartialEq)]
pub enum OperationParams {
    /// Operations without parameters.
    None,
    /// Resize image.
    ResizeImage {
        /// New width in pixels.
        width: u32,
        /// New height in pixels.
        height: u32,
    },
    /// Resize canvas: margins in pixels (negative crops) and the colour of the new area.
    ResizeCanvas {
        /// Top margin.
        top: i32,
        /// Right margin.
        right: i32,
        /// Bottom margin.
        bottom: i32,
        /// Left margin.
        left: i32,
        /// RGBA of the new area.
        background: [u8; 4],
    },
    /// Custom rotation.
    Rotate {
        /// Degrees.
        angle: f64,
        /// Grow the canvas to fit.
        auto_resize: bool,
    },
    /// Auto crop.
    AutoCrop {
        /// Colour distance still counted as the border.
        tolerance: i32,
    },
}

/// The in-editor notification of a finished operation.
#[must_use]
pub fn operation_notice(id: OperationId, params: &OperationParams) -> String {
    // One text per operation; the custom rotation names its angle
    match id {
        OperationId::ResizeImage => "Image resized.".to_owned(),
        OperationId::ResizeCanvas => "Canvas resized.".to_owned(),
        OperationId::RotateCw => "Image rotated 90 degrees clockwise.".to_owned(),
        OperationId::RotateCcw => "Image rotated 90 degrees counterclockwise.".to_owned(),
        OperationId::Rotate180 => "Image rotated 180 degrees.".to_owned(),
        OperationId::RotateCustom => format!("Image rotated by {} degrees.", angle_of(params)),
        OperationId::FlipH => "Image flipped horizontally.".to_owned(),
        OperationId::FlipV => "Image flipped vertically.".to_owned(),
        OperationId::AutoCrop => "Image auto-cropped.".to_owned(),
        OperationId::Flatten => "Image flattened.".to_owned(),
    }
}

/// The angle of a custom rotation's parameters (0 for any other).
fn angle_of(params: &OperationParams) -> f64 {
    // Only the rotation parameters carry an angle
    match params {
        OperationParams::Rotate { angle, .. } => *angle,
        OperationParams::None
        | OperationParams::ResizeImage { .. }
        | OperationParams::ResizeCanvas { .. }
        | OperationParams::AutoCrop { .. } => 0.0,
    }
}

/// Runs an operation on the core; true when the picture changed. `flatten` needs the composed picture from `compose`.
pub fn run_operation(
    core: &mut EditorCore,
    id: OperationId,
    params: &OperationParams,
    compose: &dyn Fn() -> Option<RgbaImage>,
) -> bool {
    // One command per operation; parameters of another kind fall back to the operation's no-op
    match (id, params) {
        (OperationId::ResizeImage, OperationParams::ResizeImage { width, height }) => {
            core.resize_image(*width, *height)
        }
        (
            OperationId::ResizeCanvas,
            OperationParams::ResizeCanvas {
                top,
                right,
                bottom,
                left,
                background,
            },
        ) => core.resize_canvas(*top, *right, *bottom, *left, *background),
        (OperationId::RotateCw, _) => core.rotate_90_clockwise(),
        (OperationId::RotateCcw, _) => core.rotate_90_counter_clockwise(),
        (OperationId::Rotate180, _) => core.rotate_180(),
        (OperationId::RotateCustom, OperationParams::Rotate { angle, auto_resize }) => {
            core.rotate_custom_angle(*angle, *auto_resize)
        }
        (OperationId::FlipH, _) => core.flip_horizontal(),
        (OperationId::FlipV, _) => core.flip_vertical(),
        (OperationId::AutoCrop, OperationParams::AutoCrop { tolerance }) => core.auto_crop(*tolerance),
        (OperationId::Flatten, _) => compose().is_some_and(|composite| core.flatten(composite)),
        (
            OperationId::ResizeImage
            | OperationId::ResizeCanvas
            | OperationId::RotateCustom
            | OperationId::AutoCrop,
            _,
        ) => false,
    }
}

/// Height for a width that keeps the aspect ratio of `from` (rounded, at least 1).
#[must_use]
pub fn height_for_width(from: (u32, u32), width: u32) -> u32 {
    scaled(width, from.1, from.0)
}

/// Width for a height that keeps the aspect ratio of `from` (rounded, at least 1).
#[must_use]
pub fn width_for_height(from: (u32, u32), height: u32) -> u32 {
    scaled(height, from.0, from.1)
}

/// `value * numerator / denominator` rounded, at least 1.
fn scaled(value: u32, numerator: u32, denominator: u32) -> u32 {
    // A zero denominator has no ratio: keep the value
    if denominator == 0 {
        return value.max(1);
    }
    let exact = f64::from(value) * f64::from(numerator) / f64::from(denominator);
    // Rounded to the nearest whole pixel, never below one
    (exact.round() as u32).max(1)
}

/// The Resize image dialog: sizes that follow each other while the ratio is kept.
#[derive(Debug, Clone, PartialEq)]
pub struct ResizeImageDraft {
    /// The picture's size when the dialog opened.
    pub from: (u32, u32),
    /// Wanted width.
    pub width: u32,
    /// Wanted height.
    pub height: u32,
    /// Maintain aspect ratio.
    pub keep_ratio: bool,
}

impl ResizeImageDraft {
    /// A width was typed; the height follows while the ratio is kept.
    pub fn set_width(&mut self, width: u32) {
        self.width = width;
        // The other side follows only when the ratio is locked
        if self.keep_ratio {
            self.height = height_for_width(self.from, width);
        }
    }

    /// A height was typed; the width follows while the ratio is kept.
    pub fn set_height(&mut self, height: u32) {
        self.height = height;
        // The other side follows only when the ratio is locked
        if self.keep_ratio {
            self.width = width_for_height(self.from, height);
        }
    }
}

/// The Resize canvas dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct ResizeCanvasDraft {
    /// Top margin.
    pub top: i32,
    /// Right margin.
    pub right: i32,
    /// Bottom margin.
    pub bottom: i32,
    /// Left margin.
    pub left: i32,
    /// The colour of the new area as hex text.
    pub background: String,
}

/// The custom rotation dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct RotateDraft {
    /// Degrees.
    pub angle: f64,
    /// Resize the canvas to fit.
    pub auto_resize: bool,
}

/// The Auto crop dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoCropDraft {
    /// 0..=255.
    pub tolerance: i32,
}

/// The dialog an operation with parameters opens.
#[derive(Debug, Clone, PartialEq)]
pub enum Draft {
    /// Resize image.
    ResizeImage(ResizeImageDraft),
    /// Resize canvas.
    ResizeCanvas(ResizeCanvasDraft),
    /// Custom rotation.
    Rotate(RotateDraft),
    /// Auto crop.
    AutoCrop(AutoCropDraft),
}

impl Draft {
    /// The parameters the dialog would apply.
    #[must_use]
    pub fn params(&self) -> OperationParams {
        // One kind of parameters per dialog
        match self {
            Self::ResizeImage(d) => OperationParams::ResizeImage {
                width: d.width.max(1),
                height: d.height.max(1),
            },
            Self::ResizeCanvas(d) => OperationParams::ResizeCanvas {
                top: d.top,
                right: d.right,
                bottom: d.bottom,
                left: d.left,
                // Unreadable text is a transparent area, like the original
                background: crate::colors::parse_hex(&d.background)
                    .map_or([0, 0, 0, 0], |c| [c.r, c.g, c.b, c.a]),
            },
            Self::Rotate(d) => OperationParams::Rotate {
                angle: d.angle,
                auto_resize: d.auto_resize,
            },
            Self::AutoCrop(d) => OperationParams::AutoCrop {
                tolerance: d.tolerance,
            },
        }
    }

    /// The operation this dialog belongs to.
    #[must_use]
    pub const fn operation(&self) -> OperationId {
        // One operation per dialog
        match self {
            Self::ResizeImage(_) => OperationId::ResizeImage,
            Self::ResizeCanvas(_) => OperationId::ResizeCanvas,
            Self::Rotate(_) => OperationId::RotateCustom,
            Self::AutoCrop(_) => OperationId::AutoCrop,
        }
    }
}

/// The dialog of an operation (the defaults of the original dialogs), or `None` for operations that run at once.
#[must_use]
pub fn draft_of(id: OperationId, size: (u32, u32)) -> Option<Draft> {
    // Only operations with parameters have a dialog
    match id {
        OperationId::ResizeImage => Some(Draft::ResizeImage(ResizeImageDraft {
            from: size,
            width: size.0,
            height: size.1,
            keep_ratio: true,
        })),
        OperationId::ResizeCanvas => Some(Draft::ResizeCanvas(ResizeCanvasDraft {
            top: 0,
            right: 0,
            bottom: 0,
            left: 0,
            background: "#00000000".to_owned(),
        })),
        OperationId::RotateCustom => Some(Draft::Rotate(RotateDraft {
            angle: 15.0,
            auto_resize: true,
        })),
        OperationId::AutoCrop => Some(Draft::AutoCrop(AutoCropDraft { tolerance: 10 })),
        OperationId::RotateCw
        | OperationId::RotateCcw
        | OperationId::Rotate180
        | OperationId::FlipH
        | OperationId::FlipV
        | OperationId::Flatten => None,
    }
}

/// Runs operations for any caller (the panel, the effect browser): the dialog, the run and the notice.
#[derive(Debug, Default)]
pub struct OperationRunner {
    dialog: Option<Draft>,
}

impl OperationRunner {
    /// The open dialog, if any.
    #[must_use]
    pub const fn dialog(&self) -> Option<&Draft> {
        self.dialog.as_ref()
    }

    /// The open dialog for editing.
    pub const fn dialog_mut(&mut self) -> Option<&mut Draft> {
        self.dialog.as_mut()
    }

    /// Starts an operation: those with parameters open their dialog, the others run at once. Answers the notice of a run
    /// that changed the picture.
    pub fn start(
        &mut self,
        core: &mut EditorCore,
        id: OperationId,
        compose: &dyn Fn() -> Option<RgbaImage>,
    ) -> Option<String> {
        // A dialog for operations with parameters
        if let Some(draft) = draft_of(id, core.canvas_size()) {
            self.dialog = Some(draft);
            return None;
        }
        run_with_notice(core, id, &OperationParams::None, compose)
    }

    /// Applies the open dialog and closes it; answers the notice when the picture changed.
    pub fn apply(
        &mut self,
        core: &mut EditorCore,
        compose: &dyn Fn() -> Option<RgbaImage>,
    ) -> Option<String> {
        // Nothing open: nothing to apply
        let draft = self.dialog.take()?;
        run_with_notice(core, draft.operation(), &draft.params(), compose)
    }

    /// Closes the dialog without changing anything.
    pub fn cancel(&mut self) {
        self.dialog = None;
    }
}

/// Runs the operation; the notice is raised only when the picture really changed.
fn run_with_notice(
    core: &mut EditorCore,
    id: OperationId,
    params: &OperationParams,
    compose: &dyn Fn() -> Option<RgbaImage>,
) -> Option<String> {
    run_operation(core, id, params, compose).then(|| operation_notice(id, params))
}

/// One row of the operations panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationRow {
    /// The operation.
    pub id: OperationId,
    /// Lucide icon name.
    pub icon: &'static str,
    /// English label.
    pub label: &'static str,
    /// Disabled without a picture.
    pub enabled: bool,
}

/// The rows of the panel; every operation needs a picture.
#[must_use]
pub fn operations_view(has_picture: bool) -> Vec<OperationRow> {
    IMAGE_OPERATIONS
        .iter()
        .map(|o| OperationRow {
            id: o.id,
            icon: o.icon,
            label: o.label,
            enabled: has_picture,
        })
        .collect()
}
