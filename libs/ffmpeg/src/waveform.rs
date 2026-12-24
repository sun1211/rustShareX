//! Argv that reads the loudness of a sound over time.
//!
//! Original: none (deviation X19, plan v8 U-17).

/// Sound values per second of the output.
pub const WAVEFORM_RATE: u32 = 8000;

/// Sound track `track` of `input` as one channel of 16-bit little-endian values on standard output, [`WAVEFORM_RATE`] a second.
pub fn build_waveform_args(input: &str, track: usize) -> Vec<String> {
    let map = format!("0:a:{track}");
    let rate = WAVEFORM_RATE.to_string();
    [
        "-v", "error", "-nostdin", "-i", input, "-map", &map, "-ac", "1", "-ar", &rate, "-f", "s16le",
        "pipe:1",
    ]
    .map(str::to_owned)
    .to_vec()
}
