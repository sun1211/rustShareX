//! Drawing effects that place other pictures: background image, image overlay and particles.
//!
//! Original: `ImageEffects/Drawings/{DrawBackgroundImage, DrawImage, DrawParticles}Effect.cs`. Ported from:
//! `$TS drawings/image-effects.ts`. The pictures come through the context's asset reader, so the effects do no file I/O.

use super::common::{
    IntRect, Placement, apply_aspect_ratio, bounds_of, contains_rect, enum_of, get_position, inflate_rect,
    intersects_rect, placement_param, rotate_flip, sampling_for,
};
use super::{define, draw_on_surface, fade_filter, rotate_about};
use crate::adjustments::pixels::{clamp, fround};
use crate::filters::common::{Rand, rect};
use crate::filters::dsl::{bparam, inum, islider};
use crate::helpers::{bool_of, num, str_of};
use crate::{EffectContext, ImageEffect, file_path_param};
use std::collections::HashMap;
use std::sync::Arc;
use sx_color::round_half_even;
use sx_raster::{BlendMode, Image, Paint, RgbaImage, Sampling, Shader, TileMode};

/// The three image effects in the order of `$TS`.
pub(super) fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![draw_background_image(), draw_image(), draw_particles()]
}

/// The picture of a stored path; `None` when there is no reader, no path or no readable picture.
fn read_asset(context: &EffectContext, path: &str) -> Option<RgbaImage> {
    let path = path.trim();
    // Empty path: nothing to load
    if path.is_empty() {
        return None;
    }
    let loaded = context.assets.as_ref()?.read_image(path)?;
    // A picture without pixels is as good as none
    if loaded.width() == 0 || loaded.height() == 0 {
        return None;
    }
    Some(loaded)
}

/// Original: DrawBackgroundImage — a picture behind the source, scaled to cover or tiled.
fn draw_background_image() -> Arc<dyn ImageEffect> {
    define(
        "draw_background_image",
        "Background image",
        "image",
        "Draws a background image behind the source image.",
        vec![
            file_path_param("image_file_path", "Image file path", "", None, None),
            bparam("center", "Center", true),
            bparam("tile", "Tile", false),
        ],
        |image, values, context| {
            // No readable background image: unchanged
            let Some(background) = read_asset(context, &str_of(values, "image_file_path")) else {
                return Ok(image.clone());
            };
            let center = bool_of(values, "center");
            let tile = bool_of(values, "tile");
            let (width, height) = (i64::from(image.width()), i64::from(image.height()));
            let (bw, bh) = (i64::from(background.width()), i64::from(background.height()));
            draw_on_surface(image, false, |surface, source| {
                let picture = Image::from_rgba(&background)?;
                // Tiled: the picture repeats from the origin (or from the centred offset)
                if tile {
                    // Integer division truncates toward zero and % keeps the sign of the dividend, like C#
                    let tile_x = if center { ((width - bw) / 2) % bw } else { 0 } as f64;
                    let tile_y = if center { ((height - bh) / 2) % bh } else { 0 } as f64;
                    let paint = Paint {
                        shader: Some(Shader::image(&picture, TileMode::Repeat, Sampling::CatmullRom)?),
                        ..Paint::default()
                    };
                    surface.save();
                    surface.translate(tile_x, tile_y)?;
                    surface.draw_rect(rect(-tile_x, -tile_y, width as f64, height as f64), &paint)?;
                    surface.restore();
                } else {
                    // Scaled to cover the canvas, keeping the ratio, centred when asked
                    let aspect = fround(bw as f64 / bh as f64);
                    let mut draw_width = width;
                    let mut draw_height = (draw_width as f64 / aspect).trunc() as i64;
                    // Too short: scale by the height instead
                    if draw_height < height {
                        draw_height = height;
                        draw_width = (draw_height as f64 * aspect).trunc() as i64;
                    }
                    // Centred pictures are offset by half the free room
                    let x = if center { (width - draw_width) / 2 } else { 0 };
                    // Same on the vertical axis
                    let y = if center { (height - draw_height) / 2 } else { 0 };
                    surface.draw_image_rect(
                        &picture,
                        rect(0.0, 0.0, bw as f64, bh as f64),
                        rect(x as f64, y as f64, draw_width as f64, draw_height as f64),
                        Sampling::CatmullRom,
                        Some(&Paint::default()),
                    )?;
                }
                // The source goes over the background
                surface.draw_image(source, 0.0, 0.0, None)?;
                Ok(())
            })
        },
    )
}

