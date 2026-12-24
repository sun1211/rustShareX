//! The captions: eight looks, drawn over everything else and not moved by the camera (`$RL` `captionPresets.ts`, `captionStyle.ts`,
//! `captionText.ts`).
//!
//! Original: none (deviation X19, plan v8 U-38).

use crate::REFERENCE_WIDTH;
use crate::SceneLayout;
use crate::camera::Shot;
use crate::caption_layout::{Page, Word, WordState, layout_pages, page_at};
use crate::render::Layer;
use sx_annotations::TypefaceResolver;
use sx_color::{Rgba, parse_color};
use sx_geometry::Rect;
use sx_raster::{Font, Paint, PaintStyle, RasterError, StrokeJoin, Surface};
use sx_studio_model::{CaptionSettings, CaptionStyle, ShownCue};

/// Height of a line in sizes of the text.
const LINE: f64 = 1.4;
/// Least size of the text on a canvas 1920 wide.
const LEAST_SIZE: f64 = 14.0;
/// The size and width for which the numbers of the settings hold.
const USUAL_SIZE: f64 = 30.0;
const USUAL_WIDTH: f64 = 0.62;
/// The mark behind the spoken word, in sizes of the text: radius, and what it reaches over the word sideways and upwards.
const MARK: (f64, f64, f64) = (0.22, 0.12, 0.06);
/// Contrast that a colour needs (WCAG AA).
const CONTRAST: f64 = 4.5;
/// How blurred a word is that begins to appear, in sizes of the text.
const REVEAL_BLUR: f64 = 0.18;

const WHITE: Rgba = Rgba {
    r: 255,
    g: 255,
    b: 255,
    a: 255,
};
const BLACK: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 255,
};

/// What a look has besides the settings that the user can change.
struct Preset {
    bold: bool,
    upper: bool,
    reveal: bool,
    /// A font of its own.
    family: Option<&'static str>,
    /// Width of the box's edge in sizes of the text.
    border: f64,
    /// Behind the spoken word.
    mark: Option<Rgba>,
    /// The spoken word on it.
    marked_text: Option<Rgba>,
    /// Width of the dark edge of the letters in sizes of the text.
    outline: f64,
    box_color: Rgba,
    /// Room around the text in sizes of the text.
    padding: (f64, f64),
}

/// A colour without transparency.
const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba { r, g, b, a: 255 }
}

/// The look of a style.
fn preset_of(style: CaptionStyle) -> Preset {
    let usual = Preset {
        bold: false,
        upper: false,
        reveal: false,
        family: None,
        border: 0.0,
        mark: None,
        marked_text: None,
        outline: 0.0,
        box_color: BLACK,
        padding: (1.1, 0.36),
    };
    // What is different from the usual
    match style {
        CaptionStyle::Classic => Preset {
            mark: Some(Rgba { a: 41, ..WHITE }),
            ..usual
        },
        CaptionStyle::Tiktok => Preset {
            bold: true,
            upper: true,
            mark: Some(rgb(0xFF, 0xE6, 0x00)),
            marked_text: Some(rgb(0x16, 0x16, 0x16)),
            outline: 0.14,
            ..usual
        },
        CaptionStyle::Karaoke => Preset {
            bold: true,
            mark: Some(rgb(0xB9, 0xFF, 0x43)),
            marked_text: Some(rgb(0x14, 0x20, 0x00)),
            ..usual
        },
        CaptionStyle::Minimal => Preset {
            outline: 0.1,
            ..usual
        },
        CaptionStyle::Neon => Preset {
            bold: true,
            mark: Some(rgb(0x55, 0x20, 0x6F)),
            ..usual
        },
        CaptionStyle::Paper => Preset {
            bold: true,
            mark: Some(rgb(0xFF, 0xE5, 0x9A)),
            box_color: rgb(255, 251, 235),
            ..usual
        },
        CaptionStyle::Reveal => Preset {
            reveal: true,
            padding: (0.55, 0.22),
            ..usual
        },
        CaptionStyle::Serif => Preset {
            reveal: true,
            family: Some("Times New Roman"),
            border: 0.1,
            box_color: WHITE,
            padding: (0.55, 0.22),
            ..usual
        },
    }
}

