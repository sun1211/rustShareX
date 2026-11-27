//! Filter batch 2, part C: EtchedGlass, FilmGrain, FrostedGlassIceEdges, FrostedGlass, GaussianBlur, GhostTrail, GlitchShift,
//! Halation, Halftone.
//!
//! Original: `ImageEffects/Filters/{EtchedGlass, FilmGrain, FrostedGlassIceEdges, FrostedGlass, GaussianBlur, GhostTrail,
//! GlitchShift, Halation, Halftone}ImageEffect.cs`. Ported from: `$TS .../image-effects/filters/pixel-filters-e.ts`.

use super::super::common::*;
use super::super::dsl::*;
use crate::effect::ImageEffect;
use std::sync::Arc;
use sx_raster::RgbaImage;

/// The effects of this part, in catalog order.
pub fn effects() -> Vec<Arc<dyn ImageEffect>> {
    vec![
        etched_glass(),
        film_grain(),
        frosted_glass_ice_edges(),
        frosted_glass(),
        gaussian_blur(),
        ghost_trail(),
        glitch_shift(),
        halation(),
        halftone(),
    ]
}

/// Luminance of the pixel at `index` on the 0..255 scale (alpha ignored).
fn lum_at(image: &RgbaImage, index: usize) -> f64 {
    let c = pixel_at(image, index);
    luminance(px(c.r, c.g, c.b, 255.0))
}

fn etched_glass() -> Arc<dyn ImageEffect> {
    fx(
        "etched_glass",
        "Etched glass",
        "glass_water",
        "Simulates an etched glass surface with frost, engraving, and refraction effects.",
        vec![
            fslider("frost", "Frost", 0.0, 100.0, 48.0),
            fslider("engrave", "Engrave", 0.0, 100.0, 68.0),
            fslider("refraction", "Refraction", 0.0, 100.0, 18.0),
            fslider("highlight", "Highlight", 0.0, 100.0, 42.0),
            fslider("background_fade", "Background fade", 0.0, 100.0, 38.0),
        ],
        |image, v, _| {
            let pct = |key: &str| clamp(n(v, key), 0.0, 100.0) / 100.0;
            let (frost, engrave, refraction, highlight, background_fade) = (
                pct("frost"),
                pct("engrave"),
                pct("refraction"),
                pct("highlight"),
                pct("background_fade"),
            );
            let (width, height) = (width_of(image), height_of(image));
            let refraction_px = 0.6 + refraction * 5.4;
            generate_image(width, height, |x, y| {
                let (xi, yi) = (x as i64, y as i64);
                let src = pixel_at(image, y * width + x);
                // Refraction: the pixel is read from a position moved by blocky (3x3 px) noise
                let noise_x = (hash01(xi / 3, yi / 3, 2011) * 2.0 - 1.0) * refraction_px;
                let noise_y = (hash01(xi / 3, yi / 3, 3001) * 2.0 - 1.0) * refraction_px;
                let refracted = bilinear_sample(image, x as f64 + noise_x, y as f64 + noise_y);
                // Cheap blur: the average of the pixel and its four neighbours two pixels away
                let left = x.saturating_sub(2);
                let right = (width - 1).min(x + 2);
                let top = y.saturating_sub(2);
                let bottom = (height - 1).min(y + 2);
                let taps = [
                    y * width + x,
                    y * width + left,
                    y * width + right,
                    top * width + x,
                    bottom * width + x,
                ];
                let average = |channel: fn(Px) -> f64| {
                    clamp_to_byte(taps.iter().map(|t| channel(pixel_at(image, *t))).sum::<f64>() / 5.0)
                };
                let blurred = [average(|c| c.r), average(|c| c.g), average(|c| c.b)];
                let lum = luminance(refracted) / 255.0;
                // Edge strength from the luminance differences of the direct neighbours
                let l1 = x.saturating_sub(1);
                let r1 = (width - 1).min(x + 1);
                let t1 = y.saturating_sub(1);
                let b1 = (height - 1).min(y + 1);
                let edge = clamp01(
                    ((lum_at(image, y * width + r1) / 255.0 - lum_at(image, y * width + l1) / 255.0).abs()
                        + (lum_at(image, b1 * width + x) / 255.0 - lum_at(image, t1 * width + x) / 255.0)
                            .abs())
                        * 1.25,
                );
                let base_r = lerp(src.r / 255.0, blurred[0] / 255.0, background_fade * 0.72);
                let base_g = lerp(src.g / 255.0, blurred[1] / 255.0, background_fade * 0.72);
                let base_b = lerp(src.b / 255.0, blurred[2] / 255.0, background_fade * 0.72);
                // Frost pulls the colours towards a bright gray of the refracted luminance
                let gray = lum * 0.88 + 0.07;
                let mut glass_r = lerp(base_r, gray + 0.07, frost * 0.58);
                let mut glass_g = lerp(base_g, gray + 0.08, frost * 0.6);
                let mut glass_b = lerp(base_b, gray + 0.1, frost * 0.64);
                // Engraved edges darken, then catch a little light
                let engraving = edge * engrave;
                glass_r *= 1.0 - engraving * 0.36;
                glass_g *= 1.0 - engraving * 0.38;
                glass_b *= 1.0 - engraving * 0.4;
                let spec = edge * highlight;
                glass_r = lerp(glass_r, 1.0, spec * 0.16);
                glass_g = lerp(glass_g, 1.0, spec * 0.18);
                glass_b = lerp(glass_b, 1.0, spec * 0.22);
                px(
                    clamp_to_byte(glass_r * 255.0),
                    clamp_to_byte(glass_g * 255.0),
                    clamp_to_byte(glass_b * 255.0),
                    src.a,
                )
            })
        },
    )
}

