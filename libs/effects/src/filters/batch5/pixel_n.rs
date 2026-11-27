//! Filter batch 5, part C: UnsharpMask, VhsTapeDamage, Vignette, VintagePrintDamage, VoronoiMosaic, WatercolorBorder,
//! WatercolorKuwahara, WetPlateCollodion, WindStreaks, WoodcutPrint, WoodenFrame, XRayScan, ZoomBlur.
//!
//! Original: `ImageEffects/Filters/{UnsharpMask, VhsTapeDamage, Vignette, VintagePrintDamage, VoronoiMosaic, WatercolorBorder,
//! WatercolorKuwahara, WetPlateCollodion, WindStreaks, WoodcutPrint, WoodenFrame, XRayScan, ZoomBlur}ImageEffect.cs`.
//! Ported from: `$TS .../image-effects/filters/pixel-filters-n.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use std::sync::Arc;
use sx_raster::RgbaImage;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        unsharp_mask(),
        vhs_tape_damage(),
        vignette(),
        vintage_print_damage(),
        voronoi_mosaic(),
        watercolor_border(),
        watercolor_kuwahara(),
        wet_plate_collodion(),
        wind_streaks(),
        woodcut_print(),
        wooden_frame(),
        x_ray_scan(),
        zoom_blur(),
    ]
}

/// Luminance of the pixel at (x, y) on the 0..1 scale.
fn lum01_at(image: &RgbaImage, x: usize, y: usize) -> f64 {
    let c = pixel_at(image, y * width_of(image) + x);
    luminance(px(c.r, c.g, c.b, 255.0)) / 255.0
}

/// Sharpens by moving each channel away from its blurred value.
fn unsharp_mask() -> Arc<dyn ImageEffect> {
    fx(
        "unsharp_mask",
        "Unsharp mask",
        "wand_sparkles",
        "Sharpens the image using an unsharp mask technique.",
        vec![
            fslider("radius", "Radius", 1.0, 100.0, 5.0),
            fslider("amount", "Amount", 0.0, 500.0, 150.0),
            islider("threshold", "Threshold", 0.0, 255.0, 0.0),
        ],
        |image, v, _| {
            let radius = clamp(n(v, "radius"), 1.0, 100.0);
            let amount = clamp(n(v, "amount"), 0.0, 500.0) / 100.0;
            let threshold = clamp(n(v, "threshold"), 0.0, 255.0);
            // No sharpening
            if amount <= 0.0 {
                return Ok(image.clone());
            }
            let sigma = radius / 3.0;
            let blurred = blur_image(image, sigma, sigma)?;
            // Each colour channel moves away from its blurred value by `amount` times the difference (small ones stay)
            map_pixels(image, |c, p| {
                let soft = pixel_at(&blurred, p);
                let sharpen = |orig: f64, blur: f64| {
                    let diff = orig - blur;
                    // Differences under the threshold are left unsharpened.
                    if diff.abs() < threshold {
                        orig
                    } else {
                        clamp_to_byte(orig + diff * amount)
                    }
                };
                px(
                    sharpen(c.r, soft.r),
                    sharpen(c.g, soft.g),
                    sharpen(c.b, soft.b),
                    c.a,
                )
            })
        },
    )
}

