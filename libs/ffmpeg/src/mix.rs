//! Mixing the recorder's extra audio inputs: system audio and the microphone arrive as separate FFmpeg inputs, each
//! with its own gain, and are summed into one track with `amix`.
//!
//! Original: `AudioMixer` in ShareX.ScreenRecordingLib.
//! Ported from: `$TS packages/core/src/formats/ffmpeg/audio-mix.ts`.

/// The input arguments of the PCM pipe a PCM source feeds on FFmpeg's stdin.
pub const PCM_PIPE_ARGS: [&str; 8] = ["-f", "s16le", "-ar", "48000", "-ac", "2", "-i", "pipe:0"];

/// Whether an FFmpeg command reads the PCM pipe (`-i pipe:0`).
///
/// Only such a command may be given PCM bytes on stdin: any other FFmpeg reads its stdin as keyboard commands, and a
/// `q` byte in the audio would end the recording (review RR-03).
pub fn reads_pcm_pipe(argv: &[String]) -> bool {
    // A pipe:0 element counts only right after -i
    argv.iter().enumerate().any(|(at, arg)| {
        arg == "pipe:0"
            && at
                .checked_sub(1)
                .and_then(|p| argv.get(p))
                .is_some_and(|p| p == "-i")
    })
}

/// One more audio source the recording mixes in.
#[derive(Clone, Debug, PartialEq)]
pub struct ExtraAudioInput {
    /// The complete input arguments, e.g. `-f pulse -i alsa_output.monitor`.
    pub input_args: Vec<String>,
    /// Linear gain: 1 leaves the volume alone, 0 mutes.
    pub gain: f64,
}

/// A gain FFmpeg's `volume` filter accepts: finite and not negative; anything else counts as 1.
pub fn effective_gain(gain: f64) -> f64 {
    // NaN, infinities and negative values are not valid volumes
    if gain.is_finite() && gain >= 0.0 {
        gain
    } else {
        1.0
    }
}

/// A gain as the text FFmpeg reads (no trailing zeros, at most 4 decimals).
pub fn gain_text(gain: f64) -> String {
    // Round to 4 decimals through text, then print the shortest form (0.1 + 0.2 → "0.3")
    let rounded = format!("{:.4}", effective_gain(gain))
        .parse::<f64>()
        .unwrap_or(1.0);
    rounded.to_string()
}

/// The filter chain that applies each gain and sums the inputs into `[aout]`.
///
/// `inputs` are (stream selector, gain) in mix order. One input needs no `amix`; with several, `normalize=0` keeps
/// each source at its own level instead of dividing by the count. No inputs give an empty string.
pub fn build_audio_mix_filter(inputs: &[(String, f64)]) -> String {
    // A single source is only gained
    if let [(label, gain)] = inputs {
        return format!("[{label}]volume={}[aout]", gain_text(*gain));
    }
    // Every input gets its own gain stage g0, g1, …
    let gained: Vec<String> = inputs
        .iter()
        .enumerate()
        .map(|(index, (label, gain))| format!("[{label}]volume={}[g{index}]", gain_text(*gain)))
        .collect();
    // Then all stages are summed by amix at their own levels
    let stages: String = (0..inputs.len()).map(|index| format!("[g{index}]")).collect();
    format!(
        "{};{stages}amix=inputs={}:normalize=0:duration=longest[aout]",
        gained.join(";"),
        inputs.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-REC-18]
    #[test]
    fn gains_invalid_values_count_as_one_and_the_text_has_no_float_noise() {
        // Ported: audio-camera.test.ts "[F-REC-18] gains: invalid values count as 1 …"
        let got = [0.5, -1.0, f64::NAN, 0.0].map(effective_gain);
        assert_eq!(got, [0.5, 1.0, 1.0, 0.0]);
        assert_eq!(
            [gain_text(1.0), gain_text(0.1 + 0.2), gain_text(1.5)],
            ["1", "0.3", "1.5"]
        );
        // Infinity is not a valid volume either
        assert_eq!(effective_gain(f64::INFINITY), 1.0);
    }

    /// Covers: [F-REC-18]
    #[test]
    fn one_audio_input_is_only_gained_several_are_summed_at_their_own_levels() {
        // Ported: audio-camera.test.ts "[F-REC-18] one audio input is only gained; several are summed …"
        assert_eq!(
            build_audio_mix_filter(&[("1:a".into(), 2.0)]),
            "[1:a]volume=2[aout]"
        );
        assert_eq!(
            build_audio_mix_filter(&[("1:a".into(), 1.0), ("2:a".into(), 0.5)]),
            "[1:a]volume=1[g0];[2:a]volume=0.5[g1];[g0][g1]amix=inputs=2:normalize=0:duration=longest[aout]"
        );
    }

    /// Covers: [F-REC-18]
    #[test]
    fn only_a_command_with_the_pcm_pipe_reads_stdin() {
        // Regression RR-03: a GIF recording without the pipe must not get audio bytes on stdin
        let piped: Vec<String> = PCM_PIPE_ARGS.iter().map(|s| (*s).to_owned()).collect();
        assert!(reads_pcm_pipe(&piped));
        let other: Vec<String> = ["-f", "gdigrab", "-i", "desktop"].map(String::from).to_vec();
        assert!(!reads_pcm_pipe(&other));
        // pipe:0 as the first element or after another flag is not an input
        assert!(!reads_pcm_pipe(&["pipe:0".to_owned()]));
        assert!(!reads_pcm_pipe(&["-o".to_owned(), "pipe:0".to_owned()]));
    }
}