fn film_grain() -> Arc<dyn ImageEffect> {
    fx(
        "film_grain",
        "Film grain",
        "film",
        "Adds organic film-like grain texture.",
        vec![
            islider("amount", "Amount", 1.0, 100.0, 30.0),
            bparam("monochrome", "Monochrome", true),
        ],
        |image, v, _| {
            // The original seeds System.Random with 42, so the grain is the same on every run
            let mut random = DotNetRandom::new(42);
            let range = (n(v, "amount") * 2.55).trunc() as i64;
            let monochrome = b(v, "monochrome");
            // Every pixel gets one noise value (monochrome) or one per channel
            map_pixels(image, |c, _| {
                // Monochrome grain shares one value across the channels
                let shared = if monochrome {
                    random.next_range(-range, range + 1)
                } else {
                    0
                };
                let mut channel = |value: f64| {
                    // The shared value, or a fresh one for this channel
                    let noise = if monochrome {
                        shared
                    } else {
                        random.next_range(-range, range + 1)
                    };
                    // Channels are clamped to 0..255 after the noise is added
                    clamp(value + noise as f64, 0.0, 255.0)
                };
                let r = channel(c.r);
                let g = channel(c.g);
                let b = channel(c.b);
                px(r, g, b, c.a)
            })
        },
    )
}