/// Simulated VHS tape degradation: wobble, colour bleed, noise, tracking glitches, dropouts and scanlines.
fn vhs_tape_damage() -> Arc<dyn ImageEffect> {
    fx(
        "vhs_tape_damage",
        "VHS tape damage",
        "videotape",
        "Simulates VHS tape degradation with distortion, noise, and color bleeding.",
        vec![
            fslider("distortion", "Distortion", 0.0, 100.0, 55.0),
            fslider("noise", "Noise", 0.0, 100.0, 28.0),
            fslider("color_bleed", "Color bleed", 0.0, 100.0, 30.0),
            fslider("tracking", "Tracking", 0.0, 100.0, 24.0),
            fslider("scanlines", "Scanlines", 0.0, 100.0, 48.0),
        ],
        |image, v, _| {
            let distortion = clamp(n(v, "distortion"), 0.0, 100.0) / 100.0;
            let noise = clamp(n(v, "noise"), 0.0, 100.0) / 100.0;
            let color_bleed = clamp(n(v, "color_bleed"), 0.0, 100.0) / 100.0;
            let tracking = clamp(n(v, "tracking"), 0.0, 100.0) / 100.0;
            let scanlines = clamp(n(v, "scanlines"), 0.0, 100.0) / 100.0;
            // Everything off
            if [distortion, noise, color_bleed, tracking, scanlines]
                .iter()
                .all(|&a| a <= 0.0001)
            {
                // Every strength is zero, so the picture is returned untouched.
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let bleed_px = 0.5 + color_bleed * 4.5;
            // Per row: its own horizontal wobble, tracking wave and scanline darkness
            let rows: Vec<(f64, f64, f64, f64)> = (0..h)
                .map(|y| {
                    let yf = y as f64;
                    let row_noise = hash01(y as i64, 0, 1703) * 2.0 - 1.0;
                    let shift = ((yf * 0.085 + 0.7).sin() * 0.55
                        + (yf * 0.024 - 1.6).cos() * 0.45
                        + row_noise * 0.65)
                        * distortion
                        * 10.0;
                    // Rare three-row dropout bands
                    let dropout = if hash01((y / 3) as i64, 4, 4201) > 0.987 {
                        0.35 + tracking * 0.45
                    } else {
                        0.0
                    };
                    let wave = (yf * 0.022 + 1.1).sin().max(0.0).powf(10.0) * tracking;
                    let scan = 1.0 - scanlines * 0.18 * (0.5 + 0.5 * (yf * std::f64::consts::PI).sin());
                    (shift, dropout, wave, scan)
                })
                .collect();
            generate_image(w, h, |x, y| {
                let (shift, dropout, wave, scan) = rows[y];
                let sx = x as f64 + shift;
                let yf = y as f64;
                // Red and blue are read a little to either side (colour bleeding)
                let r_sample = bilinear_sample(image, sx + bleed_px, yf);
                let g_sample = bilinear_sample(image, sx, yf);
                let b_sample = bilinear_sample(image, sx - bleed_px, yf);
                let (mut r, mut g, mut blue) = (r_sample.r, g_sample.g, b_sample.b);
                let line_noise = (hash01(x as i64, y as i64, 6113) * 2.0 - 1.0) * noise * 28.0;
                r += line_noise * 1.05;
                g += line_noise;
                blue += line_noise * 0.95;
                // Tracking glitch: a bright wave
                if wave > 0.0001 {
                    let lift = wave * 42.0;
                    r = lerp(r, 255.0, wave * 0.18);
                    g += lift * 0.22;
                    blue += lift * 0.3;
                }
                // Dropout: dark horizontal streaks in 4 px wide chunks
                if dropout > 0.0001 && hash01((x / 4) as i64, y as i64, 7001) > 0.35 {
                    r *= 1.0 - dropout;
                    g *= 1.0 - dropout * 0.95;
                    blue *= 1.0 - dropout * 0.9;
                }
                px(r * scan, g * scan, blue * scan, g_sample.a)
            })
        },
    )
}

/// Darkens the corners with a smoothstep of the distance from the centre.
fn vignette() -> Arc<dyn ImageEffect> {
    fx(
        "vignette",
        "Vignette",
        "circle_dashed",
        "Applies a vignette effect.",
        vec![
            fslider("strength", "Strength", 0.0, 1.0, 0.5),
            fslider("radius", "Radius", 0.05, 0.999, 0.75),
        ],
        |image, v, _| {
            let strength = clamp(n(v, "strength"), 0.0, 1.0);
            let radius = clamp(n(v, "radius"), 0.05, 0.999);
            // No vignette
            if strength <= 0.0 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let (cx, cy) = ((w as f64 - 1.0) * 0.5, (h as f64 - 1.0) * 0.5);
            // A one-pixel axis has no extent, so use a unit scale to avoid dividing by zero.
            let inv_cx = if cx > 0.0 { 1.0 / cx } else { 1.0 };
            // Same guard for the vertical axis.
            let inv_cy = if cy > 0.0 { 1.0 / cy } else { 1.0 };
            // Every pixel is darkened by a smoothstep of its distance from the centre
            map_pixels(image, |c, p| {
                let dx = ((p % w) as f64 - cx) * inv_cx;
                let dy = ((p / w) as f64 - cy) * inv_cy;
                let t = clamp(
                    ((dx * dx + dy * dy).sqrt() * std::f64::consts::FRAC_1_SQRT_2 - radius) / (1.0 - radius),
                    0.0,
                    1.0,
                );
                let factor = 1.0 - strength * (t * t * (3.0 - 2.0 * t));
                px(c.r * factor, c.g * factor, c.b * factor, c.a)
            })
        },
    )
}

const PRINT_SEED: i64 = 1947;

/// Aged print: sepia, fade, grain, scratches, dust and burnt edges.
fn vintage_print_damage() -> Arc<dyn ImageEffect> {
    fx(
        "vintage_print_damage",
        "Vintage print damage",
        "newspaper",
        "Simulates aged print damage with sepia toning, grain, scratches, and dust.",
        vec![
            fslider("sepia_amount", "Sepia amount", 0.0, 100.0, 65.0),
            fslider("fade_amount", "Fade amount", 0.0, 100.0, 30.0),
            fslider("grain_amount", "Grain amount", 0.0, 100.0, 25.0),
            fslider("scratch_amount", "Scratch amount", 0.0, 100.0, 25.0),
            fslider("dust_amount", "Dust amount", 0.0, 100.0, 20.0),
        ],
        |image, v, _| {
            let sepia = clamp(n(v, "sepia_amount"), 0.0, 100.0) / 100.0;
            let fade = clamp(n(v, "fade_amount"), 0.0, 100.0) / 100.0;
            let grain = clamp(n(v, "grain_amount"), 0.0, 100.0) / 100.0;
            let scratches = clamp(n(v, "scratch_amount"), 0.0, 100.0) / 100.0;
            let dust = clamp(n(v, "dust_amount"), 0.0, 100.0) / 100.0;
            // Nothing to apply
            if [sepia, fade, grain, scratches, dust].iter().all(|&a| a <= 0.0) {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let (cx, cy) = ((w as f64 - 1.0) * 0.5, (h as f64 - 1.0) * 0.5);
            // A one-pixel axis has no extent, so use a unit scale to avoid dividing by zero.
            let inv_cx = if cx > 0.0 { 1.0 / cx } else { 1.0 };
            // Same guard for the vertical axis.
            let inv_cy = if cy > 0.0 { 1.0 / cy } else { 1.0 };
            let dust_cell = (26.0 - dust * 18.0).max(8.0);
            map_pixels(image, |c, p| {
                let (x, y) = (p % w, p / w);
                let (xf, yf) = (x as f64, y as f64);
                let (mut r, mut g, mut b) = (c.r / 255.0, c.g / 255.0, c.b / 255.0);
                // 1. Sepia toning with the classic matrix
                let sr = r * 0.393 + g * 0.769 + b * 0.189;
                let sg = r * 0.349 + g * 0.686 + b * 0.168;
                let sb = r * 0.272 + g * 0.534 + b * 0.131;
                r = lerp(r, sr, sepia);
                g = lerp(g, sg, sepia);
                b = lerp(b, sb, sepia);
                // 2. Fade: lower contrast, lifted blacks, and a pull towards yellowed paper
                let contrast = 1.0 - fade * 0.35;
                let black_lift = fade * 0.045;
                r = (r - 0.5) * contrast + 0.5 + black_lift;
                g = (g - 0.5) * contrast + 0.5 + black_lift;
                b = (b - 0.5) * contrast + 0.5 + black_lift;
                let paper_mix = 0.08 + fade * 0.1;
                r = lerp(r, 0.93, paper_mix);
                g = lerp(g, 0.86, paper_mix);
                b = lerp(b, 0.74, paper_mix);
                // 3. Grain, independent per channel
                if grain > 0.0 {
                    let amp = grain * 0.12;
                    r += (hash01(x as i64, y as i64, PRINT_SEED) * 2.0 - 1.0) * amp;
                    g += (hash01(x as i64, y as i64, PRINT_SEED ^ 193) * 2.0 - 1.0) * amp;
                    b += (hash01(x as i64, y as i64, PRINT_SEED ^ 761) * 2.0 - 1.0) * amp;
                }
                // 4. Vertical scratches: some 2 px wide column groups carry a wavy light or dark line
                if scratches > 0.0 {
                    let column = (x / 2) as i64;
                    let chance = hash01(column, 0, PRINT_SEED ^ 71);
                    // Only columns above the threshold are scratched
                    if chance > 0.985 - scratches * 0.12 {
                        let center = (column * 2) as f64
                            + (hash01(column, 1, PRINT_SEED ^ 97) - 0.5) * 2.0
                            + (yf * 0.03 + chance * 12.0).sin() * (0.5 + scratches * 2.0);
                        let width_px = 0.5 + hash01(column, 2, PRINT_SEED ^ 131) * 1.8;
                        let line = (1.0 - smooth_step(0.1, 1.0, (xf - center).abs() / width_px.max(0.001)))
                            * scratches;
                        // Light or dark scratch
                        if hash01(column, 3, PRINT_SEED ^ 173) > 0.55 {
                            r += line * 0.25;
                            g += line * 0.23;
                            b += line * 0.2;
                        } else {
                            r -= line * 0.22;
                            g -= line * 0.22;
                            b -= line * 0.22;
                        }
                    }
                }
                // 5. Dust: round light or dark spots at jittered positions
                if dust > 0.0 {
                    let cell_x = (xf / dust_cell).trunc() as i64;
                    let cell_y = (yf / dust_cell).trunc() as i64;
                    // Only some cells hold a spot
                    if hash01(cell_x, cell_y, PRINT_SEED ^ 521) > 0.988 - dust * 0.23 {
                        let spot_x = (cell_x as f64 + hash01(cell_x, cell_y, PRINT_SEED ^ 577)) * dust_cell;
                        let spot_y = (cell_y as f64 + hash01(cell_x, cell_y, PRINT_SEED ^ 653)) * dust_cell;
                        let radius = dust_cell * (0.1 + 0.24 * hash01(cell_x, cell_y, PRINT_SEED ^ 997));
                        let distance = ((xf - spot_x) * (xf - spot_x) + (yf - spot_y) * (yf - spot_y)).sqrt();
                        let here = (1.0 - smooth_step(0.15, 1.0, distance / radius.max(0.001))) * dust;
                        // Light or dark spot
                        if hash01(cell_x, cell_y, PRINT_SEED ^ 733) > 0.6 {
                            r += here * 0.18;
                            g += here * 0.16;
                            b += here * 0.14;
                        } else {
                            r -= here * 0.2;
                            g -= here * 0.19;
                            b -= here * 0.18;
                        }
                    }
                }
                // 6. Burnt edges
                let dx_norm = (xf - cx) * inv_cx;
                let dy_norm = (yf - cy) * inv_cy;
                let edge = smooth_step(
                    0.62,
                    1.0,
                    (dx_norm * dx_norm + dy_norm * dy_norm).sqrt() * std::f64::consts::FRAC_1_SQRT_2,
                );
                let burn = edge * (0.1 + fade * 0.32 + scratches * 0.18);
                px(
                    r * (1.0 - burn) * 255.0,
                    g * (1.0 - burn) * 255.0,
                    b * (1.0 - burn) * 255.0,
                    c.a,
                )
            })
        },
    )
}

/// Original: NextPseudoRandom — xorshift32 on a signed int (the right shift is arithmetic like C#'s `>>`).
fn xorshift(state: i32) -> i32 {
    // Three shift-xor rounds (13, 17, 5) scramble the state.
    let mut s = state;
    s ^= s.wrapping_shl(13);
    s ^= s >> 17;
    s ^= s.wrapping_shl(5);
    s
}

/// A mosaic of Voronoi cells (seeds from an xorshift stream) coloured by their average colour.
fn voronoi_mosaic() -> Arc<dyn ImageEffect> {
    fx(
        "voronoi_mosaic",
        "Voronoi Mosaic",
        "hexagon",
        "Divides the image into Voronoi cells colored by average region color.",
        vec![
            islider("cell_count", "Cell Count", 10.0, 2000.0, 300.0),
            bparam("draw_edges", "Draw Edges", true),
            fslider("edge_thickness", "Edge Thickness", 0.5, 5.0, 1.0),
            cparam("edge_color", "Edge Color", [0, 0, 0, 255]),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image), height_of(image));
            let cell_count = clamp(n(v, "cell_count"), 2.0, 5000.0) as usize;
            // Deterministic seed points from an xorshift32 stream starting at 42: two draws per seed, x then y
            let mut seeds: Vec<(f64, f64)> = Vec::with_capacity(cell_count);
            let mut state = 42i32;
            // One pseudo-random seed point per cell.
            for _ in 0..cell_count {
                state = xorshift(state);
                let sx = (f64::from(state & 0x7fff_ffff) / 2_147_483_647.0) * w as f64;
                state = xorshift(state);
                let sy = (f64::from(state & 0x7fff_ffff) / 2_147_483_647.0) * h as f64;
                seeds.push((sx, sy));
            }
            // A grid of seed lists makes the nearest-seed search local
            let cell_size = ((w * h) as f64 / cell_count as f64).sqrt() * 2.0;
            let grid_cols = ((w as f64 / cell_size).ceil() as usize).max(1);
            let grid_rows = ((h as f64 / cell_size).ceil() as usize).max(1);
            let mut grid: Vec<Vec<usize>> = vec![Vec::new(); grid_cols * grid_rows];
            // Put every seed into its grid cell
            for (i, (sx, sy)) in seeds.iter().enumerate() {
                let gr = ((sy / cell_size).trunc() as usize).min(grid_rows - 1);
                let gc = ((sx / cell_size).trunc() as usize).min(grid_cols - 1);
                grid[gr * grid_cols + gc].push(i);
            }
            let mut assignment = vec![0usize; w * h];
            let mut sums = vec![[0.0f64; 3]; cell_count];
            let mut counts = vec![0u32; cell_count];
            // Assign every pixel to the nearest seed (from the 5x5 grid cells around it) and accumulate colours
            for y in 0..h {
                let gr = ((y as f64 / cell_size).trunc() as usize).min(grid_rows - 1);
                // Walk the columns of this row.
                for x in 0..w {
                    let gc = ((x as f64 / cell_size).trunc() as usize).min(grid_cols - 1);
                    let (mut best_dist, mut best_seed) = (f64::MAX, 0usize);
                    // Neighbouring grid cells
                    for r in gr.saturating_sub(2)..=(grid_rows - 1).min(gr + 2) {
                        for c in gc.saturating_sub(2)..=(grid_cols - 1).min(gc + 2) {
                            // Every seed of the cell
                            for &si in &grid[r * grid_cols + c] {
                                let (sx, sy) = seeds[si];
                                let dist =
                                    (x as f64 - sx) * (x as f64 - sx) + (y as f64 - sy) * (y as f64 - sy);
                                // Strictly nearer wins, so the lowest index wins ties
                                if dist < best_dist {
                                    best_dist = dist;
                                    best_seed = si;
                                }
                            }
                        }
                    }
                    let idx = y * w + x;
                    assignment[idx] = best_seed;
                    let c = pixel_at(image, idx);
                    sums[best_seed][0] += c.r;
                    sums[best_seed][1] += c.g;
                    sums[best_seed][2] += c.b;
                    counts[best_seed] += 1;
                }
            }
            let draw_edges = b(v, "draw_edges");
            let edge = col(v, "edge_color");
            let edge_dist = n(v, "edge_thickness").ceil().max(1.0) as usize;
            // Each pixel gets the integer average of its cell (cells without pixels are black), then the optional edges
            generate_image(w, h, |x, y| {
                let idx = y * w + x;
                // Edges: pixels whose right or lower neighbour (within the thickness) belongs to another cell
                if draw_edges {
                    let mine = assignment[idx];
                    let mut is_edge = false;
                    let mut d = 1;
                    // Look ahead along both axes
                    while d <= edge_dist && !is_edge {
                        is_edge = (x + d < w && assignment[idx + d] != mine)
                            || (y + d < h && assignment[idx + d * w] != mine);
                        d += 1;
                    }
                    // Paint the edge colour
                    if is_edge {
                        return edge;
                    }
                }
                let cell = assignment[idx];
                let count = f64::from(counts[cell]);
                // Empty cells average to 0 instead of dividing by zero.
                let avg = |sum: f64| if count > 0.0 { (sum / count).trunc() } else { 0.0 };
                px(
                    avg(sums[cell][0]),
                    avg(sums[cell][1]),
                    avg(sums[cell][2]),
                    pixel_at(image, idx).a,
                )
            })
        },
    )
}

