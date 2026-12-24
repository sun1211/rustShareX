//! Progress parsing: the `-progress pipe:1` key=value stream and the stderr stats fallback.
//!
//! Original: `FFmpegCLIManager.DataReceived` / `ParseOutput`.
//! Ported from: `$TS packages/core/src/formats/ffmpeg/progress-parser.ts`.

use std::sync::OnceLock;

use super::{cached, parse_float_prefix, parse_int_prefix};

/// Longest unfinished line the stream parser keeps. FFmpeg's progress lines are under 100 bytes; a longer run
/// without a newline is garbage and is dropped instead of growing the buffer without bound.
pub const MAX_LINE_BYTES: usize = 64 * 1024;

/// One progress block (everything between two `progress=` lines).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FfmpegProgress {
    /// Frames encoded so far.
    pub frame: Option<i64>,
    /// Current encoding speed in frames per second.
    pub fps: Option<f64>,
    /// Encoded media time in milliseconds.
    pub out_time_ms: Option<i64>,
    /// Speed multiplier, e.g. 7.55 for "7.55x".
    pub speed: Option<f64>,
    /// True for the final block (`progress=end`).
    pub done: bool,
}

/// Incremental parser for the `-progress pipe:1` stream. Feed raw chunks; a chunk may end mid-line (the remainder is
/// buffered). A block ends at `progress=continue|end`.
#[derive(Debug, Default)]
pub struct ProgressStreamParser {
    /// The unfinished last line of the previous chunks.
    buffer: String,
    /// The block being filled.
    current: FfmpegProgress,
}

impl ProgressStreamParser {
    /// A parser with no buffered text.
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds a chunk and returns every block it completed.
    pub fn push(&mut self, chunk: &str) -> Vec<FfmpegProgress> {
        // 1. Append, then split off every complete line (the rest stays buffered)
        self.buffer.push_str(chunk);
        let mut blocks = Vec::new();
        // Everything up to the last newline is complete lines
        let Some(last_newline) = self.buffer.rfind('\n') else {
            // No newline yet: keep the text, but never let a hostile stream grow the buffer without bound
            if self.buffer.len() > MAX_LINE_BYTES {
                self.buffer.clear();
            }
            // Nothing complete yet: wait for the next chunk
            return blocks;
        };
        let rest = self.buffer.split_off(last_newline + 1);
        let complete = std::mem::replace(&mut self.buffer, rest);
        // 2. key=value lines fill the current block; `progress=` closes it
        for line in complete.split('\n') {
            // A "\r\n" line ending leaves a trailing \r
            let line = line.trim_end_matches('\r');
            // Lines without "=" are noise
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            // Only `progress=` produces a finished block
            if let Some(block) = self.apply(key.trim(), value.trim()) {
                blocks.push(block);
            }
        }
        // An unfinished line that is already too long cannot be valid
        if self.buffer.len() > MAX_LINE_BYTES {
            self.buffer.clear();
        }
        blocks
    }

    /// Applies one `key=value` pair; returns the finished block when the key is `progress`.
    fn apply(&mut self, key: &str, value: &str) -> Option<FfmpegProgress> {
        // Dispatch on the key
        match key {
            "frame" => self.current.frame = parse_int_prefix(value),
            "fps" => self.current.fps = parse_float_prefix(value),
            // out_time_us is microseconds; out_time_ms is *also* microseconds in FFmpeg (a long-standing misnomer)
            "out_time_us" | "out_time_ms" => {
                // Microseconds → milliseconds, rounded half up like Math.round
                self.current.out_time_ms =
                    parse_int_prefix(value).map(|us| us.saturating_add(500).div_euclid(1000));
            }
            "speed" => {
                // "N/A" appears before the first frame; skip it (and keep an earlier value)
                if let Some(speed) = parse_float_prefix(value.strip_suffix('x').unwrap_or(value)) {
                    self.current.speed = Some(speed);
                }
            }
            "progress" => {
                // `progress=end` is the last block; `continue` means more follow
                let block = FfmpegProgress {
                    done: value == "end",
                    ..std::mem::take(&mut self.current)
                };
                // Hand the finished block to the caller
                return Some(block);
            }
            // Other keys (bitrate, total_size, dup_frames, …) are not used
            _ => {}
        }
        None
    }
}

