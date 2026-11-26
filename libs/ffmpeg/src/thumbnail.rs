//! Thumbnail argv and the time slice.
//!
//! Original: `VideoThumbnailer`.
//! Ported from: `$TS packages/core/src/formats/ffmpeg/thumbnail-args.ts`.

/// One frame at `seconds`: `-ss N -i file -f image2 -vframes 1 -y out`.
pub fn build_thumbnail_args(media_path: &str, seconds: f64, output_path: &str) -> Vec<String> {
    // -ss before -i seeks in the input (fast); every path is one element
    [
        "-ss",
        &seconds.to_string(),
        "-i",
        media_path,
        "-f",
        "image2",
        "-vframes",
        "1",
        "-y",
        output_path,
    ]
    .map(String::from)
    .to_vec()
}

/// Whole seconds per slice for `count` thumbnails (Original: `GetTimeSlice = (int)(duration / count)`, truncating).
///
/// `None` for a zero count (the original would divide by zero).
pub fn time_slice(duration_seconds: f64, count: u32) -> Option<u64> {
    // No thumbnails requested: no slice
    if count == 0 || !duration_seconds.is_finite() || duration_seconds < 0.0 {
        return None;
    }
    Some((duration_seconds / f64::from(count)).trunc() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [FS-15]
    #[test]
    fn thumbnails() {
        // Ported: args.test.ts "thumbnails"
        assert_eq!(
            build_thumbnail_args("C:\\my video.mp4", 12.0, "C:\\t\\a-12.png"),
            [
                "-ss",
                "12",
                "-i",
                "C:\\my video.mp4",
                "-f",
                "image2",
                "-vframes",
                "1",
                "-y",
                "C:\\t\\a-12.png"
            ]
        );
        // Original: (int)(duration / count) → 100 / 4 = 25
        assert_eq!(time_slice(100.0, 4), Some(25));
        // Edge: truncation, zero count, negative duration
        assert_eq!(time_slice(10.0, 3), Some(3));
        assert_eq!(time_slice(10.0, 0), None);
        assert_eq!(time_slice(-1.0, 2), None);
    }
}