/// A soft watercolor wash border with organic edges that bleed into the picture.
fn watercolor_border() -> Arc<dyn ImageEffect> {
    fx(
        "watercolor_border",
        "Watercolor border",
        "droplets",
        "Adds a soft watercolor wash border with organic, painted edges that bleed into the image.",
        vec![
            inum("border_size", "Border size", 10.0, 300.0, 60.0),
            cparam("wash_color", "Wash color", [185, 160, 130, 255]),
            fslider("edge_roughness", "Edge roughness", 0.0, 100.0, 65.0),
            fslider("bleed_amount", "Bleed amount", 0.0, 100.0, 40.0),
            fslider("opacity", "Opacity", 10.0, 100.0, 90.0),
        ],
        |image, v, _| {
            let border = clamp(n(v, "border_size"), 10.0, 300.0);
            let roughness = clamp(n(v, "edge_roughness"), 0.0, 100.0) / 100.0;
            let bleed = clamp(n(v, "bleed_amount"), 0.0, 100.0) / 100.0;
            let opacity = clamp(n(v, "opacity"), 10.0, 100.0) / 100.0;
            let wash = col(v, "wash_color");
            let bleed_px = (border * bleed * 0.5).trunc();
            let (iw, ih) = (width_of(image) as f64, height_of(image) as f64);
            let new_w = (iw + border * 2.0) as usize;
            let new_h = (ih + border * 2.0) as usize;
            let (wr, wg, wb) = (wash.r / 255.0, wash.g / 255.0, wash.b / 255.0);
            // Every pixel of the bigger canvas
            generate_image(new_w, new_h, |x, y| {
                let (xf, yf) = (x as f64, y as f64);
                let (src_x, src_y) = (xf - border, yf - border);
                // Distance past the inner edges (shrunk by the bleed)
                let max_dist = (border - xf + bleed_px)
                    .max(border - yf + bleed_px)
                    .max(xf - (border + iw - 1.0 - bleed_px))
                    .max(yf - (border + ih - 1.0 - bleed_px));
                let in_source = src_x >= 0.0 && src_x < iw && src_y >= 0.0 && src_y < ih;
                // The untouched picture zone
                if max_dist <= 0.0 {
                    return pixel_at(image, src_y as usize * width_of(image) + src_x as usize);
                }
                let cross = clamp(max_dist / (border + bleed_px), 0.0, 1.0);
                // The wash edge is made organic with noise, and the wash itself has paper-fibre texture
                let wobble = fractal_noise(xf * 0.015, yf * 0.015, 4, 2.0, 0.55, 37) * 2.0 - 1.0;
                let t = clamp(cross + roughness * wobble * 0.35, 0.0, 1.0);
                let paper = fractal_noise(xf * 0.04, yf * 0.04, 3, 2.0, 0.4, 99);
                let wash_alpha = clamp(
                    smooth_step(0.0, 0.7, t) * opacity * (0.85 + paper * 0.3),
                    0.0,
                    1.0,
                );
                // Fully opaque wash, or the wash beside the picture: no picture colour
                // The wash covers pixels outside the source and fully opaque washes.
                if wash_alpha >= 0.999 || !in_source {
                    let shade = paper * 0.12 - 0.06;
                    // A fully opaque wash keeps its alpha branch separate from the partial-wash blend.
                    let alpha = if wash_alpha >= 0.999 {
                        255.0
                    } else {
                        clamp_to_byte(wash_alpha * 255.0)
                    };
                    // Paint the border pixel with the paper-toned wash.
                    return px(
                        (wr + shade) * 255.0,
                        (wg + shade) * 255.0,
                        (wb + shade) * 255.0,
                        alpha,
                    );
                }
                // Wash over the picture pixel
                let shade = paper * 0.1 - 0.05;
                let c = pixel_at(image, src_y as usize * width_of(image) + src_x as usize);
                px(
                    lerp(c.r / 255.0, wr + shade, wash_alpha) * 255.0,
                    lerp(c.g / 255.0, wg + shade, wash_alpha) * 255.0,
                    lerp(c.b / 255.0, wb + shade, wash_alpha) * 255.0,
                    (c.a / 255.0 * (1.0 - wash_alpha) + wash_alpha) * 255.0,
                )
            })
        },
    )
}

