//! Adaptive frame quantiser. Builds a frame-local palette from a 5-bit-per-channel colour histogram by repeatedly splitting
//! the colour cube with the best variance gain (Wu's method). Palette index 255 is reserved for GIF transparency, leaving 255
//! entries for opaque colours.
//!
//! Original: `GifFrameQuantizer`. Ported from: `$TS packages/core/src/formats/image/gif/frame-quantizer.ts`.
// Histogram indices are built from 5-bit channel values (at most 33^3 cells) and every sum is held in an f64 that is exact for
// integers up to 2^53 (the largest sum is 255 times the pixel count), so plain arithmetic and indexing stay in range.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use super::indexed::{GifColor, IndexedImage};
use crate::error::CodecError;
use sx_raster::RgbaImage;

const COLOR_BITS: usize = 5;
const SIDE: usize = 1 << COLOR_BITS;
const HIST_SIDE: usize = SIDE + 1;
const HIST_LENGTH: usize = HIST_SIDE * HIST_SIDE * HIST_SIDE;
const MAX_OPAQUE_COLORS: usize = 255;
const TRANSPARENT_INDEX: u8 = 255;
const ALPHA_THRESHOLD: u8 = 128;

/// A box of the histogram: lower bounds exclusive, upper bounds inclusive.
#[derive(Debug, Clone, Copy)]
struct Cube {
    r_min: usize,
    r_max: usize,
    g_min: usize,
    g_max: usize,
    b_min: usize,
    b_max: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    None,
    Red,
    Green,
    Blue,
}

fn hist_index(r: usize, g: usize, b: usize) -> usize {
    (r * HIST_SIDE + g) * HIST_SIDE + b
}

fn lookup_index(r: usize, g: usize, b: usize) -> usize {
    (r * SIDE + g) * SIDE + b
}

/// Integer division of non-negative exact doubles, truncating like C# long division.
fn divide(value: f64, divisor: f64) -> f64 {
    (value - (value % divisor)) / divisor
}

/// The per-cell sums of weights and colour channels, later turned into prefix sums.
struct ColorMoments {
    weights: Vec<f64>,
    reds: Vec<f64>,
    greens: Vec<f64>,
    blues: Vec<f64>,
    distinct_color_count: usize,
}

/// The best cut found so far.
struct Best {
    score: f64,
    axis: Axis,
    cut: usize,
}

impl ColorMoments {
    fn new() -> Self {
        Self {
            weights: vec![0.0; HIST_LENGTH],
            reds: vec![0.0; HIST_LENGTH],
            greens: vec![0.0; HIST_LENGTH],
            blues: vec![0.0; HIST_LENGTH],
            distinct_color_count: 0,
        }
    }

    /// Counts every pixel that is opaque enough into the histogram cell of its 5-bit colour.
    fn add_pixels(&mut self, image: &RgbaImage) {
        // Visit every pixel
        for pixel in image.data().chunks_exact(4) {
            // Mostly transparent pixels do not take part in the palette
            if pixel[3] < ALPHA_THRESHOLD {
                continue;
            }
            let (red, green, blue) = (pixel[0], pixel[1], pixel[2]);
            let index = hist_index(
                usize::from(red >> (8 - COLOR_BITS)) + 1,
                usize::from(green >> (8 - COLOR_BITS)) + 1,
                usize::from(blue >> (8 - COLOR_BITS)) + 1,
            );
            // The first pixel in a cell makes it a new distinct colour
            if self.weights[index] == 0.0 {
                self.distinct_color_count += 1;
            }
            self.weights[index] += 1.0;
            self.reds[index] += f64::from(red);
            self.greens[index] += f64::from(green);
            self.blues[index] += f64::from(blue);
        }
    }

    /// Turns the per-cell sums into 3-D prefix sums so the total of any cube is eight lookups.
    fn calculate_cumulative_moments(&mut self) {
        // One red plane at a time; the area arrays accumulate over green within the plane
        for red in 1..=SIDE {
            let mut area_weights = [0f64; HIST_SIDE];
            let mut area_reds = [0f64; HIST_SIDE];
            let mut area_greens = [0f64; HIST_SIDE];
            let mut area_blues = [0f64; HIST_SIDE];
            // Within the plane, one green row at a time
            for green in 1..=SIDE {
                let (mut line_weight, mut line_red, mut line_green, mut line_blue) = (0f64, 0f64, 0f64, 0f64);
                // Running sums along blue, added to the plane sums and to the previous red plane
                for blue in 1..=SIDE {
                    let index = hist_index(red, green, blue);
                    line_weight += self.weights[index];
                    line_red += self.reds[index];
                    line_green += self.greens[index];
                    line_blue += self.blues[index];
                    area_weights[blue] += line_weight;
                    area_reds[blue] += line_red;
                    area_greens[blue] += line_green;
                    area_blues[blue] += line_blue;
                    let previous = hist_index(red - 1, green, blue);
                    self.weights[index] = self.weights[previous] + area_weights[blue];
                    self.reds[index] = self.reds[previous] + area_reds[blue];
                    self.greens[index] = self.greens[previous] + area_greens[blue];
                    self.blues[index] = self.blues[previous] + area_blues[blue];
                }
            }
        }
    }
}