/// `color` with its opacity multiplied.
fn faded(color: Rgba, opacity: f64) -> Rgba {
    Rgba {
        a: (f64::from(color.a) * opacity.clamp(0.0, 1.0)).round() as u8,
        ..color
    }
}

/// `color` over an opaque one.
fn over(color: Rgba, behind: Rgba) -> Rgba {
    let share = f64::from(color.a) / 255.0;
    let mix = |top: u8, below: u8| (f64::from(top) * share + f64::from(below) * (1.0 - share)).round() as u8;
    rgb(
        mix(color.r, behind.r),
        mix(color.g, behind.g),
        mix(color.b, behind.b),
    )
}

/// The contrast of two colours (WCAG 2.1).
fn contrast(one: Rgba, two: Rgba) -> f64 {
    let light = |color: Rgba| {
        let part = |value: u8| {
            let value = f64::from(value) / 255.0;
            // The two parts of the sRGB curve
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(color.r) + 0.7152 * part(color.g) + 0.0722 * part(color.b)
    };
    let (one, two) = (light(one), light(two));
    (one.max(two) + 0.05) / (one.min(two) + 0.05)
}

/// The wanted colour when it can be read on all `behind`, else black or white.
fn readable(wanted: Rgba, behind: &[Rgba]) -> Rgba {
    let least = |color: Rgba| {
        behind
            .iter()
            .map(|one| contrast(color, *one))
            .fold(f64::INFINITY, f64::min)
    };
    // The user's colour first
    if least(wanted) >= CONTRAST {
        wanted
    } else if least(WHITE) >= least(BLACK) {
        WHITE
    } else {
        BLACK
    }
}

/// The captions of a project on one size of canvas.
pub struct CaptionLayer {
    settings: CaptionSettings,
    preset: Preset,
    pages: Vec<Page>,
    /// `None` when no font is installed; then there is nothing to draw.
    font: Option<Font>,
    /// Size of the text in pixels.
    size: f64,
}

impl CaptionLayer {
    /// The layer over the captions as the timeline shows them.
    pub fn new(
        cues: &[ShownCue],
        settings: &CaptionSettings,
        canvas: (u32, u32),
        fonts: &dyn TypefaceResolver,
    ) -> Self {
        let preset = preset_of(settings.style);
        let width = f64::from(canvas.0);
        let wide = width * settings.max_width / 100.0;
        // A wider caption has a larger text
        let size = settings.font_size * wide / (REFERENCE_WIDTH * USUAL_WIDTH);
        let size = size.max(LEAST_SIZE * width / REFERENCE_WIDTH).max(1.0);
        let family = preset.family.unwrap_or(&settings.font_family);
        let face = fonts.resolve(family, preset.bold, false);
        let font = face.and_then(|face| Font::new(&face, size).ok());
        let room = (wide - 2.0 * preset.padding.0 * size).max(size * 4.0);
        let rows = usize::try_from(settings.max_rows).unwrap_or(1);
        // Nothing is laid out while the captions are off
        let pages = font.as_ref().filter(|_| settings.enabled).map(|font| {
            let measure = |text: &str| font.measure(text).width;
            layout_pages(cues, (room, rows), preset.upper, &measure)
        });
        Self {
            settings: settings.clone(),
            preset,
            pages: pages.unwrap_or_default(),
            font,
            size,
        }
    }

    /// The colour of the box with its opacity.
    fn box_color(&self) -> Rgba {
        faded(self.preset.box_color, self.settings.background_opacity)
    }

    /// The width of the dark edge of a word's letters in sizes of the text.
    fn outline_of(&self, state: WordState) -> f64 {
        let solid = self.preset.mark.is_some_and(|mark| mark.a == 255);
        // An opaque mark is contrast enough; without a box the picture may have any colour
        if state == WordState::Active && solid {
            0.0
        } else if self.preset.outline > 0.0 {
            self.preset.outline
        } else if self.settings.background_opacity < 0.65 {
            0.1
        } else {
            0.0
        }
    }

    /// The colour of a word; `timed`: the spoken one is known.
    fn color_of(&self, state: WordState, timed: bool) -> Rgba {
        let own = |text: &str| parse_color(text).unwrap_or(WHITE);
        let is_active = state == WordState::Active;
        // The spoken word, the others, or all of them alike
        let wanted = match (self.preset.marked_text, is_active, timed) {
            (Some(color), true, _) => color,
            (_, false, true) => own(&self.settings.inactive_text_color),
            _ => own(&self.settings.text_color),
        };
        // The dark edge is what the letters lie on
        if self.outline_of(state) > 0.0 {
            return readable(wanted, &[BLACK]);
        }
        let mark = self.preset.mark.filter(|_| is_active);
        let behind = [BLACK, WHITE].map(|picture| {
            let below = over(self.box_color(), picture);
            mark.map_or(below, |mark| over(mark, below))
        });
        readable(wanted, &behind)
    }

    /// Draws one line around `middle` with its upper edge at `top`.
    fn draw_line(
        &self,
        surface: &mut Surface,
        font: &Font,
        line: &[(Word, WordState, f64)],
        (left, top): (f64, f64),
        (timed, opacity): (bool, f64),
    ) -> Result<(), RasterError> {
        let metrics = font.metrics();
        let baseline = top + (self.size * LINE - metrics.ascent - metrics.descent) / 2.0 + metrics.ascent;
        let mut x = left;
        let mut placed = Vec::new();
        // The place of each word first: the marked one is drawn over its neighbours
        for (index, (word, state, seen)) in line.iter().enumerate() {
            // Never at the start of a line
            if index > 0 && word.space {
                x += font.measure(" ").width;
            }
            let width = font.measure(&word.text).width;
            placed.push((x, width, word, *state, *seen));
            x += width;
        }
        placed.sort_by_key(|(_, _, _, state, _)| *state == WordState::Active);
        // The words with what lies behind them
        for (x, width, word, state, seen) in placed {
            let opacity = opacity * seen;
            let mark = self.preset.mark.filter(|_| state == WordState::Active);
            // Behind the spoken word
            if let Some(mark) = mark {
                let (radius, aside, above) = MARK;
                let place = Rect::new(
                    x - aside * self.size,
                    top + (self.size * (LINE - 1.0)) / 2.0 - above * self.size,
                    width + 2.0 * aside * self.size,
                    self.size * (1.0 + 2.0 * above),
                );
                let paint = Paint {
                    color: faded(mark, opacity),
                    ..Paint::default()
                };
                surface.draw_round_rect(place, radius * self.size, radius * self.size, &paint)?;
            }
            let blur = (1.0 - seen) * self.size * REVEAL_BLUR;
            let paint = Paint {
                color: faded(self.color_of(state, timed), opacity),
                mask_blur_sigma: (blur > 0.0).then_some(blur),
                ..Paint::default()
            };
            let outline = self.outline_of(state);
            // The edge lies under the letters
            if outline > 0.0 {
                let edge = Paint {
                    color: faded(BLACK, opacity),
                    style: PaintStyle::Stroke,
                    stroke_width: outline * self.size,
                    join: StrokeJoin::Round,
                    ..paint.clone()
                };
                surface.draw_text(&word.text, x, baseline, font, &edge)?;
            }
            surface.draw_text(&word.text, x, baseline, font, &paint)?;
        }
        Ok(())
    }

    /// The box around lines of `size` around the origin.
    fn draw_box(
        &self,
        surface: &mut Surface,
        (width, height): (f64, f64),
        opacity: f64,
    ) -> Result<(), RasterError> {
        let radius = self.settings.box_radius * self.size / USUAL_SIZE;
        let paint = Paint {
            color: faded(self.box_color(), opacity),
            ..Paint::default()
        };
        let place = Rect::new(-width / 2.0, -height / 2.0, width, height);
        surface.draw_round_rect(place, radius, radius, &paint)?;
        let border = self.preset.border * self.size;
        // Only one look has an edge
        if border <= 0.0 {
            return Ok(());
        }
        let edge = Paint {
            color: faded(Rgba { a: 31, ..BLACK }, opacity),
            style: PaintStyle::Stroke,
            stroke_width: border,
            ..Paint::default()
        };
        let inside = Rect::new(
            place.x + border / 2.0,
            place.y + border / 2.0,
            width - border,
            height - border,
        );
        let radius = (radius - border / 2.0).max(0.0);
        surface.draw_round_rect(inside, radius, radius, &edge)
    }

    /// The words of `page` at `time` with their state and how far they have appeared.
    fn lines_at(&self, page: &Page, time: f64) -> Vec<Vec<(Word, WordState, f64)>> {
        // Words that are not there yet have no state
        if self.preset.reveal {
            let quiet = |(word, seen)| (word, WordState::Quiet, seen);
            let shown = page.revealed(time).into_iter();
            // Every word that is there has been spoken or is being spoken
            return shown.map(|line| line.into_iter().map(quiet).collect()).collect();
        }
        let active = page.active(time);
        let state = |place| {
            // One word at most is spoken now
            if active == Some(place) {
                WordState::Active
            } else {
                WordState::Quiet
            }
        };
        // All words are there from the beginning
        let lines = page.lines.iter().enumerate();
        lines
            .map(|(row, line)| {
                let words = line.iter().enumerate();
                words
                    .map(|(at, word)| (word.clone(), state((row, at)), 1.0))
                    .collect()
            })
            .collect()
    }

    /// The width of a line in pixels.
    fn width_of(&self, font: &Font, line: &[(Word, WordState, f64)]) -> f64 {
        // A line does not begin with a space
        let space = font.measure(" ").width;
        let words = line.iter().enumerate();
        words
            .map(|(index, (word, ..))| {
                // No word before it, no space
                let before = if index > 0 && word.space { space } else { 0.0 };
                before + font.measure(&word.text).width
            })
            .sum()
    }
}

impl Layer for CaptionLayer {
    fn draw(&self, surface: &mut Surface, layout: &SceneLayout, shot: &Shot<'_>) -> Result<(), RasterError> {
        let time = shot.at.timeline_ms;
        // No font, or nobody speaks
        let (Some(font), Some(page)) = (&self.font, page_at(&self.pages, time)) else {
            // The picture stays as it is
            return Ok(());
        };
        let lines = self.lines_at(page, time);
        // The first word is still to come
        if lines.is_empty() {
            return Ok(());
        }
        let widths: Vec<f64> = lines.iter().map(|line| self.width_of(font, line)).collect();
        let (aside, above) = (
            self.preset.padding.0 * self.size,
            self.preset.padding.1 * self.size,
        );
        let width = widths.iter().copied().fold(0.0, f64::max) + 2.0 * aside;
        let height = lines.len() as f64 * self.size * LINE + 2.0 * above;
        let (canvas_w, canvas_h) = (f64::from(layout.canvas.0), f64::from(layout.canvas.1));
        // Percent of the free space, and of the height below
        let left = (canvas_w - width).max(0.0) * self.settings.horizontal_position / 100.0;
        let below = (canvas_h * self.settings.bottom_offset / 100.0).min((canvas_h - height).max(0.0));
        let motion = page.motion(self.settings.animation_style, time);
        let down = motion.down * canvas_w / REFERENCE_WIDTH;
        surface.save();
        let drawn = surface
            .translate(left + width / 2.0, canvas_h - below - height / 2.0 + down)
            .and_then(|()| surface.scale(motion.scale, motion.scale))
            .and_then(|()| self.draw_box(surface, (width, height), motion.opacity))
            .and_then(|()| {
                let rows = lines.iter().zip(&widths).enumerate();
                // From top to bottom
                rows.into_iter().try_for_each(|(row, (line, wide))| {
                    let top = -height / 2.0 + above + row as f64 * self.size * LINE;
                    let colors = (page.is_timed() && !self.preset.reveal, motion.opacity);
                    self.draw_line(surface, font, line, (-wide / 2.0, top), colors)
                })
            });
        // The place must not outlive a failure
        surface.restore();
        drawn
    }

    fn in_scene(&self) -> bool {
        false
    }
}