/// Kuwahara filter: each pixel takes the mean colour of the least varying of its four quadrants.
fn watercolor_kuwahara() -> Arc<dyn ImageEffect> {
    fx(
        "watercolor_kuwahara",
        "Watercolor / Kuwahara",
        "paintbrush",
        "Applies a Kuwahara filter for a watercolor painting effect.",
        vec![
            islider("radius", "Radius", 2.0, 10.0, 4.0),
            fslider("saturation_boost", "Saturation boost", 0.0, 100.0, 20.0),
            fslider("detail_blend", "Detail blend", 0.0, 100.0, 18.0),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image), height_of(image));
            // Empty picture
            if w == 0 || h == 0 {
                return Ok(image.clone());
            }
            let radius = clamp(n(v, "radius"), 2.0, 10.0) as i64;
            let saturation_boost = clamp(n(v, "saturation_boost"), 0.0, 100.0) / 100.0;
            let detail_blend = clamp(n(v, "detail_blend"), 0.0, 100.0) / 100.0;
            let stride = w + 1;
            // Integral images of the colour channels, the luminance and its square (for fast window sums and variances)
            let mut integral = vec![vec![0.0f64; stride * (h + 1)]; 5];
            // Row y of the integral images
            for y in 1..=h {
                let mut row = [0.0f64; 5];
                // Running row sums added to the previous integral row
                for x in 1..=w {
                    let c = pixel_at(image, (y - 1) * w + (x - 1));
                    let l = (0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b) / 255.0;
                    let values = [c.r, c.g, c.b, l, l * l];
                    // Update the running sums and the integral image of each quantity
                    for (k, plane) in integral.iter_mut().enumerate() {
                        row[k] += values[k];
                        plane[y * stride + x] = plane[(y - 1) * stride + x] + row[k];
                    }
                }
            }
            let rect_sum = |k: usize, x0: usize, y0: usize, x1: usize, y1: usize| {
                integral[k][y1 * stride + x1] - integral[k][y0 * stride + x1] - integral[k][y1 * stride + x0]
                    + integral[k][y0 * stride + x0]
            };
            map_pixels(image, |c, p| {
                let (x, y) = ((p % w) as i64, (p / w) as i64);
                let mut best = [0.0f64; 3];
                let mut best_variance = f64::MAX;
                let quadrants = [
                    [x - radius, y - radius, x + 1, y + 1],
                    [x, y - radius, x + radius + 1, y + 1],
                    [x - radius, y, x + 1, y + radius + 1],
                    [x, y, x + radius + 1, y + radius + 1],
                ];
                // Evaluate each quadrant clipped to the picture
                for [qx0, qy0, qx1, qy1] in quadrants {
                    let left = qx0.clamp(0, w as i64) as usize;
                    let top = qy0.clamp(0, h as i64) as usize;
                    let right = qx1.clamp(0, w as i64) as usize;
                    let bottom = qy1.clamp(0, h as i64) as usize;
                    // Empty after clipping
                    if right <= left || bottom <= top {
                        continue;
                    }
                    let inv = 1.0 / ((right - left) * (bottom - top)) as f64;
                    let mean_l = rect_sum(3, left, top, right, bottom) * inv;
                    let variance = rect_sum(4, left, top, right, bottom) * inv - mean_l * mean_l;
                    // Keep the smoothest quadrant
                    if variance < best_variance {
                        best_variance = variance;
                        best = [
                            rect_sum(0, left, top, right, bottom) * inv,
                            rect_sum(1, left, top, right, bottom) * inv,
                            rect_sum(2, left, top, right, bottom) * inv,
                        ];
                    }
                }
                let mut color = px(
                    clamp_to_byte(best[0]),
                    clamp_to_byte(best[1]),
                    clamp_to_byte(best[2]),
                    c.a,
                );
                // Saturation boost pushes the channels away from their mean
                if saturation_boost > 0.0 {
                    let gray = (color.r + color.g + color.b) / 3.0;
                    let factor = 1.0 + saturation_boost;
                    color = px(
                        clamp_to_byte(gray + (color.r - gray) * factor),
                        clamp_to_byte(gray + (color.g - gray) * factor),
                        clamp_to_byte(gray + (color.b - gray) * factor),
                        color.a,
                    );
                }
                // Detail blend brings some of the original back
                if detail_blend > 0.0 {
                    color = lerp_color(color, c, detail_blend * 0.55);
                }
                color
            })
        },
    )
}