/// The total of `moments` inside `cube`: eight lookups of the prefix sums.
fn volume(cube: &Cube, moments: &[f64]) -> f64 {
    moments[hist_index(cube.r_max, cube.g_max, cube.b_max)]
        - moments[hist_index(cube.r_max, cube.g_max, cube.b_min)]
        - moments[hist_index(cube.r_max, cube.g_min, cube.b_max)]
        + moments[hist_index(cube.r_max, cube.g_min, cube.b_min)]
        - moments[hist_index(cube.r_min, cube.g_max, cube.b_max)]
        + moments[hist_index(cube.r_min, cube.g_max, cube.b_min)]
        + moments[hist_index(cube.r_min, cube.g_min, cube.b_max)]
        - moments[hist_index(cube.r_min, cube.g_min, cube.b_min)]
}

fn score(red: f64, green: f64, blue: f64, weight: f64) -> f64 {
    (red * red + green * green + blue * blue) / weight
}

impl ColorMoments {
    /// Best cut of one axis, updating `best` when its score beats the current one.
    fn evaluate_cuts(
        &self,
        cube: &Cube,
        axis: Axis,
        first: usize,
        last: usize,
        totals: [f64; 4],
        best: &mut Best,
    ) {
        let [total_weight, total_red, total_green, total_blue] = totals;
        // Try every cut position strictly inside the cube
        for cut in first..last {
            let mut candidate = *cube;
            // The candidate is the lower half of the cube cut at `cut` along the axis
            match axis {
                Axis::Red => candidate.r_max = cut,
                Axis::Green => candidate.g_max = cut,
                Axis::Blue | Axis::None => candidate.b_max = cut,
            }
            let first_weight = volume(&candidate, &self.weights);
            let second_weight = total_weight - first_weight;
            // A cut that leaves one side empty is useless
            if first_weight == 0.0 || second_weight == 0.0 {
                continue;
            }
            let first_red = volume(&candidate, &self.reds);
            let first_green = volume(&candidate, &self.greens);
            let first_blue = volume(&candidate, &self.blues);
            let candidate_score = score(first_red, first_green, first_blue, first_weight)
                + score(
                    total_red - first_red,
                    total_green - first_green,
                    total_blue - first_blue,
                    second_weight,
                );
            // Keep the best cut seen (the first one wins ties)
            if candidate_score > best.score {
                best.score = candidate_score;
                best.axis = axis;
                best.cut = cut;
            }
        }
    }

    /// Splits the cube along the axis and cut with the highest score; `None` when nothing improves it.
    fn try_split(&self, cube: &Cube) -> Option<(Cube, Cube, f64)> {
        let total_weight = volume(cube, &self.weights);
        let total_red = volume(cube, &self.reds);
        let total_green = volume(cube, &self.greens);
        let total_blue = volume(cube, &self.blues);
        let original_score = score(total_red, total_green, total_blue, total_weight);
        let mut best = Best {
            score: f64::NEG_INFINITY,
            axis: Axis::None,
            cut: 0,
        };
        let totals = [total_weight, total_red, total_green, total_blue];
        // Axes in the original's order (red, green, blue), so ties resolve the same way
        self.evaluate_cuts(cube, Axis::Red, cube.r_min + 1, cube.r_max, totals, &mut best);
        self.evaluate_cuts(cube, Axis::Green, cube.g_min + 1, cube.g_max, totals, &mut best);
        self.evaluate_cuts(cube, Axis::Blue, cube.b_min + 1, cube.b_max, totals, &mut best);
        let (mut first, mut second) = (*cube, *cube);
        // Apply the best cut to both halves
        match best.axis {
            Axis::Red => {
                first.r_max = best.cut;
                second.r_min = best.cut;
            }
            Axis::Green => {
                first.g_max = best.cut;
                second.g_min = best.cut;
            }
            Axis::Blue => {
                first.b_max = best.cut;
                second.b_min = best.cut;
            }
            // No usable cut at all
            Axis::None => return None,
        }
        let gain = best.score - original_score;
        // A split only counts when it improves the score
        if gain > 0.0 {
            Some((first, second, gain))
        } else {
            None
        }
    }

