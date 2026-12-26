//! Argv that turns a stretch of a video into raw RGBA pictures on standard output.
//!
//! Original: none (deviation X19, plan v8 K-05).

/// Which pictures to decode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecodeRange {
    /// Number of the first frame, counted from 0.
    pub first_frame: u64,
    /// How many frames; `None` runs to the end of the video.
    pub frames: Option<u32>,
    /// Frame rate of the video.
    pub fps: f64,
    /// Width and height of the pictures.
    pub size: (u32, u32),
    /// The file starts before 0, because its sound begins a little before its first picture.
    pub starts_early: bool,
}

/// The arguments for `range` of the file `input`: each picture arrives as width x height x 4 bytes, without a gap.
pub fn build_decode_args(input: &str, range: &DecodeRange) -> Vec<String> {
    let text = |parts: &[&str]| parts.iter().map(|part| (*part).to_owned()).collect::<Vec<_>>();
    let mut args = text(&["-v", "error", "-nostdin"]);
    // FFmpeg counts times from the start of the file. When that is the early start of the sound, every picture comes that much
    // late and the seek hits the picture before; the time stamps of the file itself are right
    if range.starts_early {
        args.extend(text(&["-seek_timestamp", "1"]));
    }
    // Containers round time stamps to the millisecond. Half a frame early, the wanted frame is the first one at or after
    // the seek time whichever way its own was rounded: seek = (n - 0.5) / fps
    let seeks = range.first_frame > 0;
    // Frame 0 needs no seek
    if seeks {
        let seconds = (range.first_frame as f64 - 0.5) / range.fps;
        args.extend(text(&["-ss", &format!("{seconds:.6}"), "-accurate_seek"]));
    }
    let (width, height) = range.size;
    // A steady rate keeps picture k of the output at time k / fps also when the recording dropped frames
    // After the seek the stamps lie in the middle between two frames; from the start they lie on the frames, where
    // rounding down would lose the ones stamped a little early (33 ms instead of 33.3)
    let round = if seeks { "down" } else { "near" };
    let filter = format!("fps={}:round={round},scale={width}:{height}", range.fps);
    args.extend(text(&["-i", input, "-map", "0:v:0", "-vf", &filter]));
    // A single picture must not decode the rest of the file
    if let Some(frames) = range.frames {
        args.extend(text(&["-frames:v", &frames.to_string()]));
    }
    args.extend(text(&["-f", "rawvideo", "-pix_fmt", "rgba", "-"]));
    args
}