const WET_SEED: i64 = 1855;
const WET_SHADOW: Px = px(20.0, 16.0, 18.0, 255.0);
const WET_HIGHLIGHT: Px = px(220.0, 213.0, 202.0, 255.0);

/// The wet plate collodion look: toned luminance, stains, silvering, scratches and a vignette.
fn wet_plate_collodion() -> Arc<dyn ImageEffect> {
    fx(
        "wet_plate_collodion",
        "Wet plate collodion",
        "film",
        "Simulates the wet plate collodion photographic process with stains and silvering.",
        vec![
            fslider("contrast", "Contrast", 50.0, 200.0, 132.0),
            fslider("plate_stains", "Plate stains", 0.0, 100.0, 34.0),
            fslider("scratches", "Scratches", 0.0, 100.0, 24.0),
            fslider("silvering", "Silvering", 0.0, 100.0, 36.0),
            fslider("vignette", "Vignette", 0.0, 100.0, 58.0),
        ],
        |image, v, _| {
            let contrast = clamp(n(v, "contrast"), 50.0, 200.0) / 100.0;
            let stains = clamp(n(v, "plate_stains"), 0.0, 100.0) / 100.0;
            let scratches = clamp(n(v, "scratches"), 0.0, 100.0) / 100.0;
            let silvering = clamp(n(v, "silvering"), 0.0, 100.0) / 100.0;
            let vignette_amount = clamp(n(v, "vignette"), 0.0, 100.0) / 100.0;
            let (w, h) = (width_of(image), height_of(image));
            let (center_x, center_y) = ((w as f64 - 1.0) * 0.5, (h as f64 - 1.0) * 0.5);
            let max_dist = (center_x * center_x + center_y * center_y).sqrt().max(1.0);
            map_pixels(image, |c, p| {
                let (x, y) = (p % w, p / w);
                let (xf, yf) = (x as f64, y as f64);
                let lum = apply_contrast(luminance01(px(c.r, c.g, c.b, 255.0)), contrast);
                let tone = lerp_color(WET_SHADOW, WET_HIGHLIGHT, lum.powf(0.88));
                // Chemical stains: blotches from low frequency noise plus long streaks
                let chem = fractal_noise(xf * 0.008, yf * 0.008, 5, 2.05, 0.52, WET_SEED);
                let streak = fractal_noise(xf * 0.024, yf * 0.0026, 4, 2.2, 0.48, WET_SEED ^ 337);
                let stain_mask =
                    smooth_step(0.54, 0.92, chem) * stains + (streak - 0.72).max(0.0) * stains * 0.45;
                // Silvering: bright metallic sheen near the edges of the plate
                let edge_distance = x.min(w - 1 - x).min(y).min(h - 1 - y) as f64;
                let edge01 = 1.0 - clamp(edge_distance / (w.min(h) as f64 * 0.16).max(1.0), 0.0, 1.0);
                let silver_mask = silvering * edge01 * lum.max(0.02).powf(0.55);
                let radial = ((xf - center_x).powi(2) + (yf - center_y).powi(2)).sqrt() / max_dist;
                let vignette_mask = clamp01(1.0 - vignette_amount * radial.powf(1.95) * 0.78);
                // Rare light scratches in two directions
                let mut scratch_mask = 0.0;
                // A thin vertical scratch where the first hash is very high
                if hash01((x / 3) as i64, y as i64, WET_SEED ^ 173) > 0.9975 {
                    scratch_mask += scratches * 0.55;
                }
                // A thin horizontal scratch where the second hash is very high
                if hash01(x as i64, (y / 5) as i64, WET_SEED ^ 811) > 0.9984 {
                    scratch_mask += scratches * 0.35;
                }
                let r = lerp(tone.r / 255.0, 0.88, silver_mask * 0.34);
                let g = lerp(tone.g / 255.0, 0.84, silver_mask * 0.3);
                let blue = lerp(tone.b / 255.0, 0.92, silver_mask * 0.38);
                px(
                    clamp01((r - stain_mask * 0.1 + scratch_mask) * vignette_mask) * 255.0,
                    clamp01((g - stain_mask * 0.08 + scratch_mask) * vignette_mask) * 255.0,
                    clamp01((blue - stain_mask * 0.06 + scratch_mask) * vignette_mask) * 255.0,
                    c.a,
                )
            })
        },
    )
}