fn frosted_glass_ice_edges() -> Arc<dyn ImageEffect> {
    const SEED: i64 = 1337;
    fx(
        "frosted_glass_ice_edges",
        "Frosted glass + ice edges",
        "snowflake",
        "Combines frosted glass distortion with icy edge highlights and cool tinting.",
        vec![
            fslider("distortion", "Distortion", 0.0, 30.0, 10.0),
            fslider("blur", "Blur", 0.0, 100.0, 35.0),
            islider("edge_threshold", "Edge threshold", 1.0, 120.0, 28.0),
            fslider("ice_strength", "Ice strength", 0.0, 100.0, 75.0),
            fslider("tint", "Tint", 0.0, 100.0, 35.0),
        ],
        |image, v, _| {
            let distortion = clamp(n(v, "distortion"), 0.0, 30.0);
            let blur_mix = clamp(n(v, "blur"), 0.0, 100.0) / 100.0;
            let edge_threshold = clamp(n(v, "edge_threshold"), 1.0, 120.0);
            let ice_strength = clamp(n(v, "ice_strength"), 0.0, 100.0) / 100.0;
            let tint = clamp(n(v, "tint"), 0.0, 100.0) / 100.0;
            let (width, height) = (width_of(image), height_of(image));
            let (right, bottom) = (width - 1, height - 1);
            generate_image(width, height, |x, y| {
                let (xi, yi) = (x as i64, y as i64);
                let (xf, yf) = (x as f64, y as f64);
                // Distortion: blocky (9x9 px) noise plus fine per-pixel noise moves the sample position
                let coarse_x = hash01(xi / 9, yi / 9, SEED) * 2.0 - 1.0;
                let coarse_y = hash01(xi / 9, yi / 9, SEED ^ 977) * 2.0 - 1.0;
                let fine = hash01(xi, yi, SEED ^ 4099) * 2.0 - 1.0;
                let sample_x = xf + (coarse_x * 0.75 + fine * 0.25) * distortion;
                let sample_y = yf + (coarse_y * 0.75 - fine * 0.25) * distortion;
                let sample = bilinear_sample(image, sample_x, sample_y);
                let (mut r, mut g, mut b, mut a) = (sample.r, sample.g, sample.b, sample.a);
                // Blur: mix with the average of four samples one pixel away from the distorted position
                if blur_mix > 0.001 {
                    let s1 = bilinear_sample(image, sample_x - 1.0, sample_y);
                    let s2 = bilinear_sample(image, sample_x + 1.0, sample_y);
                    let s3 = bilinear_sample(image, sample_x, sample_y - 1.0);
                    let s4 = bilinear_sample(image, sample_x, sample_y + 1.0);
                    r = lerp(r, (s1.r + s2.r + s3.r + s4.r) * 0.25, blur_mix * 0.85);
                    g = lerp(g, (s1.g + s2.g + s3.g + s4.g) * 0.25, blur_mix * 0.85);
                    b = lerp(b, (s1.b + s2.b + s3.b + s4.b) * 0.25, blur_mix * 0.85);
                    a = lerp(a, (s1.a + s2.a + s3.a + s4.a) * 0.25, blur_mix * 0.6);
                }
                let y_up = y.saturating_sub(1);
                let y_down = bottom.min(y + 1);
                let x_left = x.saturating_sub(1);
                let x_right = right.min(x + 1);
                // Edge metric from the luminance gradient of the undistorted picture, normalized by the threshold
                let grad_x = (lum_at(image, y * width + x_right) / 255.0
                    - lum_at(image, y * width + x_left) / 255.0)
                    .abs();
                let grad_y = (lum_at(image, y_down * width + x) / 255.0
                    - lum_at(image, y_up * width + x) / 255.0)
                    .abs();
                let edge =
                    clamp01(((grad_x + grad_y) * 255.0 - edge_threshold) / (255.0 - edge_threshold).max(1.0))
                        * ice_strength;
                // Cool tint, stronger on edges
                let cool_mix = tint * 0.45 + edge * 0.55;
                r = lerp(r, r * 0.82 + 16.0, cool_mix);
                g = lerp(g, g * 0.95 + 24.0, cool_mix);
                b = lerp(b, b * 1.08 + 56.0, cool_mix);
                // Edges glow icy, with rare strong sparkles (the hash to the 18th power is mostly near zero)
                if edge > 0.001 {
                    let spec = hash01(xi, yi, SEED ^ 12345).powf(18.0) * edge;
                    let ice_glow = edge * (0.55 + spec * 0.8);
                    r += 120.0 * ice_glow;
                    g += 142.0 * ice_glow;
                    b += 175.0 * ice_glow;
                }
                px(
                    clamp_to_byte(r),
                    clamp_to_byte(g),
                    clamp_to_byte(b),
                    clamp_to_byte(a),
                )
            })
        },
    )
}

fn frosted_glass() -> Arc<dyn ImageEffect> {
    fx(
        "frosted_glass",
        "Frosted glass",
        "snowflake",
        "Simulates looking through frosted glass by randomizing nearby pixels.",
        vec![islider("radius", "Radius", 1.0, 20.0, 5.0)],
        |image, v, _| {
            let radius = n(v, "radius").max(1.0) as i64;
            let (width, height) = (width_of(image), height_of(image));
            // System.Random(42): the same scatter on every run
            let mut random = DotNetRandom::new(42);
            // Every pixel is replaced by a random neighbour inside the radius (clamped to the picture)
            generate_image(width, height, |x, y| {
                let ox = (x as i64 + random.next_range(-radius, radius + 1)).clamp(0, width as i64 - 1);
                let oy = (y as i64 + random.next_range(-radius, radius + 1)).clamp(0, height as i64 - 1);
                pixel_at(image, oy as usize * width + ox as usize)
            })
        },
    )
}