    fn create_palette(&mut self, maximum_color_count: usize) -> Vec<GifColor> {
        // No opaque pixel at all: a single black entry
        if self.distinct_color_count == 0 {
            return vec![GifColor {
                r: 0,
                g: 0,
                b: 0,
                a: 255,
            }];
        }
        self.calculate_cumulative_moments();
        let target = maximum_color_count.min(self.distinct_color_count);
        let mut cubes = vec![Cube {
            r_min: 0,
            r_max: SIDE,
            g_min: 0,
            g_max: SIDE,
            b_min: 0,
            b_max: SIDE,
        }];
        // Split the cube with the best gain until there are enough colours or nothing can be split
        while cubes.len() < target {
            let mut best_gain = 0.0;
            let mut best_split: Option<(usize, Cube, Cube)> = None;
            // Compare every cube's best split
            for (index, cube) in cubes.iter().enumerate() {
                // Strictly greater gain wins, so the earliest cube wins ties
                if let Some((first, second, gain)) = self.try_split(cube)
                    && gain > best_gain
                {
                    best_gain = gain;
                    best_split = Some((index, first, second));
                }
            }
            // Nothing left to split
            let Some((index, first, second)) = best_split else {
                break;
            };
            cubes[index] = first;
            cubes.push(second);
        }
        // Each cube's colour is the rounded mean of the pixels inside it
        cubes
            .iter()
            .map(|cube| {
                let weight = volume(cube, &self.weights);
                let mean = |moments: &[f64]| {
                    // An empty cube has no mean (cannot happen for the cubes made by a split)
                    if weight == 0.0 {
                        return 0;
                    }
                    divide(volume(cube, moments) + divide(weight, 2.0), weight).clamp(0.0, 255.0) as u8
                };
                GifColor {
                    r: mean(&self.reds),
                    g: mean(&self.greens),
                    b: mean(&self.blues),
                    a: 255,
                }
            })
            .collect()
    }
}

/// For each 5-bit colour cell, the palette entry closest to the cell centre by a redmean-weighted distance.
fn create_color_lookup(palette: &[GifColor]) -> Vec<u8> {
    let mut lookup = vec![0u8; SIDE * SIDE * SIDE];
    // Visit every cell of the 32x32x32 colour cube
    for red in 0..SIDE {
        let red_value = ((red << (8 - COLOR_BITS)) + 4).min(255) as i64;
        // Green slices of this red plane
        for green in 0..SIDE {
            let green_value = ((green << (8 - COLOR_BITS)) + 4).min(255) as i64;
            // Blue cells of this green row
            for blue in 0..SIDE {
                let blue_value = ((blue << (8 - COLOR_BITS)) + 4).min(255) as i64;
                let mut best_distance = i64::MAX;
                let mut best_index = 0usize;
                // Compare the cell centre with every palette colour
                for (palette_index, color) in palette.iter().enumerate() {
                    let red_difference = red_value - i64::from(color.r);
                    let green_difference = green_value - i64::from(color.g);
                    let blue_difference = blue_value - i64::from(color.b);
                    // "Redmean" weights: red matters more for reddish colours, blue for bluish ones (integer maths as in C#)
                    let red_mean = (red_value + i64::from(color.r)) / 2;
                    let red_weight = 2 + red_mean / 128;
                    let blue_weight = 2 + (255 - red_mean) / 128;
                    let distance = red_weight * red_difference * red_difference
                        + 4 * green_difference * green_difference
                        + blue_weight * blue_difference * blue_difference;
                    // Strictly smaller distance wins (first best match)
                    if distance < best_distance {
                        best_distance = distance;
                        best_index = palette_index;
                    }
                }
                lookup[lookup_index(red, green, blue)] = best_index as u8;
            }
        }
    }
    lookup
}

/// Original: `GifFrameQuantizer.Quantize`: the Adaptive GIF quality.
pub fn quantize_adaptive(image: &RgbaImage) -> Result<IndexedImage, CodecError> {
    let mut moments = ColorMoments::new();
    moments.add_pixels(image);
    let palette_colors = moments.create_palette(MAX_OPAQUE_COLORS);
    let lookup = create_color_lookup(&palette_colors);
    // 256 entries: the opaque palette, black padding, and transparency at the reserved last index
    let mut palette = vec![
        GifColor {
            r: 0,
            g: 0,
            b: 0,
            a: 255
        };
        256
    ];
    // Copy the opaque palette over the padding
    for (slot, color) in palette.iter_mut().zip(&palette_colors) {
        *slot = *color;
    }
    palette[usize::from(TRANSPARENT_INDEX)] = GifColor {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    // Mostly transparent pixels use the reserved index, others the lookup of their 5-bit colour
    let indices = image
        .data()
        .chunks_exact(4)
        .map(|p| {
            // The reserved index for see-through pixels
            if p[3] < ALPHA_THRESHOLD {
                return TRANSPARENT_INDEX;
            }
            lookup[lookup_index(
                usize::from(p[0] >> (8 - COLOR_BITS)),
                usize::from(p[1] >> (8 - COLOR_BITS)),
                usize::from(p[2] >> (8 - COLOR_BITS)),
            )]
        })
        .collect();
    IndexedImage::new(image.width(), image.height(), indices, palette)
}