/// Bright pixels smear a fading copy of their colour along the wind direction.
fn wind_streaks() -> Arc<dyn ImageEffect> {
    fx(
        "wind_streaks",
        "Wind streaks",
        "wind",
        "Adds directional wind streak trails to bright areas.",
        vec![
            islider("length", "Streak length", 5.0, 100.0, 30.0),
            islider("threshold", "Brightness threshold", 100.0, 254.0, 200.0),
            fslider("opacity", "Opacity", 0.0, 100.0, 40.0),
            eparam(
                "direction",
                "Direction",
                "Right",
                &[("Left", "Left"), ("Right", "Right")],
            ),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image) as i64, height_of(image) as i64);
            let length = n(v, "length").max(1.0);
            let threshold = n(v, "threshold");
            let alpha = clamp(n(v, "opacity") / 100.0, 0.0, 1.0);
            // Map the direction option to a +1/-1 step.
            let direction: i64 = if s(v, "direction") == "Right" { 1 } else { -1 };
            let mut out = image.data().to_vec();
            // Every bright pixel smears a fading copy of its colour along the wind direction (over what is already there)
            for y in 0..h {
                for x in 0..w {
                    let o = ((y * w + x) * 4) as usize;
                    let src = &image.data()[o..o + 3];
                    let lum =
                        0.2126 * f64::from(src[0]) + 0.7152 * f64::from(src[1]) + 0.0722 * f64::from(src[2]);
                    // Too dark to streak
                    if lum < threshold {
                        continue;
                    }
                    let streak_alpha = alpha * ((lum - threshold) / (255.0 - threshold));
                    let mut step = 1i64;
                    // The trail, fading out with distance (the byte casts truncate)
                    while step as f64 <= length {
                        let tx = x + step * direction;
                        // Off the picture
                        if tx < 0 || tx >= w {
                            break;
                        }
                        let blend = streak_alpha * (1.0 - step as f64 / length);
                        let t = ((y * w + tx) * 4) as usize;
                        // Blend each colour channel towards the bright pixel (the cast truncates)
                        for (c, &bright) in src.iter().enumerate() {
                            let current = f64::from(out[t + c]);
                            out[t + c] = (current + (f64::from(bright) - current) * blend).trunc() as u8;
                        }
                        step += 1;
                    }
                }
            }
            new_image(w as usize, h as usize, out)
        },
    )
}

/// A woodcut or linocut print: ink where the picture is dark or has edges, paper elsewhere, with a wood grain.
fn woodcut_print() -> Arc<dyn ImageEffect> {
    fx(
        "woodcut_print",
        "Woodcut Print",
        "axe",
        "Simulates a woodcut or linocut print style.",
        vec![
            fslider("threshold", "Threshold", 0.0, 100.0, 50.0),
            fslider("edge_strength", "Edge Strength", 0.0, 100.0, 60.0),
            fslider("grain_amount", "Wood Grain", 0.0, 100.0, 30.0),
            cparam("ink_color", "Ink Color", [15, 10, 5, 255]),
            cparam("paper_color", "Paper Color", [235, 225, 200, 255]),
        ],
        |image, v, _| {
            let (w, h) = (width_of(image), height_of(image));
            let threshold = clamp(n(v, "threshold"), 0.0, 100.0) / 100.0;
            let edge_weight = clamp(n(v, "edge_strength"), 0.0, 100.0) / 100.0;
            let grain_weight = clamp(n(v, "grain_amount"), 0.0, 100.0) / 100.0;
            let ink = col(v, "ink_color");
            let paper = col(v, "paper_color");
            let count = w * h;
            // 1. Luminance with the Rec. 601 weights
            let lum: Vec<f64> = (0..count)
                .map(|i| {
                    let c = pixel_at(image, i);
                    (0.299 * c.r + 0.587 * c.g + 0.114 * c.b) / 255.0
                })
                .collect();
            let at = |x: usize, y: usize| lum[y * w + x];
            // 2. Sobel magnitude on the interior pixels
            let mut edges = vec![0.0f64; count];
            // Border pixels are skipped so the Sobel kernel stays in bounds.
            for y in 1..h.saturating_sub(1) {
                // Same border margin horizontally.
                for x in 1..w.saturating_sub(1) {
                    let gx = -at(x - 1, y - 1) + at(x + 1, y - 1) - 2.0 * at(x - 1, y) + 2.0 * at(x + 1, y)
                        - at(x - 1, y + 1)
                        + at(x + 1, y + 1);
                    let gy = -at(x - 1, y - 1) - 2.0 * at(x, y - 1) - at(x + 1, y - 1)
                        + at(x - 1, y + 1)
                        + 2.0 * at(x, y + 1)
                        + at(x + 1, y + 1);
                    edges[y * w + x] = (gx * gx + gy * gy).sqrt();
                }
            }
            // 3. Wood grain: a slowly varying wave along each row, with a random phase per row (xorshift32 seeded 7919)
            let mut grain = vec![0.0f64; count];
            // Grain is only built when it has a weight
            if grain_weight > 0.001 {
                let mut state = 7919i32;
                let row_phase: Vec<f64> = (0..h)
                    .map(|_| {
                        state = xorshift(state);
                        (f64::from(state & 0x7fff_ffff) / 2_147_483_647.0) * std::f64::consts::PI * 2.0
                    })
                    .collect();
                // Combine a slow and a fine wave
                for (y, phase) in row_phase.iter().enumerate() {
                    for x in 0..w {
                        let (xf, yf) = (x as f64, y as f64);
                        grain[y * w + x] = ((xf * 0.08 + phase).sin() * 0.5 + 0.5) * 0.6
                            + ((xf * 0.3 + yf * 0.15 + phase * 2.0).sin() * 0.5 + 0.5) * 0.4;
                    }
                }
            }
            // 4. Dark areas and edges become ink, light areas paper, with a soft band around the (grain modulated) threshold
            map_pixels(image, |c, i| {
                let local_threshold = threshold + (grain[i] - 0.5) * grain_weight * 0.4;
                let score = lum[i] - edges[i] * edge_weight;
                // Inside ink, inside paper, or in the soft band between
                let is_ink = if score < local_threshold - 0.05 {
                    1.0
                } else if score > local_threshold + 0.05 {
                    0.0
                } else {
                    1.0 - (score - (local_threshold - 0.05)) / 0.1
                };
                let mix = |ink8: f64, paper8: f64| {
                    clamp01((ink8 / 255.0) * is_ink + (paper8 / 255.0) * (1.0 - is_ink)) * 255.0
                };
                px(mix(ink.r, paper.r), mix(ink.g, paper.g), mix(ink.b, paper.b), c.a)
            })
        },
    )
}

