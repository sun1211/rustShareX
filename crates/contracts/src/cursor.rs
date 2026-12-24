//! The shapes a cursor can have: the platform reports them, the telemetry stores them (plan v8 U-02).

use serde::{Deserialize, Serialize};

/// The shape of the cursor; the text in a telemetry file is the name in kebab case.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CursorShape {
    /// The normal arrow.
    Arrow,
    /// The text beam.
    Text,
    /// The pointing hand over a link.
    Pointer,
    /// The cross.
    Crosshair,
    /// The open hand.
    OpenHand,
    /// The closed hand.
    ClosedHand,
    /// Resize left-right.
    ResizeEw,
    /// Resize up-down.
    ResizeNs,
    /// Not allowed.
    NotAllowed,
    /// Move in all directions.
    Move,
    /// Resize from top-left to bottom-right.
    ResizeNwse,
    /// Resize from top-right to bottom-left.
    ResizeNesw,
}

impl CursorShape {
    /// Every shape; the order is part of the format.
    pub const ALL: [Self; 12] = [
        Self::Arrow,
        Self::Text,
        Self::Pointer,
        Self::Crosshair,
        Self::OpenHand,
        Self::ClosedHand,
        Self::ResizeEw,
        Self::ResizeNs,
        Self::NotAllowed,
        Self::Move,
        Self::ResizeNwse,
        Self::ResizeNesw,
    ];
}