/// Original: DrawImage — an overlay picture with size, rotation, tiling, opacity and auto-hide.
fn draw_image() -> Arc<dyn ImageEffect> {
    define(
        "draw_image",
        "Image",
        "image_plus",
        "Draws an image overlay on the source image.",
        vec![
            file_path_param("image_location", "Image location", "", None, None),
            placement_param("TopLeft"),
            inum("offset_x", "Offset X", -10000.0, 10000.0, 0.0),
            inum("offset_y", "Offset Y", -10000.0, 10000.0, 0.0),
            enum_of(
                "size_mode",
                "Size mode",
                "DontResize",
                &[
                    ("Don't resize", "DontResize"),
                    ("Absolute size", "AbsoluteSize"),
                    ("Percentage of watermark", "PercentageOfWatermark"),
                    ("Percentage of canvas", "PercentageOfCanvas"),
                ],
            ),
            inum("size_width", "Size width", -1.0, 10000.0, 0.0),
            inum("size_height", "Size height", -1.0, 10000.0, 0.0),
            enum_of(
                "rotate_flip",
                "Rotate / flip",
                "None",
                &[
                    ("None", "None"),
                    ("Rotate 90", "Rotate90"),
                    ("Rotate 180", "Rotate180"),
                    ("Rotate 270", "Rotate270"),
                    ("Flip X", "FlipX"),
                    ("Rotate 90 Flip X", "Rotate90FlipX"),
                    ("Flip Y", "FlipY"),
                    ("Rotate 90 Flip Y", "Rotate90FlipY"),
                ],
            ),
            bparam("tile", "Tile", false),
            bparam("auto_hide", "Auto hide", false),
            enum_of(
                "interpolation_mode",
                "Interpolation mode",
                "HighQualityBicubic",
                &[
                    ("High quality bicubic", "HighQualityBicubic"),
                    ("Bicubic", "Bicubic"),
                    ("High quality bilinear", "HighQualityBilinear"),
                    ("Bilinear", "Bilinear"),
                    ("Nearest neighbor", "NearestNeighbor"),
                ],
            ),
            enum_of(
                "compositing_mode",
                "Compositing mode",
                "SourceOver",
                &[("Source over", "SourceOver"), ("Source copy", "SourceCopy")],
            ),
            islider("opacity", "Opacity", 0.0, 100.0, 100.0),
        ],
        |image, values, context| {
            let opacity = clamp(num(values, "opacity"), 0.0, 100.0);
            let size_mode = str_of(values, "size_mode");
            let size_width = num(values, "size_width") as i64;
            let size_height = num(values, "size_height") as i64;
            // Invisible, or a resize mode without any size
            if opacity < 1.0 || (size_mode != "DontResize" && size_width <= 0 && size_height <= 0) {
                return Ok(image.clone());
            }
            // No readable overlay picture: unchanged
            let Some(loaded) = read_asset(context, &str_of(values, "image_location")) else {
                return Ok(image.clone());
            };
            let watermark = rotate_flip(&loaded, &str_of(values, "rotate_flip"))?;
            let (iw, ih) = (i64::from(image.width()), i64::from(image.height()));
            let (ww, wh) = (i64::from(watermark.width()), i64::from(watermark.height()));
            // Percentages are rounded half to even, like MathF.Round of a single
            let percent =
                |value: i64, of: i64| round_half_even(fround(value as f64 / 100.0) * of as f64) as i64;
            // 1. Target size per mode
            let (target_w, target_h) = match size_mode.as_str() {
                "AbsoluteSize" => apply_aspect_ratio(
                    // -1 keeps the picture's own width
                    if size_width == -1 { iw } else { size_width },
                    // -1 keeps the picture's own height
                    if size_height == -1 { ih } else { size_height },
                    ww,
                    wh,
                ),
                "PercentageOfWatermark" => {
                    apply_aspect_ratio(percent(size_width, ww), percent(size_height, wh), ww, wh)
                }
                "PercentageOfCanvas" => {
                    apply_aspect_ratio(percent(size_width, iw), percent(size_height, ih), ww, wh)
                }
                _ => (ww, wh),
            };
            // A degenerate size draws nothing
            if target_w <= 0 || target_h <= 0 {
                return Ok(image.clone());
            }
            // 2. Position, and the auto-hide rule
            let (left, top) = get_position(
                Placement::from_name(&str_of(values, "placement")),
                num(values, "offset_x") as i64,
                num(values, "offset_y") as i64,
                iw,
                ih,
                target_w,
                target_h,
            );
            let target = IntRect {
                left,
                top,
                right: left + target_w,
                bottom: top + target_h,
            };
            // Auto hide: skip when the picture would stick out of the canvas
            if bool_of(values, "auto_hide") && !contains_rect(bounds_of(image), target) {
                return Ok(image.clone());
            }
            let sampling = sampling_for(&str_of(values, "interpolation_mode"));
            // SourceCopy replaces the pixels; the other mode blends over
            let blend_mode = if str_of(values, "compositing_mode") == "SourceCopy" {
                BlendMode::Src
            } else {
                BlendMode::SrcOver
            };
            draw_on_surface(image, true, |surface, _| {
                let picture = Image::from_rgba(&watermark)?;
                // Opacity below 100 % modulates with white at that alpha
                let color_filter = if opacity < 100.0 {
                    Some(fade_filter(round_half_even(255.0 * (opacity / 100.0)))?)
                } else {
                    None
                };
                // Tiled: repeat the picture inside the rectangle
                if bool_of(values, "tile") {
                    let paint = Paint {
                        blend_mode,
                        shader: Some(Shader::image(&picture, TileMode::Repeat, sampling)?),
                        color_filter,
                        ..Paint::default()
                    };
                    surface.save();
                    surface.translate(left as f64, top as f64)?;
                    surface.draw_rect(rect(0.0, 0.0, target_w as f64, target_h as f64), &paint)?;
                    surface.restore();
                } else {
                    let paint = Paint {
                        blend_mode,
                        color_filter,
                        ..Paint::default()
                    };
                    surface.draw_image_rect(
                        &picture,
                        rect(0.0, 0.0, ww as f64, wh as f64),
                        rect(left as f64, top as f64, target_w as f64, target_h as f64),
                        sampling,
                        Some(&paint),
                    )?;
                }
                Ok(())
            })
        },
    )
}

