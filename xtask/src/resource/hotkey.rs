//! The real hotkey scenario `hotkey-real` (plan v7 card P7-04): the pure parts, kept apart from the runner so that they can be
//! tested without an app.
//!
//! Spec: plan v7 §P7-04 and decision D-02; plan v6 §1.2 (T3e is `hotkey_pressed` → `overlay_first_frame`) and RR-2/RR-5.

use std::time::Duration;

/// The key of the region capture: Ctrl+Option+1, the macOS default of `RectangleRegion`
/// (`libs/hotkeys-model/src/defaults.rs`). Its overlay is what T3e ends at.
pub(crate) const REGION_KEY: (u16, &str) = (18, "ca");
/// The full-screen capture: Ctrl+Option+2 (the macOS default of `PrintScreen`); it saves a file and draws no overlay.
pub(crate) const CAPTURE_KEY: (u16, &str) = (19, "ca");
/// Wake and close cycles of the release soak.
pub(crate) const SOAK_CYCLES: usize = 5;
/// Escape closes the overlay again.
pub(crate) const ESCAPE_KEY: (u16, &str) = (53, "");
/// The waits of the scenario in real time (P-05 used the same: 12 s of warm-up, 0.4 s after the overlay, 1.5 s after Escape);
/// the test of the loop shortens them.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Timing {
    /// Seconds after the launch before the first press: the start-up warm-up has finished.
    pub(crate) settle_secs: u64,
    /// Time from one press to the next (the card says 3 s apart).
    pub(crate) gap: Duration,
    /// How long a press waits for `overlay_first_frame`.
    pub(crate) overlay_wait: Duration,
    /// The pause between the overlay's first frame and the check of who is frontmost.
    pub(crate) after_overlay: Duration,
    /// The pause after Escape, so that the overlay is gone before the next press.
    pub(crate) after_escape: Duration,
}

impl Timing {
    /// The times of a real run.
    pub(crate) const REAL: Timing = Timing {
        settle_secs: 12,
        gap: Duration::from_secs(3),
        overlay_wait: Duration::from_secs(4),
        after_overlay: Duration::from_millis(400),
        after_escape: Duration::from_millis(1500),
    };
}

/// The waits of the release soak (RR-12 in real time; the test of the loop shortens them).
#[derive(Debug, Clone, Copy)]
pub(crate) struct SoakTiming {
    /// Seconds after the launch at which S0 is read.
    pub(crate) s0_secs: u64,
    /// Time after each capture.
    pub(crate) capture_gap: Duration,
    /// Time after a wake, and after a close.
    pub(crate) cycle_pause: Duration,
    /// Seconds between the last step and S0′.
    pub(crate) final_secs: u64,
    /// How long the footprint is read around the press of `peak-real` (RR-13: 6 s).
    pub(crate) peak_window: Duration,
    /// The time between two reads (about four a second).
    pub(crate) peak_interval: Duration,
}

impl SoakTiming {
    /// The times of RR-12.
    pub(crate) const REAL: SoakTiming = SoakTiming {
        s0_secs: 60,
        capture_gap: Duration::from_secs(4),
        cycle_pause: Duration::from_secs(2),
        final_secs: 90,
        peak_window: Duration::from_secs(6),
        peak_interval: Duration::from_millis(250),
    };
}

/// What `hotkey-real` takes from the command line.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HotkeyOptions {
    /// Press with the main window open (information only, decision D-02) instead of the tray state.
    pub(crate) window_open: bool,
    /// The waits.
    pub(crate) timing: Timing,
    /// The waits of the release soak.
    pub(crate) soak: SoakTiming,
}

impl Default for HotkeyOptions {
    fn default() -> HotkeyOptions {
        HotkeyOptions {
            window_open: false,
            timing: Timing::REAL,
            soak: SoakTiming::REAL,
        }
    }
}
/// The six marks of a hotkey capture, in the order the app writes them.
pub(crate) const CAPTURE_MARKS: [&str; 6] = [
    "hotkey_pressed",
    "hotkey_received",
    "grab_started",
    "grab_done",
    "overlay_window_created",
    "overlay_first_frame",
];

/// The marks of one press: the first mark of each name after the press, and every `overlay_window_created`.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Press {
    /// Milliseconds since the app began, by position in [`CAPTURE_MARKS`].
    pub(crate) at: [Option<f64>; 6],
    /// One window per display.
    pub(crate) windows_created: Vec<f64>,
}

/// The gaps of one press, in milliseconds.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Hops {
    /// pressed→received, received→grab_started, grab, done→window_created, created→first_frame.
    pub(crate) gaps: [f64; 5],
    /// pressed→first_frame.
    pub(crate) total: f64,
    /// pressed→the last `overlay_window_created` (the window of the last display).
    pub(crate) last_window: f64,
}

