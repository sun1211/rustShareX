//! Map and corner warps: displacement map, page curl, perspective warp.
//! Original: `ImageEffects/Manipulations/{DisplacementMap, PageCurl, PerspectiveWarp}ImageEffect.cs`.
//! Ported from: `$TS image-effects/manipulations/warp-effects.ts`.

use super::part1_pixels::{
    CLEAR, Pixel, blend_pixels, generate_image, multiply_rgb, pixel_xy, sample_clamped, smooth_step,
};
use crate::adjustments::pixels::{clamp, fround};
use crate::adjustments::{SLIDER, define_in};
use crate::helpers::{color_of, num, str_of};
use crate::{
    EffectCategory, EffectContext, EffectError, EffectSpec, ImageEffect, NumericOptions, color_param,
    define_effect, enum_param, file_path_param, float_slider, int_numeric,
};
use std::sync::Arc;
use sx_color::{Rgba, round_half_even};
use sx_raster::RgbaImage;
use sx_sharex_json::Object;

/// Scales a source coordinate to the map's size (Original: ScaleCoordinate).
fn scale_coordinate(coordinate: i64, source_length: u32, target_length: u32) -> i64 {
    // A single row or column maps to index 0
    if target_length <= 1 || source_length <= 1 {
        return 0;
    }
    let scaled = (coordinate as f64 * f64::from(target_length - 1)) / f64::from(source_length - 1);
    clamp(round_half_even(scaled), 0.0, f64::from(target_length - 1)) as i64
}

/// Original: DisplacementMap — red / green of a map picture move pixels in x / y (nearest sampling).
fn displacement_map(
    image: &RgbaImage,
    values: &Object,
    context: &EffectContext,
) -> Result<RgbaImage, EffectError> {
    let amount_x = num(values, "amount_x");
    let amount_y = num(values, "amount_y");
    // No displacement requested
    if amount_x.abs() < 0.0001 && amount_y.abs() < 0.0001 {
        return Ok(image.clone());
    }
    // The map is the selected file when it can be read, otherwise the source itself
    let path = str_of(values, "map_file_path");
    // An empty path names no file
    let loaded = if path.trim().is_empty() {
        None
    } else {
        context
            .assets
            .as_ref()
            .and_then(|assets| assets.read_image(&path))
    };
    let map = loaded.as_ref().unwrap_or(image);
    let (width, height) = (image.width(), image.height());
    generate_image(width, height, |x, y| {
        // The map pixel for this output position, then the displacement in x (red) and y (green)
        let m = pixel_xy(
            map,
            scale_coordinate(x, width, map.width()),
            scale_coordinate(y, height, map.height()),
        );
        let dx = (f64::from(m[0]) / 255.0 - 0.5) * 2.0 * amount_x;
        let dy = (f64::from(m[1]) / 255.0 - 0.5) * 2.0 * amount_y;
        let sx = clamp(round_half_even(x as f64 + dx), 0.0, f64::from(width) - 1.0) as i64;
        let sy = clamp(round_half_even(y as f64 + dy), 0.0, f64::from(height) - 1.0) as i64;
        pixel_xy(image, sx, sy)
    })
}

/// The corner a page curl starts from.
#[derive(Clone, Copy)]
enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

impl Corner {
    /// The corner of a stored name (bottom left for any other text, like the `$TS` default branch).
    fn from_name(name: &str) -> Self {
        // Each named corner, anything else is the last one
        match name {
            "TopLeft" => Self::TopLeft,
            "TopRight" => Self::TopRight,
            "BottomRight" => Self::BottomRight,
            _ => Self::BottomLeft,
        }
    }

    /// Image position to the distance from this corner along each axis (its own inverse).
    fn local(self, width: u32, height: u32, x: f64, y: f64) -> (f64, f64) {
        let (right, bottom) = (f64::from(width) - 1.0, f64::from(height) - 1.0);
        // Each corner measures from its own edges
        match self {
            Self::TopLeft => (x, y),
            Self::TopRight => (right - x, y),
            Self::BottomRight => (right - x, bottom - y),
            Self::BottomLeft => (x, bottom - y),
        }
    }
}