/// The side of a frame board.
#[derive(Clone, Copy, PartialEq)]
enum FrameSide {
    Top,
    Bottom,
    Left,
    Right,
}

/// `Math.sign`: zero stays zero (unlike `f64::signum`).
fn sign(value: f64) -> f64 {
    // Positive values map to 1, negative to -1, zero stays zero.
    if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        value
    }
}

/// Original: ComputeGrain — layered noise and waves along the board.
fn frame_grain(along: f64, across: f64, grain_strength: f64, seed: i64) -> f64 {
    // Noise terms at three scales, then waves and ridges along the board
    let coarse = hash01((along * 0.2).trunc() as i64, (across * 0.08).trunc() as i64, seed) * 2.0 - 1.0;
    let medium = hash01(
        (along * 0.55).trunc() as i64,
        (across * 0.16).trunc() as i64,
        seed ^ 0x57,
    ) * 2.0
        - 1.0;
    let fine = hash01(
        (along * 1.3).trunc() as i64,
        (across * 0.42).trunc() as i64,
        seed ^ 0xa1,
    ) * 2.0
        - 1.0;
    let wave1 = (along * 0.075 + coarse * 5.6 + across * 0.028).sin();
    let wave2 = (along * 0.19 - medium * 3.1 + across * 0.012).sin();
    let ridge = sign(wave1) * wave1.abs().powf(1.75);
    (ridge * 0.2 + wave2 * 0.08 + fine * 0.12 + (across * 0.55 + coarse * 2.2).sin() * 0.04) * grain_strength
}

/// Original: ComputeBevelShade — light from the top-left: the outer top/left edges are light, the inner ones dark.
fn bevel_shade(
    side: FrameSide,
    across_ratio: f64,
    outer_distance: f64,
    inner_distance: f64,
    frame_width: f64,
    bevel_strength: f64,
) -> f64 {
    let span = (frame_width * (0.16 + 0.1 * bevel_strength)).max(2.0);
    let outer_mask = 1.0 - smooth_step(0.0, span, outer_distance);
    let inner_mask = 1.0 - smooth_step(0.0, span, inner_distance);
    let body_slope = 0.5 - across_ratio;
    // Each side has its own light direction
    let shade = match side {
        FrameSide::Top => outer_mask * 0.24 - inner_mask * 0.28 + body_slope * 0.12,
        FrameSide::Left => outer_mask * 0.18 - inner_mask * 0.22 + body_slope * 0.1,
        FrameSide::Right => -(outer_mask * 0.2) + inner_mask * 0.08 - body_slope * 0.08,
        FrameSide::Bottom => -(outer_mask * 0.26) + inner_mask * 0.1 - body_slope * 0.12,
    };
    shade * bevel_strength
}

/// Original: ComputeMiterSeamShade — a diagonal dark seam in each corner square.
fn miter_seam(x: f64, y: f64, width: f64, height: f64, frame_width: f64) -> f64 {
    let seam_width = (frame_width * 0.08).max(1.5);
    let seam = |diagonal: f64| (1.0 - smooth_step(0.0, seam_width, diagonal.abs())) * 0.1;
    // Which corner square the pixel is in
    // Top-left corner square
    if x < frame_width && y < frame_width {
        // Seam runs along the corner's diagonal.
        return seam(x + y - (frame_width - 1.0));
    }
    // Top-right corner square
    if x >= width - frame_width && y < frame_width {
        // Mirror x so the diagonal runs the other way.
        return seam(width - 1.0 - x + y - (frame_width - 1.0));
    }
    // Bottom-left corner square
    if x < frame_width && y >= height - frame_width {
        // Mirror y so the diagonal runs the other way.
        return seam(x + (height - 1.0 - y) - (frame_width - 1.0));
    }
    // Bottom-right corner square
    if x >= width - frame_width && y >= height - frame_width {
        // Mirror both axes.
        return seam(width - 1.0 - x + (height - 1.0 - y) - (frame_width - 1.0));
    }
    0.0
}

const WOOD_SEED: i64 = 1649;

/// A procedural wooden frame (four boards with grain, bevel and mitred corners) around the picture.
fn wooden_frame() -> Arc<dyn ImageEffect> {
    fx(
        "wooden_frame",
        "Wooden frame",
        "frame",
        "Adds a procedural wooden frame around the image.",
        vec![
            inum("frame_width", "Frame width", 2.0, 300.0, 48.0),
            fslider("grain_strength", "Grain strength", 0.0, 100.0, 60.0),
            fslider("bevel_strength", "Bevel strength", 0.0, 100.0, 65.0),
            cparam("wood_color", "Wood color", [139, 94, 60, 255]),
        ],
        |image, v, _| {
            let frame_width = clamp(n(v, "frame_width"), 2.0, 300.0);
            let grain_strength = clamp(n(v, "grain_strength"), 0.0, 100.0) / 100.0;
            let bevel = clamp(n(v, "bevel_strength"), 0.0, 100.0) / 100.0;
            let wood = col(v, "wood_color");
            let (iw, ih) = (width_of(image) as f64, height_of(image) as f64);
            let (new_w, new_h) = (iw + frame_width * 2.0, ih + frame_width * 2.0);
            let (nw, nh) = (new_w as usize, new_h as usize);
            let mut data = vec![0u8; nw * nh * 4];
            // Pixels of the four boards
            for y in 0..nh {
                for x in 0..nw {
                    let (xf, yf) = (x as f64, y as f64);
                    let top_band = yf < frame_width;
                    let bottom_band = yf >= frame_width + ih;
                    let left_band = xf < frame_width;
                    let right_band = xf >= frame_width + iw;
                    // The picture area is not part of the frame
                    if !top_band && !bottom_band && !left_band && !right_band {
                        continue;
                    }
                    // Top and bottom boards take precedence over left and right in the corners
                    let (side, along, across, outer, inner, board_seed) = if top_band {
                        (
                            FrameSide::Top,
                            xf,
                            yf,
                            yf,
                            frame_width - 1.0 - yf,
                            WOOD_SEED ^ 0x1c3,
                        )
                    } else if bottom_band {
                        let across = yf - (frame_width + ih);
                        (
                            FrameSide::Bottom,
                            xf,
                            across,
                            new_h - 1.0 - yf,
                            across,
                            WOOD_SEED ^ 0x29b,
                        )
                    } else if left_band {
                        (
                            FrameSide::Left,
                            yf,
                            xf,
                            xf,
                            frame_width - 1.0 - xf,
                            WOOD_SEED ^ 0x35f,
                        )
                    } else {
                        let across = xf - (frame_width + iw);
                        (
                            FrameSide::Right,
                            yf,
                            across,
                            new_w - 1.0 - xf,
                            across,
                            WOOD_SEED ^ 0x41d,
                        )
                    };
                    let across_ratio = across / (frame_width - 1.0).max(1.0);
                    let variation = (hash01(board_seed, frame_width as i64, WOOD_SEED) * 2.0 - 1.0) * 0.06;
                    let grain = frame_grain(along, across, grain_strength, board_seed);
                    let shade = variation + bevel_shade(side, across_ratio, outer, inner, frame_width, bevel)
                        - miter_seam(xf, yf, new_w, new_h, frame_width);
                    put_pixel(
                        &mut data,
                        y * nw + x,
                        px(
                            wood.r * (1.0 + grain + shade + 0.03),
                            wood.g * (1.0 + grain * 0.82 + shade),
                            wood.b * (1.0 + grain * 0.48 + shade - 0.03),
                            255.0,
                        ),
                    );
                }
            }
            composite_at(&mut data, nw, nh, image, frame_width as i64, frame_width as i64);
            new_image(nw, nh, data)
        },
    )
}

