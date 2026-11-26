//! Region and video-size rules moved here from `$TS domain/rules`.
//!
//! Original: `RegionCaptureOptions.MinimumSize`, `FFmpegOptions.IsEvenSizeRequired`.
//! Ported from: `$TS domain/rules/{regions,video}.ts`.

use sx_geometry::Rect;

/// Original: `RegionCaptureOptions.MinimumSize`.
pub const MINIMUM_REGION_SIZE: f64 = 5.0;

/// Codecs that write animated images and accept odd sizes.
pub const ANIMATED_IMAGE_CODECS: [&str; 3] = ["gif", "libwebp", "apng"];

/// True when both sides reach `minimum` (use [`MINIMUM_REGION_SIZE`] for the default).
pub fn is_region_big_enough<S>(region: &Rect<S>, minimum: f64) -> bool {
    region.width >= minimum && region.height >= minimum
}

/// Clamps a region to the virtual screen; `None` when nothing remains.
pub fn clamp_to_virtual_screen<S>(region: &Rect<S>, virtual_screen: &Rect<S>) -> Option<Rect<S>> {
    let clipped = region.intersect(virtual_screen);
    // An empty overlap means the region is entirely off screen
    if clipped.is_empty() { None } else { Some(clipped) }
}

/// Original: `FFmpegOptions.IsEvenSizeRequired = !IsAnimatedImage`: every codec except gif/libwebp/apng needs even sizes.
pub fn is_even_size_required(video_codec: &str) -> bool {
    !ANIMATED_IMAGE_CODECS.contains(&video_codec)
}

/// Rounds dimensions down to even numbers (never grows past the captured area).
pub fn to_even_size(width: u32, height: u32) -> (u32, u32) {
    (width - width % 2, height - height % 2)
}
