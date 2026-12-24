//! What the export dialog offers: format, size, pictures per second and quality, and how large the file becomes.
//!
//! Original: none (deviation X19, plan v8 U-41 and U-42; numbers cited from `$RL` `exportDimensions.ts:106-114`,
//! `exportPreferences.ts:47-100`, `exportBitrate.ts` and `types.ts:243-290`).

use crate::read::overlay;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The kind of file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    /// A video with sound.
    #[default]
    Mp4,
    /// A moving picture without sound.
    Gif,
}

/// The size of an MP4.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Resolution {
    /// The longer side has 1920 pixels.
    #[default]
    Fhd,
    /// 2560 pixels.
    Qhd,
    /// 3840 pixels.
    Uhd,
    /// As the recording.
    Original,
    /// Typed by the user.
    Custom,
}

impl Resolution {
    /// The longer side in pixels; `None` keeps that of the recording. `custom` is the typed size.
    pub fn longest(self, custom: (u32, u32)) -> Option<u32> {
        // One number per name
        match self {
            Self::Fhd => Some(1920),
            Self::Qhd => Some(2560),
            Self::Uhd => Some(3840),
            Self::Original => None,
            Self::Custom => Some(custom.0.max(custom.1)),
        }
    }
}

/// How much is spent on every picture of an MP4.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EncodingMode {
    /// Smallest and quickest.
    Fast,
    /// In between.
    #[default]
    Balanced,
    /// Largest.
    Quality,
}

/// The size of a GIF.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GifSize {
    /// At most 720 pixels high.
    #[default]
    Medium,
    /// At most 1080 pixels high.
    Large,
    /// As the recording.
    Original,
}

impl GifSize {
    /// The longer side of a GIF of `canvas`, which is made smaller when it is too high and never larger.
    pub fn longest(self, canvas: (u32, u32)) -> u32 {
        let longest = canvas.0.max(canvas.1);
        // The greatest height per name
        let height = match self {
            Self::Medium => 720,
            Self::Large => 1080,
            Self::Original => canvas.1,
        };
        // longest / height stays as it is
        if canvas.1 <= height {
            longest
        } else {
            (f64::from(longest) * f64::from(height) / f64::from(canvas.1)).round() as u32
        }
    }
}

/// Pictures per second of an MP4 and of a GIF.
pub const VIDEO_FPS: [u32; 3] = [24, 30, 60];
/// Those of a GIF.
pub const GIF_FPS: [u32; 4] = [15, 20, 25, 30];
/// Lowest and highest side of a typed size.
const SIDES: (u32, u32) = (2, 8192);
/// Bits per second of the sound (`libs/ffmpeg` `build_export_args`).
const SOUND_RATE: f64 = 192_000.0;

/// What the user chose last, kept for the next export.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportPrefs {
    /// MP4 or GIF.
    pub format: ExportFormat,
    /// The size of an MP4.
    pub resolution: Resolution,
    /// The typed size.
    pub custom: (u32, u32),
    /// Pictures per second of an MP4.
    pub fps: u32,
    /// The quality of an MP4.
    pub mode: EncodingMode,
    /// Pictures per second of a GIF.
    pub gif_fps: u32,
    /// A GIF starts over at its end.
    pub gif_loop: bool,
    /// The size of a GIF.
    pub gif_size: GifSize,
    /// Make the GIF smaller afterwards.
    pub gif_optimize: bool,
    /// Write the captions as files of their own.
    pub captions: bool,
    /// Run the after-capture tasks with the finished file.
    pub run_tasks: bool,
}

impl Default for ExportPrefs {
    fn default() -> Self {
        Self {
            format: ExportFormat::Mp4,
            resolution: Resolution::Fhd,
            custom: (1920, 1080),
            fps: 30,
            mode: EncodingMode::Balanced,
            gif_fps: 15,
            gif_loop: true,
            gif_size: GifSize::Medium,
            gif_optimize: false,
            captions: false,
            run_tasks: true,
        }
    }
}

/// A typed side has to be even and between 2 and 8192.
pub fn is_side(pixels: u32) -> bool {
    (SIDES.0..=SIDES.1).contains(&pixels) && pixels.is_multiple_of(2)
}