/// Original: PageCurl — the corner is folded over a diagonal line and tinted with the back colour.
fn page_curl(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let corner = Corner::from_name(&str_of(values, "corner"));
    let back = color_of(values, "back_color");
    let back_color: Pixel = [back.r, back.g, back.b, back.a];
    let (width, height) = (image.width(), image.height());
    let curl_size =
        (f64::from(width.min(height)) * clamp(num(values, "curl_size"), 5.0, 80.0) / 100.0).max(12.0);
    let depth = clamp(num(values, "curl_depth"), 0.0, 100.0) / 100.0;
    let shadow = clamp(num(values, "shadow_strength"), 0.0, 100.0) / 100.0;
    let fold_line = curl_size * (0.78 + depth * 0.22);
    let shadow_width = (curl_size * (0.08 + shadow * 0.2 + depth * 0.1)).max(4.0);
    generate_image(width, height, |x, y| {
        let original = pixel_xy(image, x, y);
        let (local_x, local_y) = corner.local(width, height, x as f64, y as f64);
        // Far from the corner nothing changes
        if local_x > curl_size + shadow_width || local_y > curl_size + shadow_width {
            return original;
        }
        let diagonal = local_x + local_y;
        // Inside the fold: show the reflected page back, blended with the back colour and a highlight
        if diagonal <= fold_line {
            let (sample_x, sample_y) = corner.local(width, height, fold_line - local_y, fold_line - local_x);
            let reflected = sample_clamped(image, sample_x, sample_y);
            let curl_mix = 0.28 + depth * 0.28 + (1.0 - diagonal / fold_line) * 0.18;
            let curled = blend_pixels(reflected, back_color, curl_mix);
            let highlight = (0.05 + depth * 0.09) * smooth_step(fold_line * 0.55, 0.0, diagonal);
            // The highlight is the last layer of the fold
            return blend_pixels(curled, [255, 255, 255, curled[3]], highlight);
        }
        // Just beyond the fold: a shadow that fades out
        if diagonal < fold_line + shadow_width {
            let fade = 1.0 - (diagonal - fold_line) / shadow_width;
            return multiply_rgb(original, 1.0 - shadow * fade * 0.42);
        }
        original
    })
}

/// Solves the 8x8 system of a homography with Gauss-Jordan elimination (Original: TrySolveLinearSystem); `None` when singular.
fn solve_linear_system(a: &[[f64; 8]], b: &[f64]) -> Option<Vec<f64>> {
    let n = 8;
    // The augmented matrix: each row followed by its right-hand side
    let mut aug: Vec<Vec<f64>> = a
        .iter()
        .zip(b)
        .map(|(row, rhs)| row.iter().copied().chain(std::iter::once(*rhs)).collect())
        .collect();
    // Eliminate column by column with partial pivoting
    for col in 0..n {
        let mut pivot = col;
        let mut max = aug[pivot][col].abs();
        // Find the row with the largest value in this column
        for (row, line) in aug.iter().enumerate().skip(col + 1) {
            let value = line[col].abs();
            // A larger pivot is numerically safer
            if value > max {
                max = value;
                pivot = row;
            }
        }
        // Singular matrix
        if max < 1e-12 {
            return None;
        }
        aug.swap(col, pivot);
        let div = aug[col][col];
        // Normalise the pivot row
        for cell in &mut aug[col][col..=n] {
            *cell /= div;
        }
        let pivot_row = aug[col].clone();
        // Clear the column in every other row
        for (row, line) in aug.iter_mut().enumerate() {
            // The pivot row itself stays
            if row == col {
                continue;
            }
            let factor = line[col];
            // Nothing to subtract
            if factor.abs() < 1e-12 {
                continue;
            }
            // Subtract the scaled pivot row from this row
            for (cell, pivot_value) in line[col..=n].iter_mut().zip(&pivot_row[col..=n]) {
                *cell -= factor * pivot_value;
            }
        }
    }
    Some(aug.iter().map(|row| row[n]).collect())
}

/// Original: TryComputeHomography — maps points of `src` to `dst`; the 9 matrix entries (the last is 1).
fn compute_homography(src: &[(f64, f64); 4], dst: &[(f64, f64); 4]) -> Option<Vec<f64>> {
    let mut a = Vec::with_capacity(8);
    let mut b = Vec::with_capacity(8);
    // Two equations per point pair
    for (&(x, y), &(u, w)) in src.iter().zip(dst) {
        a.push([x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y]);
        b.push(u);
        a.push([0.0, 0.0, 0.0, x, y, 1.0, -w * x, -w * y]);
        b.push(w);
    }
    let mut solution = solve_linear_system(&a, &b)?;
    solution.push(1.0);
    Some(solution)
}

const PERSPECTIVE_KEYS: [&str; 8] = [
    "top_left_x",
    "top_left_y",
    "top_right_x",
    "top_right_y",
    "bottom_right_x",
    "bottom_right_y",
    "bottom_left_x",
    "bottom_left_y",
];
const PERSPECTIVE_LABELS: [&str; 8] = [
    "Top left X",
    "Top left Y",
    "Top right X",
    "Top right Y",
    "Bottom right X",
    "Bottom right Y",
    "Bottom left X",
    "Bottom left Y",
];