fn gaussian_blur() -> Arc<dyn ImageEffect> {
    fx(
        "gaussian_blur",
        "Gaussian blur",
        "circle_gauge",
        "Applies a Gaussian blur effect.",
        vec![islider("radius", "Radius", 1.0, 200.0, 15.0)],
        // Edge pixels are extended by twice the radius and sigma is a third of the radius: the recipe of blurred_clamp
        |image, v, _| blurred_clamp(image, n(v, "radius").max(1.0)),
    )
}

fn ghost_trail() -> Arc<dyn ImageEffect> {
    fx(
        "ghost_trail",
        "Ghost trail",
        "ghost",
        "Creates fading ghost copies offset from the original image.",
        vec![
            islider("copies", "Copies", 1.0, 8.0, 3.0),
            islider("offset_x", "Offset X", -50.0, 50.0, 15.0),
            islider("offset_y", "Offset Y", -50.0, 50.0, 5.0),
            fslider("fade", "Fade", 10.0, 90.0, 50.0),
        ],
        |image, v, _| {
            let copies = n(v, "copies").max(1.0) as i64;
            let (offset_x, offset_y) = (n(v, "offset_x") as i64, n(v, "offset_y") as i64);
            let fade_step = clamp(n(v, "fade") / 100.0, 0.1, 0.9);
            let (width, height) = (width_of(image), height_of(image));
            // Result as premultiplied floats so repeated source-over compositing is exact
            let mut acc = vec![0f64; width * height * 4];
            // Draws the picture at an offset with an extra alpha factor (0..1), source over
            let mut draw = |dx: i64, dy: i64, factor: f64| {
                // Every destination pixel that receives a source pixel
                for y in dy.max(0)..(height as i64).min(height as i64 + dy) {
                    // One destination row
                    for x in dx.max(0)..(width as i64).min(width as i64 + dx) {
                        let src = pixel_at(image, ((y - dy) as usize) * width + (x - dx) as usize);
                        let to = (y as usize * width + x as usize) * 4;
                        let sa = (src.a / 255.0) * factor;
                        // Source over in premultiplied space: S + D * (1 - Sa)
                        for (c, value) in [src.r, src.g, src.b].into_iter().enumerate() {
                            // The accumulator holds every channel of the pixel
                            if let Some(slot) = acc.get_mut(to + c) {
                                *slot = (value / 255.0) * sa + *slot * (1.0 - sa);
                            }
                        }
                        // The alpha channel composites the same way
                        if let Some(slot) = acc.get_mut(to + 3) {
                            *slot = sa + *slot * (1.0 - sa);
                        }
                    }
                }
            };
            // Ghosts from the farthest to the nearest, each with a smaller alpha byte (the paint colour alpha is truncated to a byte)
            for i in (1..=copies).rev() {
                draw(
                    offset_x * i,
                    offset_y * i,
                    (255.0 * (1.0 - fade_step).powi(i as i32)).trunc() / 255.0,
                );
            }
            // The original on top
            draw(0, 0, 1.0);
            // Back to straight RGBA bytes; fully transparent pixels stay 0
            map_pixels(image, |_, p| {
                let at = |c: usize| acc.get(p * 4 + c).copied().unwrap_or(0.0);
                let a = at(3);
                // Nothing drawn here
                if a <= 0.0 {
                    return TRANSPARENT;
                }
                px(
                    clamp_to_byte((at(0) / a) * 255.0),
                    clamp_to_byte((at(1) / a) * 255.0),
                    clamp_to_byte((at(2) / a) * 255.0),
                    clamp_to_byte(a * 255.0),
                )
            })
        },
    )
}

fn glitch_shift() -> Arc<dyn ImageEffect> {
    fx(
        "glitch_shift",
        "Glitch shift",
        "zap",
        "Randomly shifts horizontal bands of the image for a digital glitch look.",
        vec![
            islider("intensity", "Intensity", 1.0, 100.0, 30.0),
            islider("bands", "Band count", 2.0, 50.0, 12.0),
        ],
        |image, v, _| {
            let intensity = n(v, "intensity");
            // Nothing to shift
            if intensity <= 0.0 {
                return Ok(image.clone());
            }
            let (width, height) = (width_of(image), height_of(image));
            let mut data = image.data().to_vec();
            // The seed (42) is fixed in the original
            let mut random = DotNetRandom::new(42);
            let max_shift = ((width as f64 * intensity) / 100.0).trunc() as i64;
            let band_count = n(v, "bands").max(2.0) as i64;
            // Each band is a few rows moved sideways by a random amount; what shifts in from outside is opaque black
            for _ in 0..band_count {
                let band_start = random.next_below(height as i64);
                let band_height =
                    random.next_range(2, 3.max((height as f64 / band_count as f64).trunc() as i64));
                let shift = random.next_range(-max_shift, max_shift + 1);
                // Rows of the band
                for y in band_start..(band_start + band_height).min(height as i64) {
                    // Every pixel of the row
                    for x in 0..width as i64 {
                        let sx = x - shift;
                        let to = y as usize * width + x as usize;
                        // Inside the picture: copy, otherwise opaque black
                        let moved = if sx >= 0 && sx < width as i64 {
                            pixel_at(image, y as usize * width + sx as usize)
                        } else {
                            px(0.0, 0.0, 0.0, 255.0)
                        };
                        put_pixel(&mut data, to, moved);
                    }
                }
            }
            new_image(width, height, data)
        },
    )
}