/// `HH:MM:SS[.fff]` → milliseconds; 0 when the text is not a time stamp.
fn to_ms(text: &str) -> u64 {
    static TIME: OnceLock<Option<regex::Regex>> = OnceLock::new();
    // Matches "HH:MM:SS[.fff]" → hours, minutes, seconds, fraction digits
    let Some(caps) =
        cached(&TIME, r"^(\d+):(\d+):(\d+)(?:\.(\d+))?$").and_then(|re| re.captures(text.trim()))
    else {
        // Not a time stamp
        return 0;
    };
    let part = |i: usize| {
        caps.get(i)
            .and_then(|m| m.as_str().parse::<u64>().ok())
            .unwrap_or(0)
    };
    // The fraction is read as 0.<digits> seconds, so ".5" is 500 ms and ".05" is 50 ms
    let fraction = caps
        .get(4)
        .and_then(|m| format!("0.{}", m.as_str()).parse::<f64>().ok())
        .map_or(0, |f| (f * 1000.0).round() as u64);
    // Hours and minutes to seconds, then to milliseconds (saturating: the input is untrusted)
    let seconds = part(1)
        .saturating_mul(60)
        .saturating_add(part(2))
        .saturating_mul(60)
        .saturating_add(part(3));
    seconds.saturating_mul(1000).saturating_add(fraction)
}

/// Elapsed time of a stderr stats line (used when `-progress` is unavailable); `None` when it is not one.
pub fn parse_stderr_time(line: &str) -> Option<u64> {
    static TIME: OnceLock<Option<regex::Regex>> = OnceLock::new();
    // Original regex `time=\s*(\d+:\d+:\d+\.\d+)\s*bitrate=`: matches "time=00:00:04.10 bitrate=" → elapsed time
    let caps = cached(&TIME, r"(?i)time=\s*(\d+:\d+:\d+\.\d+)\s*bitrate=")?.captures(line)?;
    caps.get(1).map(|m| to_ms(m.as_str()))
}

/// Start time of an input in seconds, on the clock of its device; `None` when the line names none.
pub fn parse_input_start(line: &str) -> Option<f64> {
    static START: OnceLock<Option<regex::Regex>> = OnceLock::new();
    // Matches "Duration: N/A, start: 60261.533667, bitrate: N/A" → the start time
    let caps = cached(&START, r"Duration:\s*\S+,\s*start:\s*(\d+\.\d+)")?.captures(line)?;
    caps.get(1)?.as_str().parse().ok()
}

/// Total duration from the input banner; `None` when absent.
pub fn parse_stderr_duration(text: &str) -> Option<u64> {
    static DURATION: OnceLock<Option<regex::Regex>> = OnceLock::new();
    // Original regex `Duration:\s*(\d+:\d+:\d+\.\d+),\s*start:`: matches "Duration: 00:01:02.50, start:" → total duration
    let caps = cached(&DURATION, r"(?i)Duration:\s*(\d+:\d+:\d+\.\d+),\s*start:")?.captures(text)?;
    caps.get(1).map(|m| to_ms(m.as_str()))
}