/// One line of a perf file, `[perf] +123.4ms name`: the milliseconds and the name; any other line is none.
fn parse_mark_line(line: &str) -> Option<(f64, &str)> {
    // The fixed start, then the number up to `ms`, then the name
    let rest = line.strip_prefix("[perf] +")?;
    let (number, name) = rest.split_once("ms ")?;
    Some((number.parse().ok()?, name.split_whitespace().next()?))
}

/// The presses in the text of a perf file: a press starts at each `hotkey_pressed`, and holds the first mark of each name after
/// it (the second `overlay_window_created` is the window of the second display, not a second event). Marks before the first
/// press belong to no press.
pub(crate) fn split_marks(text: &str) -> Vec<Press> {
    let mut presses: Vec<Press> = Vec::new();
    // Each line of the file is looked at once, in order
    for line in text.lines() {
        // Lines that are not marks (an empty line, a log line) are skipped
        let Some((at, name)) = parse_mark_line(line) else {
            continue;
        };
        // A new press begins at its own mark
        if name == CAPTURE_MARKS[0] {
            presses.push(Press::default());
        }
        // Marks of other names, and marks before the first press, are not part of a press
        let (Some(press), Some(index)) = (
            presses.last_mut(),
            CAPTURE_MARKS.iter().position(|mark| *mark == name),
        ) else {
            continue;
        };
        // The first mark of each name after the press is its time
        press.at[index].get_or_insert(at);
        // Every window is kept: the last one is the last display's
        if name == "overlay_window_created" {
            press.windows_created.push(at);
        }
    }
    presses
}

impl Press {
    /// T3e of the press: `hotkey_pressed` → `overlay_first_frame`.
    pub(crate) fn total(&self) -> Option<f64> {
        // Only these two marks are needed: a build from before card P-05 writes no others
        Some(self.at[5]? - self.at[0]?)
    }

    /// The gaps, when all six marks are there; a press that stopped half way has none (an unmeasured latency is not a number).
    pub(crate) fn hops(&self) -> Option<Hops> {
        // All six marks, or nothing
        let [pressed, received, started, done, created, frame] = self.at.map(|mark| mark);
        let (pressed, received, started, done, created, frame) =
            (pressed?, received?, started?, done?, created?, frame?);
        Some(Hops {
            gaps: [
                received - pressed,
                started - received,
                done - started,
                created - done,
                frame - created,
            ],
            total: frame - pressed,
            // The windows are in the order they were made; the largest time is the last display's
            last_window: self.windows_created.iter().copied().fold(created, f64::max) - pressed,
        })
    }
}

/// The pid of the frontmost application in the output of `lsappinfo list`: the entry whose header says `(in front)`, and the
/// `pid = N` line under that entry (not under the next one).
pub(crate) fn parse_frontmost(text: &str) -> Option<u32> {
    let mut in_front = false;
    // Walk the entries in the order `lsappinfo` prints them
    for line in text.lines() {
        let line = line.trim_start();
        // An entry header is `7) "Name" ASN:…:`; the marker is on the header of the frontmost entry
        let header = line
            .split_once(')')
            .is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        // An entry header starts a new entry
        if header {
            // The next entry begins: a front entry without a pid line has none
            if in_front {
                return None;
            }
            in_front = line.contains("(in front)");
            continue;
        }
        // The first pid line under the frontmost entry
        if in_front && let Some(rest) = line.strip_prefix("pid = ") {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

/// The number of normal windows (layer 0) on screen in the output of `winlist <pid>`. The toast and the overlays of the app live
/// on other layers and are not the windows a close is meant to remove; a window that is off screen does not count either. The
/// output ends with a `total=N onscreen=M` line, which tells a real answer from the usage text of a tool that did not run.
pub(crate) fn parse_winlist(text: &str) -> Option<usize> {
    // No summary line, no answer
    text.lines().find(|l| l.starts_with("total="))?;
    Some(
        text.lines()
            .filter(|l| l.starts_with("onscreen layer=0 "))
            .count(),
    )
}

/// The name of the metric that carries T3e (decision D-02): `T3e` only for the tray state with both displays on; one display or
/// an open window gives a number under its own name, which is information and not the gate.
pub(crate) fn t3e_metric_name(displays: usize, window_open: bool) -> &'static str {
    match (displays >= 2, window_open) {
        (true, false) => "T3e",
        (false, false) => "T3e_1display",
        (true, true) => "T3e_window_open",
        (false, true) => "T3e_window_open_1display",
    }
}