/// Original: BlendHalationChannel — screen blend, with an extra linear term when the halo exceeds 1.
fn blend_halation_channel(source: f64, halo: f64) -> f64 {
    let src = source / 255.0;
    let mut screen = 1.0 - (1.0 - src) * (1.0 - clamp(halo, 0.0, 1.0));
    // A halo above 1 keeps adding light
    if halo > 1.0 {
        screen += (halo - 1.0) * 0.35;
    }
    clamp_to_byte(screen * 255.0)
}

fn halation() -> Arc<dyn ImageEffect> {
    fx(
        "halation",
        "Halation",
        "sunrise",
        "Simulates film halation where bright areas bleed warm light into surrounding regions.",
        vec![
            fslider("threshold", "Threshold", 0.0, 100.0, 72.0),
            fslider("radius", "Radius", 1.0, 100.0, 18.0),
            fslider("strength", "Strength", 0.0, 150.0, 60.0),
            fslider("warmth", "Warmth", 0.0, 100.0, 70.0),
        ],
        |image, v, _| {
            let threshold = clamp(n(v, "threshold"), 0.0, 100.0) / 100.0;
            let radius = clamp(n(v, "radius"), 1.0, 100.0);
            let strength = clamp(n(v, "strength"), 0.0, 150.0) / 100.0;
            let warmth = clamp(n(v, "warmth"), 0.0, 100.0) / 100.0;
            // No halo
            if strength <= 0.0 {
                return Ok(image.clone());
            }
            let low = clamp(threshold - 0.18, 0.0, 1.0);
            let high = clamp(threshold + 0.12, 0.0, 1.0);
            let red_boost = lerp(1.2, 1.85, warmth);
            let green_boost = lerp(0.55, 0.85, warmth);
            let blue_boost = lerp(0.35, 0.15, warmth);
            // 1. The bright parts of the picture, tinted warm; everything else is transparent
            let source = map_pixels(image, |c, i| {
                let lum = lum_at(image, i) / 255.0;
                let mask = smooth_step(low, high, lum);
                // Below the threshold: no halo source
                if mask <= 0.0 {
                    return TRANSPARENT;
                }
                let gain = mask * (0.4 + 0.6 * lum.powf(1.4));
                px(
                    clamp_to_byte(c.r * gain * red_boost),
                    clamp_to_byte(c.g * gain * green_boost),
                    clamp_to_byte(c.b * gain * blue_boost),
                    clamp_to_byte(c.a * mask),
                )
            })?;
            // 2. Blur it with the edges extended (sigma = radius / 3)
            let halo = blurred_clamp(&source, radius)?;
            // 3. Screen the halo onto the picture
            map_pixels(image, |c, i| {
                let h = pixel_at(&halo, i);
                px(
                    blend_halation_channel(c.r, (h.r / 255.0) * strength * (1.0 + warmth * 0.5)),
                    blend_halation_channel(c.g, (h.g / 255.0) * strength * (0.85 + warmth * 0.15)),
                    blend_halation_channel(c.b, (h.b / 255.0) * strength * (0.65 - warmth * 0.25)),
                    c.a,
                )
            })
        },
    )
}