/// A random integer between two limits in either order; one value when they are equal (no number is drawn then).
fn next_between(random: &Rand, min: i64, max: i64) -> i64 {
    // Equal limits need no randomness
    if min == max {
        return min;
    }
    random.next_int(min.min(max), min.max(max))
}

/// Original: DrawParticles — pictures of a folder at random places, sizes, angles and opacities.
fn draw_particles() -> Arc<dyn ImageEffect> {
    define(
        "draw_particles",
        "Particles",
        "sparkles",
        "Draws particle images on the source image.",
        vec![
            file_path_param("image_folder", "Image folder", "", None, None),
            inum("image_count", "Image count", 1.0, 1000.0, 1.0),
            bparam("background", "Background", false),
            bparam("random_size", "Random size", false),
            inum("random_size_min", "Random size min", 1.0, 10000.0, 64.0),
            inum("random_size_max", "Random size max", 1.0, 10000.0, 128.0),
            bparam("random_angle", "Random angle", false),
            inum("random_angle_min", "Random angle min", 0.0, 360.0, 0.0),
            inum("random_angle_max", "Random angle max", 0.0, 360.0, 360.0),
            bparam("random_opacity", "Random opacity", false),
            inum("random_opacity_min", "Random opacity min", 0.0, 100.0, 0.0),
            inum("random_opacity_max", "Random opacity max", 0.0, 100.0, 100.0),
            bparam("no_overlap", "No overlap", false),
            inum("no_overlap_offset", "No overlap offset", 0.0, 1000.0, 0.0),
            bparam("edge_overlap", "Edge overlap", false),
        ],
        |image, values, context| {
            let folder = str_of(values, "image_folder");
            let folder = folder.trim();
            // No folder, no reader or no images in it: unchanged
            let files = match (&context.assets, folder.is_empty()) {
                (Some(assets), false) => assets.list_image_files(folder),
                _ => Vec::new(),
            };
            // No picture to scatter
            if files.is_empty() {
                // The image stays as it is
                return Ok(image.clone());
            }
            let random = Rand::new(context);
            let count = clamp(num(values, "image_count"), 1.0, 1000.0) as i64;
            let background = bool_of(values, "background");
            // Read each distinct file once, picking a random file for each particle
            let mut cache: HashMap<String, Option<RgbaImage>> = HashMap::new();
            let mut picks: Vec<Option<RgbaImage>> = Vec::new();
            // One pick per particle
            for _ in 0..count {
                let file = files[random.next_int(0, files.len() as i64) as usize].clone();
                let picture = cache
                    .entry(file.clone())
                    .or_insert_with(|| read_asset(context, &file))
                    .clone();
                picks.push(picture);
            }
            let (iw, ih) = (i64::from(image.width()), i64::from(image.height()));
            let mut placed: Vec<IntRect> = Vec::new();
            draw_on_surface(image, !background, |surface, source| {
                // One particle per pick
                for particle in picks.iter().flatten() {
                    let (pw, ph) = (i64::from(particle.width()), i64::from(particle.height()));
                    // 1. Size: the picture's own, or a random edge length for the longer side
                    let (mut width, mut height) = (pw, ph);
                    // A random size replaces the particle's own size
                    if bool_of(values, "random_size") {
                        let edge = next_between(
                            &random,
                            num(values, "random_size_min") as i64,
                            num(values, "random_size_max") as i64,
                        );
                        (width, height) = (edge, edge);
                        // Keep the aspect ratio: the shorter side shrinks
                        if pw > ph {
                            height = round_half_even(edge as f64 * (ph as f64 / pw as f64)) as i64;
                        } else if pw < ph {
                            width = round_half_even(edge as f64 * (pw as f64 / ph as f64)) as i64;
                        }
                    }
                    // Degenerate sizes are skipped
                    if width < 1 || height < 1 {
                        continue;
                    }
                    // 2. Position, retried up to 1000 times while it overlaps earlier particles
                    let edge_overlap = bool_of(values, "edge_overlap");
                    // Edge overlap lets a particle start left of the picture
                    let min_x = if edge_overlap { -width + 1 } else { 0 };
                    // And above it
                    let min_y = if edge_overlap { -height + 1 } else { 0 };
                    let max_x = iw - if edge_overlap { 0 } else { width } - 1;
                    let max_y = ih - if edge_overlap { 0 } else { height } - 1;
                    let no_overlap = bool_of(values, "no_overlap");
                    let margin = num(values, "no_overlap_offset") as i64;
                    let mut attempts = 0;
                    let mut found: Option<IntRect> = None;
                    // Retry until the particle no longer overlaps (when overlap is not allowed)
                    loop {
                        attempts += 1;
                        // Give up on this particle after 1000 tries
                        if attempts > 1000 {
                            break;
                        }
                        let x = next_between(&random, min_x.min(max_x), min_x.max(max_x));
                        let y = next_between(&random, min_y.min(max_y), min_y.max(max_y));
                        let candidate = IntRect {
                            left: x,
                            top: y,
                            right: x + width,
                            bottom: y + height,
                        };
                        // Overlap is allowed, or nothing placed so far touches the candidate
                        if !no_overlap
                            || !placed
                                .iter()
                                .any(|other| intersects_rect(*other, inflate_rect(candidate, margin)))
                        {
                            found = Some(candidate);
                            break;
                        }
                    }
                    // Too many failed attempts: this particle is dropped
                    let Some(spot) = found else { continue };
                    placed.push(spot);
                    // 3. Opacity and rotation, then draw
                    let alpha = if bool_of(values, "random_opacity") {
                        let percent = next_between(
                            &random,
                            num(values, "random_opacity_min") as i64,
                            num(values, "random_opacity_max") as i64,
                        );
                        round_half_even(clamp(percent as f64, 0.0, 100.0) / 100.0 * 255.0)
                    } else {
                        255.0
                    };
                    surface.save();
                    // Optional rotation around the particle's centre
                    if bool_of(values, "random_angle") {
                        let degrees = next_between(
                            &random,
                            num(values, "random_angle_min") as i64,
                            num(values, "random_angle_max") as i64,
                        );
                        let (cx, cy) = (
                            spot.left as f64 + (spot.right - spot.left) as f64 / 2.0,
                            spot.top as f64 + (spot.bottom - spot.top) as f64 / 2.0,
                        );
                        rotate_about(surface, degrees as f64, cx, cy)?;
                    }
                    let paint = Paint {
                        // Only translucent particles need the fade
                        color_filter: if alpha < 255.0 {
                            Some(fade_filter(alpha)?)
                        } else {
                            None
                        },
                        ..Paint::default()
                    };
                    let picture = Image::from_rgba(particle)?;
                    surface.draw_image_rect(
                        &picture,
                        rect(0.0, 0.0, pw as f64, ph as f64),
                        rect(
                            spot.left as f64,
                            spot.top as f64,
                            (spot.right - spot.left) as f64,
                            (spot.bottom - spot.top) as f64,
                        ),
                        Sampling::CatmullRom,
                        Some(&paint),
                    )?;
                    surface.restore();
                }
                // Background mode: the picture covers the particles
                if background {
                    surface.draw_image(source, 0.0, 0.0, None)?;
                }
                Ok(())
            })
        },
    )
}
