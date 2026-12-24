//! Argv that writes a sound for the speech engine, and the silences FFmpeg finds on the way.
//!
//! Original: none (deviation X19, plan v8 U-37). The format of the engine and the limits of a silence are cited from `$RL`
//! `electron/ipc/captions/{generate,silence}.ts`.

/// Sound values per second for the engine.
pub const SPEECH_RATE: u32 = 16_000;

/// Sound track `track` of `input` as one channel of 16-bit little-endian values in the file `output`, [`SPEECH_RATE`] a second. It begins with the recording, and FFmpeg prints
/// every silence below -30 dB that lasts half a second; [`parse_silences`] reads them.
pub fn build_speech_args(input: &str, track: usize, output: &str) -> Vec<String> {
    let map = format!("0:a:{track}");
    let rate = SPEECH_RATE.to_string();
    [
        "-y",
        "-hide_banner",
        "-nostats",
        "-nostdin",
        "-i",
        input,
        "-map",
        &map,
        "-vn",
        "-af",
        "aresample=async=1:first_pts=0,silencedetect=noise=-30dB:d=0.5",
        "-ac",
        "1",
        "-ar",
        &rate,
        "-f",
        "s16le",
        output,
    ]
    .map(str::to_owned)
    .to_vec()
}

/// The silences in what FFmpeg said, start and end in milliseconds. One that lasts to the end of the sound ends at `i64::MAX`.
pub fn parse_silences(said: &str) -> Vec<(i64, i64)> {
    let mut found = Vec::new();
    let mut open = None;
    // The number behind `name`, seconds to milliseconds
    let value = |line: &str, name: &str| {
        let number = line.split_once(name)?.1.split_whitespace().next()?;
        let seconds: f64 = number.parse().ok()?;
        Some((seconds * 1000.0).round().max(0.0) as i64)
    };
    // A start line, then its end line
    for line in said.lines() {
        // The end belongs to the start before it
        if let Some(start) = value(line, "silence_start:") {
            open = Some(start);
        } else if let Some(end) = value(line, "silence_end:") {
            found.extend(open.take().filter(|start| end > *start).map(|start| (start, end)));
        }
    }
    found.extend(open.map(|start| (start, i64::MAX)));
    found
}