/// Original: RgbToCmyk — K from the brightest channel, C/M/Y from the rest.
fn rgb_to_cmyk(r: f64, g: f64, b: f64) -> [f64; 4] {
    let k = 1.0 - r.max(g.max(b));
    let denom = 1.0 - k;
    // Pure black: only the key ink
    if denom <= 0.0001 {
        return [0.0, 0.0, 0.0, clamp01(k)];
    }
    [
        clamp((1.0 - r - k) / denom, 0.0, 1.0),
        clamp((1.0 - g - k) / denom, 0.0, 1.0),
        clamp((1.0 - b - k) / denom, 0.0, 1.0),
        clamp01(k),
    ]
}

/// Original: ComputeDotCoverage — soft circle at the centre of a rotated grid cell, sized by the ink amount.
fn dot_coverage(x: f64, y: f64, cell: f64, cos: f64, sin: f64, intensity: f64, softness01: f64) -> f64 {
    // No ink: no dot
    if intensity <= 0.0001 {
        return 0.0;
    }
    let u = (x * cos + y * sin) / cell;
    let w = (-x * sin + y * cos) / cell;
    let fu = u - u.floor() - 0.5;
    let fv = w - w.floor() - 0.5;
    let distance = (fu * fu + fv * fv).sqrt();
    let radius = 0.5 * clamp01(intensity).sqrt();
    let softness = 0.01 + softness01 * 0.14;
    1.0 - smooth_step((radius - softness).max(0.0), radius + softness, distance)
}

fn halftone() -> Arc<dyn ImageEffect> {
    fx(
        "halftone",
        "Halftone",
        "circle_dot",
        "Converts the image into a CMYK halftone dot pattern.",
        vec![
            islider("cell_size", "Cell size", 3.0, 24.0, 8.0),
            fslider("dot_softness", "Dot softness", 0.0, 100.0, 18.0),
            fslider("ink_strength", "Ink strength", 0.0, 100.0, 90.0),
            fslider("source_blend", "Source blend", 0.0, 100.0, 20.0),
            fslider("angle_offset", "Angle offset", -45.0, 45.0, 0.0),
        ],
        |image, v, _| {
            let cell = clamp(n(v, "cell_size"), 3.0, 24.0);
            let softness = clamp(n(v, "dot_softness"), 0.0, 100.0) / 100.0;
            let ink_strength = clamp(n(v, "ink_strength"), 0.0, 100.0) / 100.0;
            let source_blend = clamp(n(v, "source_blend"), 0.0, 100.0) / 100.0;
            let offset = clamp(n(v, "angle_offset"), -45.0, 45.0) * (std::f64::consts::PI / 180.0);
            let width = width_of(image);
            // Empty picture
            if width == 0 || image.height() == 0 {
                return Ok(image.clone());
            }
            // The four screens at the classic angles (cyan 15, magenta 75, yellow 0, black 45 degrees) plus the user offset
            let angles =
                [15.0, 75.0, 0.0, 45.0].map(|deg: f64| deg * (std::f64::consts::PI / 180.0) + offset);
            const INKS: [[f64; 3]; 4] = [[0.0, 1.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 0.0], [0.0, 0.0, 0.0]];
            map_pixels(image, |c, p| {
                let (x, y) = ((p % width) as f64, (p / width) as f64);
                let (r, g, b) = (c.r / 255.0, c.g / 255.0, c.b / 255.0);
                let cmyk = rgb_to_cmyk(r, g, b);
                // White paper first, then each ink lerps the colour towards the ink colour by its dot coverage
                let mut out_color = [1.0, 1.0, 1.0];
                // Four inks in the order cyan, magenta, yellow, black (black is 10 percent stronger)
                for (ink, color) in INKS.iter().enumerate() {
                    let angle = angles.get(ink).copied().unwrap_or(0.0);
                    let intensity = cmyk.get(ink).copied().unwrap_or(0.0);
                    let coverage = dot_coverage(x, y, cell, angle.cos(), angle.sin(), intensity, softness);
                    // The black ink pass is a little stronger
                    let boost = if ink == 3 { 1.1 } else { 1.0 };
                    let t = clamp01(coverage * ink_strength * boost);
                    out_color = [
                        lerp(out_color[0], color[0], t),
                        lerp(out_color[1], color[1], t),
                        lerp(out_color[2], color[2], t),
                    ];
                }
                px(
                    clamp_to_byte(lerp(out_color[0], r, source_blend) * 255.0),
                    clamp_to_byte(lerp(out_color[1], g, source_blend) * 255.0),
                    clamp_to_byte(lerp(out_color[2], b, source_blend) * 255.0),
                    c.a,
                )
            })
        },
    )
}