/// Original: PerspectiveWarp — the corners are moved by the given offsets; nearest sampling through the inverse homography.
fn perspective_warp(image: &RgbaImage, values: &Object) -> Result<RgbaImage, EffectError> {
    let moves = PERSPECTIVE_KEYS.map(|key| num(values, key));
    // No corner moved
    if moves.iter().all(|m| *m == 0.0) {
        return Ok(image.clone());
    }
    let [tlx, tly, trx, try_, brx, bry, blx, bly] = moves;
    let (width, height) = (image.width(), image.height());
    let right = f64::from(width) - 1.0;
    let bottom = f64::from(height) - 1.0;
    let src_quad = [(0.0, 0.0), (right, 0.0), (right, bottom), (0.0, bottom)];
    let dst_quad = [
        (tlx, tly),
        (right + trx, try_),
        (right + brx, bottom + bry),
        (blx, bottom + bly),
    ];
    // The homography from output positions to source positions
    let Some(inverse) = compute_homography(&dst_quad, &src_quad) else {
        // Degenerate quad: unchanged
        return Ok(image.clone());
    };
    generate_image(width, height, |x, y| {
        let (fx, fy) = (x as f64, y as f64);
        let w = inverse[6] * fx + inverse[7] * fy + inverse[8];
        // Points at infinity are transparent
        if w.abs() < 1e-8 {
            return CLEAR;
        }
        let sx = fround((inverse[0] * fx + inverse[1] * fy + inverse[2]) / w);
        let sy = fround((inverse[3] * fx + inverse[4] * fy + inverse[5]) / w);
        // Outside the source area is transparent (NaN counts as outside)
        if !(sx >= 0.0 && sy >= 0.0 && sx <= right && sy <= bottom) {
            return CLEAR;
        }
        pixel_xy(
            image,
            clamp(round_half_even(sx), 0.0, right) as i64,
            clamp(round_half_even(sy), 0.0, bottom) as i64,
        )
    })
}

/// The three effects of this file (an enum with a bad default would only drop its effect; the tests count).
pub(super) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    let manipulations = EffectCategory::Manipulations;
    let numeric = NumericOptions::default();
    let mut all = vec![define_effect(
        manipulations,
        EffectSpec {
            id: "displacement_map".into(),
            name: "Displacement map".into(),
            icon_key: "map".into(),
            description: "Displaces pixels using a map image.".into(),
            parameters: vec![
                file_path_param("map_file_path", "Map file path", "", None, None),
                float_slider("amount_x", "Amount X", -200.0, 200.0, 20.0, &SLIDER),
                float_slider("amount_y", "Amount Y", -200.0, 200.0, 20.0, &SLIDER),
            ],
            execution_mode: None,
            apply: Arc::new(displacement_map),
        },
    )];
    let corner = enum_param(
        "corner",
        "Corner",
        "BottomRight",
        &[
            ("Top left", "TopLeft"),
            ("Top right", "TopRight"),
            ("Bottom right", "BottomRight"),
            ("Bottom left", "BottomLeft"),
        ],
        None,
    )
    .ok();
    // The page curl exists only when its enum builds
    if let Some(corner) = corner {
        all.push(define_in(
            manipulations,
            "page_curl",
            "Page curl",
            "rotate_cw_square",
            "Simulates a page curl at a corner of the image.",
            vec![
                corner,
                float_slider("curl_size", "Curl size", 5.0, 80.0, 28.0, &SLIDER),
                float_slider("curl_depth", "Curl depth", 0.0, 100.0, 55.0, &SLIDER),
                float_slider("shadow_strength", "Shadow strength", 0.0, 100.0, 60.0, &SLIDER),
                color_param(
                    "back_color",
                    "Back color",
                    Rgba {
                        r: 248,
                        g: 244,
                        b: 236,
                        a: 255,
                    },
                    None,
                ),
            ],
            page_curl,
        ));
    }
    all.push(define_in(
        manipulations,
        "perspective_warp",
        "Perspective warp",
        "move_diagonal",
        "Applies a perspective warp transformation.",
        PERSPECTIVE_KEYS
            .iter()
            .zip(PERSPECTIVE_LABELS)
            .map(|(key, label)| int_numeric(key, label, -500.0, 500.0, 0.0, &numeric))
            .collect(),
        perspective_warp,
    ));
    all
}