/// An X-ray look: dense (dark) areas and edges glow blue-white.
fn x_ray_scan() -> Arc<dyn ImageEffect> {
    fx(
        "x_ray_scan",
        "X-ray scan",
        "scan_eye",
        "Simulates an X-ray scan with edge detection and glow effects.",
        vec![
            fslider("contrast", "Contrast", 0.0, 100.0, 70.0),
            fslider("glow", "Glow", 0.0, 100.0, 60.0),
            fslider("edge_boost", "Edge boost", 0.0, 100.0, 68.0),
            fslider("scanlines", "Scanlines", 0.0, 100.0, 40.0),
            fslider("noise", "Noise", 0.0, 100.0, 14.0),
        ],
        |image, v, _| {
            let contrast = clamp(n(v, "contrast"), 0.0, 100.0) / 100.0;
            let glow = clamp(n(v, "glow"), 0.0, 100.0) / 100.0;
            let edge_boost = clamp(n(v, "edge_boost"), 0.0, 100.0) / 100.0;
            let scanlines = clamp(n(v, "scanlines"), 0.0, 100.0) / 100.0;
            let noise = clamp(n(v, "noise"), 0.0, 100.0) / 100.0;
            let (w, h) = (width_of(image), height_of(image));
            map_pixels(image, |c, p| {
                let (x, y) = (p % w, p / w);
                let lum = lum01_at(image, x, y);
                // Edge strength from the luminance differences of the direct neighbours
                let dx =
                    (lum01_at(image, (x + 1).min(w - 1), y) - lum01_at(image, x.saturating_sub(1), y)).abs();
                let dy =
                    (lum01_at(image, x, (y + 1).min(h - 1)) - lum01_at(image, x, y.saturating_sub(1))).abs();
                let edge = clamp01((dx + dy) * (0.85 + edge_boost * 1.45));
                // Dense (dark) areas and edges glow blue-white
                let density = clamp01(1.0 - lum).powf(1.85 - contrast * 1.25);
                let energy = clamp01(density * 0.48 + edge * 0.92);
                let glow_mask = clamp01(edge * (0.25 + glow * 0.95) + energy * glow * 0.18);
                let scan = 1.0 - scanlines * 0.16 * (0.5 + 0.5 * (y as f64 * std::f64::consts::PI).sin());
                let grain = (hash01(x as i64, y as i64, 8849) * 2.0 - 1.0) * noise * 0.08;
                px(
                    clamp01((energy * 0.14 + glow_mask * 0.08 + grain * 0.3) * scan) * 255.0,
                    clamp01((energy * 0.72 + glow_mask * 0.16 + grain * 0.4) * scan) * 255.0,
                    clamp01((energy + glow_mask * 0.26 + grain * 0.48) * scan) * 255.0,
                    c.a,
                )
            })
        },
    )
}

/// A radial zoom blur emanating from a centre point.
fn zoom_blur() -> Arc<dyn ImageEffect> {
    fx(
        "zoom_blur",
        "Zoom blur",
        "zoom_in",
        "Applies a radial zoom blur emanating from a center point.",
        vec![
            fslider("strength", "Strength", 0.0, 100.0, 35.0),
            islider("samples", "Samples", 4.0, 64.0, 24.0),
            fslider("center_x", "Center X", 0.0, 100.0, 50.0),
            fslider("center_y", "Center Y", 0.0, 100.0, 50.0),
        ],
        |image, v, _| {
            let strength = clamp(n(v, "strength"), 0.0, 100.0) / 100.0;
            let sample_count = clamp(n(v, "samples"), 4.0, 64.0) as usize;
            // No zoom: the picture is returned as it is
            if strength <= 0.0001 {
                return Ok(image.clone());
            }
            let (w, h) = (width_of(image), height_of(image));
            let cx = (clamp(n(v, "center_x"), 0.0, 100.0) / 100.0) * (w as f64 - 1.0);
            let cy = (clamp(n(v, "center_y"), 0.0, 100.0) / 100.0) * (h as f64 - 1.0);
            // One sample is not a spread, so use a single full-weight step.
            let inv_samples = if sample_count <= 1 {
                1.0
            } else {
                1.0 / (sample_count as f64 - 1.0)
            };
            // Sample i reads from a point pulled towards the centre by up to `strength`, and weighs less the further it is
            let factors: Vec<f64> = (0..sample_count)
                .map(|i| 1.0 - i as f64 * inv_samples * strength)
                .collect();
            let weights: Vec<f64> = (0..sample_count)
                .map(|i| 1.0 - i as f64 * inv_samples * 0.6)
                .collect();
            generate_image(w, h, |x, y| {
                let dx = x as f64 - cx;
                let dy = y as f64 - cy;
                let (mut sr, mut sg, mut sb, mut sa, mut sw) = (0.0, 0.0, 0.0, 0.0, 0.0);
                // Weighted average along the line to the centre
                for (factor, weight) in factors.iter().zip(&weights) {
                    let sample = bilinear_sample(image, cx + dx * factor, cy + dy * factor);
                    sr += sample.r * weight;
                    sg += sample.g * weight;
                    sb += sample.b * weight;
                    sa += sample.a * weight;
                    sw += weight;
                }
                let inv = 1.0 / sw.max(0.0001);
                px(sr * inv, sg * inv, sb * inv, sa * inv)
            })
        },
    )
}