/// The typed size after one of its sides (0 is the width) became `pixels`: the other side follows the shape of `canvas` and is even.
pub fn typed_size(side: usize, pixels: u32, canvas: (u32, u32)) -> (u32, u32) {
    let ratio = f64::from(canvas.0.max(1)) / f64::from(canvas.1.max(1));
    let even = |value: f64| ((value / 2.0).round() as u32 * 2).max(SIDES.0);
    // width / height is the ratio
    if side == 0 {
        (pixels, even(f64::from(pixels) / ratio))
    } else {
        (even(f64::from(pixels) * ratio), pixels)
    }
}

impl ExportPrefs {
    /// The size can be encoded; only a typed one can be wrong.
    pub fn is_valid(&self) -> bool {
        let typed = self.format == ExportFormat::Mp4 && self.resolution == Resolution::Custom;
        !typed || is_side(self.custom.0) && is_side(self.custom.1)
    }

    /// Reads the stored text; what is missing or not offered gets its default.
    pub fn from_json(text: &str) -> Self {
        let stored: Value = serde_json::from_str(text).unwrap_or_default();
        let read: Self = overlay(&stored);
        let usual = Self::default();
        // A number outside the offer would leave the dialog without a choice
        Self {
            // Both sides have to be sound
            custom: if is_side(read.custom.0) && is_side(read.custom.1) {
                read.custom
            } else {
                usual.custom
            },
            fps: VIDEO_FPS
                .into_iter()
                .find(|fps| *fps == read.fps)
                .unwrap_or(usual.fps),
            gif_fps: GIF_FPS
                .into_iter()
                .find(|fps| *fps == read.gif_fps)
                .unwrap_or(usual.gif_fps),
            ..read
        }
    }

    /// The text that [`Self::from_json`] reads.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Bits per second of an MP4 of this size.
    pub fn video_rate(&self, size: (u32, u32)) -> f64 {
        let pixels = f64::from(size.0) * f64::from(size.1);
        let original = self.resolution == Resolution::Original;
        // Smallest budget, that of Full HD and that of 4K, higher for a file as the recording
        let (small, full, large) = if original {
            (8e6, 12e6, 45e6)
        } else {
            (5e6, 8e6, 35e6)
        };
        let (hd_pixels, full_pixels, large_pixels) = (1280.0 * 720.0, 1920.0 * 1080.0, 3840.0 * 2160.0);
        // Straight between Full HD and 4K
        let base = if pixels <= hd_pixels {
            small
        } else {
            let share = ((pixels - full_pixels) / (large_pixels - full_pixels)).clamp(0.0, 1.0);
            full + (large - full) * share
        };
        // rate = base * mode * sqrt(fps / 30): pictures that follow each other quickly differ less
        let fps = f64::from(self.fps);
        let quick = (fps / 30.0).max(1.0).sqrt();
        // The part of the budget and its lower bound
        let (share, floor) = match self.mode {
            EncodingMode::Fast => (0.5, 0.0),
            EncodingMode::Balanced => (0.8, 0.0),
            // At least 0.3 bits for every pixel
            EncodingMode::Quality => (1.0, pixels * fps * 0.3),
        };
        (base * quick * share).max(floor).max(2e6).round()
    }

    /// About how many bytes an MP4 of this size has after `duration_ms`.
    pub fn estimate(&self, size: (u32, u32), duration_ms: i64, has_sound: bool) -> u64 {
        // A silent file has no sound track
        let sound = if has_sound { SOUND_RATE } else { 0.0 };
        // bytes = bits per second * seconds / 8
        ((self.video_rate(size) + sound) * duration_ms.max(0) as f64 / 8000.0).round() as u64
    }
}

/// The longer side below which a GIF is not made smaller.
const GIF_LEAST: f64 = 320.0;

/// The next size to try for a GIF of `size` that has `bytes` and should have `target`. `None`: it is small enough, or would become too
/// small to be read.
pub fn smaller_gif(size: (u32, u32), bytes: u64, target: u64) -> Option<(u32, u32)> {
    let longest = f64::from(size.0.max(size.1));
    // Nothing to gain, or nothing left to give
    if bytes <= target || longest <= GIF_LEAST {
        return None;
    }
    // The bytes follow the area, so a side follows the root; a little less, because the guess is rough
    let wanted = (target as f64 / bytes as f64).sqrt() * 0.9;
    let scale = wanted.min(0.85).max(GIF_LEAST / longest);
    let side = |pixels: u32| ((f64::from(pixels) * scale).floor() as u32).max(1);
    Some((side(size.0), side(size.1)))
}
