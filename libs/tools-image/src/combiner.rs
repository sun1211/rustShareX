//! Image combiner layout (original: `ImageCombinerOptions` + `SkiaImageHelpers.CombineImages`): images in a row or column
//! (wrapping after N), aligned inside their row or column, with spacing.

use crate::geometry::{Rect, Size};

/// Original: `ImageCombinerOrientation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombinerOrientation {
    /// Images in a column.
    Vertical,
    /// Images in a row.
    Horizontal,
}

/// Original: `ImageCombinerAlignment`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombinerAlignment {
    /// Left (vertical) or top (horizontal).
    LeftOrTop,
    /// Centered.
    Center,
    /// Right (vertical) or bottom (horizontal).
    RightOrBottom,
}

/// Original: `ImageCombinerOptions`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CombinerOptions {
    /// Row or column.
    pub orientation: CombinerOrientation,
    /// Alignment inside the row or column.
    pub alignment: CombinerAlignment,
    /// Pixels between images.
    pub space: i64,
    /// Start a new row/column after this many images (0 = never).
    pub wrap_after: i64,
    /// Fill the canvas with the bottom-right pixel of the first image.
    pub auto_fill_background: bool,
}

impl Default for CombinerOptions {
    fn default() -> Self {
        // The original's defaults: vertical, left, no space, no wrap, auto fill
        Self {
            orientation: CombinerOrientation::Vertical,
            alignment: CombinerAlignment::LeftOrTop,
            space: 0,
            wrap_after: 0,
            auto_fill_background: true,
        }
    }
}

/// Where every image goes and how large the canvas is.
#[derive(Clone, Debug, PartialEq)]
pub struct CombinePlan {
    /// One rectangle per input image.
    pub rects: Vec<Rect<i64>>,
    /// Canvas width.
    pub width: i64,
    /// Canvas height.
    pub height: i64,
}

/// Original: `CanCombine`: two or more images and not busy.
pub fn can_combine(image_count: usize, is_busy: bool) -> bool {
    image_count > 1 && !is_busy
}

/// Original: `CombineImages` layout: positions every image and returns the union rectangle; `None` without images.
pub fn plan_combine(sizes: &[Size], options: &CombinerOptions) -> Option<CombinePlan> {
    // Nothing to place
    if sizes.is_empty() {
        return None;
    }
    let horizontal = options.orientation == CombinerOrientation::Horizontal;
    let space = options.space;
    // The side that is measured per group: heights in a row, widths in a column
    let cross = |s: &Size| i64::from(if horizontal { s.height } else { s.width });
    let mut rects = Vec::with_capacity(sizes.len());
    let (mut x, mut y) = (0_i64, 0_i64);
    // The size of the current row or column: the largest height / width in it
    let mut current_size = 0_i64;
    // Place the images one by one in order
    for (i, size) in sizes.iter().enumerate() {
        // 1. At the start of a wrapped group (or the first image) measure the group and move to the next row / column
        if options.wrap_after > 0 {
            let wrap = usize::try_from(options.wrap_after).unwrap_or(usize::MAX);
            // Every wrap-th image starts a new group
            if i % wrap == 0 {
                // Later groups start below (horizontal) or to the right (vertical) of the previous one
                if i > 0 {
                    if horizontal {
                        x = 0;
                        y += current_size + space;
                    } else {
                        x += current_size + space;
                        y = 0;
                    }
                }
                let end = i.saturating_add(wrap).min(sizes.len());
                current_size = sizes
                    .get(i..end)
                    .unwrap_or(&[])
                    .iter()
                    .map(cross)
                    .max()
                    .unwrap_or(0);
            }
        } else if i == 0 {
            // Without wrapping the whole list is one group
            current_size = sizes.iter().map(cross).max().unwrap_or(0);
        }
        // 2. Alignment inside the group with C# integer division
        let own = cross(size);
        // Pick the offset by alignment
        let offset = match options.alignment {
            // Center halves the free space (both halves truncated)
            CombinerAlignment::Center => current_size / 2 - own / 2,
            // The far side takes all of the free space
            CombinerAlignment::RightOrBottom => current_size - own,
            CombinerAlignment::LeftOrTop => 0,
        };
        let (width, height) = (i64::from(size.width), i64::from(size.height));
        // Orientation decides which axis carries the offset
        rects.push(if horizontal {
            Rect {
                x,
                y: y + offset,
                width,
                height,
            }
        } else {
            Rect {
                x: x + offset,
                y,
                width,
                height,
            }
        });
        // 3. The next image follows after this one and the spacing
        if horizontal {
            x += width + space;
        } else {
            y += height + space;
        }
    }
    // The result covers the union of all rectangles (they all start at or after the origin)
    let left = rects.iter().map(|r| r.x).min().unwrap_or(0);
    let top = rects.iter().map(|r| r.y).min().unwrap_or(0);
    let right = rects.iter().map(|r| r.x + r.width).max().unwrap_or(0);
    let bottom = rects.iter().map(|r| r.y + r.height).max().unwrap_or(0);
    Some(CombinePlan {
        rects,
        width: right - left,
        height: bottom - top,
    })
}