/// Percentage 0..=100, clamped; `None` while the total duration is unknown.
pub fn encode_percentage(out_time_ms: i64, duration_ms: Option<u64>) -> Option<f64> {
    // An unknown or zero duration gives no percentage
    let duration = duration_ms.filter(|d| *d > 0)?;
    Some((out_time_ms as f64 / duration as f64 * 100.0).clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STREAM: &str = "frame=10\nfps=30.0\nout_time_us=1500000\nspeed=2.5x\nprogress=continue\nframe=20\nspeed=N/A\nprogress=end\n";

    /// Covers: [F-REC-11]
    #[test]
    fn emits_one_block_per_progress_line() {
        // Ported: parsers.test.ts "progress stream › emits one block per progress line"
        let blocks = ProgressStreamParser::new().push(STREAM);
        assert_eq!(
            blocks,
            [
                FfmpegProgress {
                    frame: Some(10),
                    fps: Some(30.0),
                    out_time_ms: Some(1500),
                    speed: Some(2.5),
                    done: false
                },
                FfmpegProgress {
                    frame: Some(20),
                    done: true,
                    ..FfmpegProgress::default()
                },
            ]
        );
    }

    /// Covers: [F-REC-11]
    #[test]
    fn copes_with_chunk_boundaries_mid_line() {
        // Ported: parsers.test.ts "progress stream › copes with chunk boundaries mid-line" (one char per chunk)
        let mut parser = ProgressStreamParser::new();
        let out: Vec<FfmpegProgress> = STREAM
            .chars()
            .flat_map(|ch| parser.push(&ch.to_string()))
            .collect();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].out_time_ms, Some(1500));
    }

    /// Covers: [F-REC-11]
    #[test]
    fn handles_crlf() {
        // Ported: parsers.test.ts "progress stream › handles CRLF"
        let blocks = ProgressStreamParser::new().push("frame=1\r\nprogress=end\r\n");
        assert_eq!(
            blocks,
            [FfmpegProgress {
                frame: Some(1),
                done: true,
                ..FfmpegProgress::default()
            }]
        );
    }

    /// Covers: [F-REC-11]
    #[test]
    fn hostile_streams_do_not_grow_the_buffer_or_panic() {
        // Edge: a huge line without newline is dropped; garbage values and a lone "=" are ignored
        let mut parser = ProgressStreamParser::new();
        assert!(parser.push(&"x".repeat(MAX_LINE_BYTES + 1)).is_empty());
        assert!(parser.buffer.is_empty());
        let blocks = parser.push("=\nframe=abc\nout_time_us=N/A\n\u{1F600}=\u{1F600}\nprogress=continue\n");
        assert_eq!(blocks, [FfmpegProgress::default()]);
        // Boundary: a huge integer saturates instead of overflowing
        let blocks = parser.push("out_time_us=9223372036854775807\nprogress=end\n");
        assert_eq!(blocks.first().and_then(|b| b.out_time_ms), Some(i64::MAX / 1000));
    }

    /// Covers: [F-REC-11]
    #[test]
    fn reads_duration_and_time_from_stderr() {
        // Ported: parsers.test.ts "stderr fallback › reads duration and time" (Original: FFmpegCLIManager regexes)
        assert_eq!(
            parse_stderr_duration("  Duration: 00:00:15.32, start: 0.000000, bitrate: 1095 kb/s"),
            Some(15320)
        );
        let stats =
            "frame=  942 fps=187 q=35.0 size=    3072kB time=00:00:38.10 bitrate= 660.5kbits/s speed=7.55x";
        assert_eq!(parse_stderr_time(stats), Some(38100));
        assert_eq!(parse_stderr_time("no stats"), None);
        // Edge: "time=N/A" (before the first frame) is not a time
        assert_eq!(parse_stderr_time("time=N/A bitrate=N/A"), None);
    }

    /// Covers: [F-REC-11]
    #[test]
    fn computes_a_clamped_percentage() {
        // Ported: parsers.test.ts "stderr fallback › computes a clamped percentage"
        assert_eq!(encode_percentage(5000, Some(10000)), Some(50.0));
        assert_eq!(encode_percentage(20000, Some(10000)), Some(100.0));
        assert_eq!(encode_percentage(1, None), None);
        // Boundary: zero duration and negative time
        assert_eq!(encode_percentage(1, Some(0)), None);
        assert_eq!(encode_percentage(-5, Some(10)), Some(0.0));
    }
}
