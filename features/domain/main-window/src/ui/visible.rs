//! Which tiles the grid draws and which load their picture (thumbnail-grid rules of S-SHELL-01).
//!
//! Original: none. Ported from: `$TS packages/ui-dom/src/main-window/thumbnail-grid.tsx` (memoised tiles, lazy images,
//! combine targets).

use crate::tiles::{TileKind, TileTask, can_combine_tiles, tile_kind};
use std::ops::Range;

/// Pictures load this many points beyond the visible area.
pub const LOAD_MARGIN: f32 = 300.0;

/// How many tiles fit in one row.
pub fn columns_for(width: f32, tile_width: f32, gap: f32) -> usize {
    // At least one column, even in a window narrower than a tile
    (((width + gap) / (tile_width + gap)).floor() as usize).max(1)
}

/// The tile index range of grid rows `rows`.
pub fn tiles_of_rows(rows: &Range<usize>, columns: usize, total: usize) -> Range<usize> {
    // The last row may be partial
    (rows.start * columns).min(total)..(rows.end * columns).min(total)
}

/// The tiles whose picture should load: the visible rows plus a margin of at least [`LOAD_MARGIN`] or one screen.
pub fn near_range(
    rows: &Range<usize>,
    columns: usize,
    total: usize,
    row_h: f32,
    screen_h: f32,
) -> Range<usize> {
    // The margin is a whole number of rows: the larger of the fixed margin and one screen
    let margin_rows = (LOAD_MARGIN.max(screen_h) / row_h).ceil() as usize;
    // Rows around the visible ones, clamped at the top
    let near = rows.start.saturating_sub(margin_rows)..rows.end.saturating_add(margin_rows);
    tiles_of_rows(&near, columns, total)
}

/// The ids a drag of `source` may land on: only tiles that can combine with it.
pub fn combine_targets(source: Option<&TileTask>, tasks: &[TileTask]) -> Vec<String> {
    // No drag, no target
    let Some(source) = source else {
        return Vec::new();
    };
    tasks
        .iter()
        // A tile is never its own target
        .filter(|t| t.id != source.id && can_combine_tiles(Some(source), t))
        .map(|t| t.id.clone())
        .collect()
}

/// Whether a tile is an image (it has a picture to load).
pub fn has_picture(task: &TileTask) -> bool {
    tile_kind(task) == TileKind::Image
}

/// What releasing a dragged tile does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropOutcome {
    /// Combine the two images (the zone decides the direction).
    Combine,
    /// Nothing: an own-tile drop never uploads.
    Nothing,
}

/// The outcome of dropping `source` on `target`.
pub fn drop_outcome(source: &str, target: &str, combinable: bool) -> DropOutcome {
    // Dropping on itself, or on a tile that cannot combine, does nothing
    if source == target || !combinable {
        return DropOutcome::Nothing;
    }
    DropOutcome::Combine
}
