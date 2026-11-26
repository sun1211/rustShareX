//! Device lists: DirectShow (Windows), AVFoundation (macOS) and PulseAudio sources (Linux).
//!
//! Original: `FFmpegCLIManager.GetDirectShowDevices`.
//! Ported from: `$TS packages/core/src/formats/ffmpeg/device-list-parser.ts`.

use std::sync::OnceLock;

use super::cached;

/// Video and audio device names of a DirectShow listing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaDevices {
    /// Video device names.
    pub video: Vec<String>,
    /// Audio device names.
    pub audio: Vec<String>,
}

/// A device with its avfoundation index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexedDevice {
    /// The index to pass to `-i`.
    pub index: u32,
    /// The device name as listed.
    pub name: String,
}

/// A PulseAudio source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PulseSource {
    /// Source name.
    pub name: String,
    /// True for `.monitor` loopbacks (system audio).
    pub is_monitor: bool,
}

/// Parses `-list_devices true -f dshow` output. Handles both the old layout (section headers) and the new one
/// (each line ends with `(video)` / `(audio)`).
pub fn parse_dshow_devices(output: &str) -> MediaDevices {
    static DEVICE: OnceLock<Option<regex::Regex>> = OnceLock::new();
    let mut devices = MediaDevices::default();
    let mut is_audio = false;
    // Matches `[dshow @ 0x…]  "Device name"` (and the newer `[in#0 @ 0x…]`) → the quoted name
    let Some(re) = cached(&DEVICE, r#"\[(?:dshow|in#0) @ \w+\] +"(.+)""#) else {
        return devices;
    };
    // Line by line, switching between video and audio sections
    for line in output.lines() {
        // Old layout: section headers switch between video and audio
        if line.contains("] DirectShow video devices") {
            is_audio = false;
            continue;
        }
        // Audio section header: following devices are audio
        if line.contains("] DirectShow audio devices") {
            is_audio = true;
            continue;
        }
        // Not a device line
        let Some(name) = re.captures(line).and_then(|c| c.get(1)) else {
            continue;
        };
        // "Alternative name" lines look like device paths in quotes; they are not devices
        if line.contains("Alternative name") {
            continue;
        }
        // New layout: each device line states its own kind
        if line.ends_with("\" (video)") {
            is_audio = false;
        } else if line.ends_with("\" (audio)") {
            is_audio = true;
        }
        // Push to the list of the current kind
        let target = if is_audio {
            &mut devices.audio
        } else {
            &mut devices.video
        };
        target.push(name.as_str().to_owned());
    }
    devices
}

/// Parses `-f avfoundation -list_devices true -i ""`: sections "AVFoundation video devices:" / "audio devices:".
pub fn parse_avfoundation_devices(output: &str) -> (Vec<IndexedDevice>, Vec<IndexedDevice>) {
    static HEADER_V: OnceLock<Option<regex::Regex>> = OnceLock::new();
    static HEADER_A: OnceLock<Option<regex::Regex>> = OnceLock::new();
    static ENTRY: OnceLock<Option<regex::Regex>> = OnceLock::new();
    let (mut video, mut audio) = (Vec::new(), Vec::new());
    // Section headers (any case) tell which list the following "[index] name" lines belong to
    let (Some(head_v), Some(head_a)) = (
        cached(&HEADER_V, r"(?i)AVFoundation video devices"),
        cached(&HEADER_A, r"(?i)AVFoundation audio devices"),
    ) else {
        // The patterns are constants, so this cannot happen; degrade to "no devices"
        return (video, audio);
    };
    // Matches "[0] Capture screen 0" → index and name
    let Some(entry) = cached(&ENTRY, r"\[(\d+)\]\s+(.+)$") else {
        // Constant pattern: cannot fail; degrade to "no devices"
        return (video, audio);
    };
    // true = video section, false = audio section, None = before any header
    let mut section: Option<bool> = None;
    // Walk the listing once, switching section on each header
    for line in output.lines() {
        // Header lines start a section; devices follow
        if head_v.is_match(line) {
            section = Some(true);
            continue;
        }
        // Audio header: the same, for the audio list
        if head_a.is_match(line) {
            section = Some(false);
            continue;
        }
        // Device lines are prefixed "[AVFoundation indev @ 0x…]", which also keeps unrelated "[in#0 @ …]" noise out
        let (Some(is_video), true) = (section, line.contains("AVFoundation")) else {
            continue;
        };
        // A line without "[index] name" is not a device
        let Some(caps) = entry.captures(line) else {
            continue;
        };
        // An index too large for u32 is not a device
        let (Some(index), Some(name)) = (caps.get(1).and_then(|m| m.as_str().parse().ok()), caps.get(2))
        else {
            continue;
        };
        let device = IndexedDevice {
            index,
            name: name.as_str().trim().to_owned(),
        };
        // Video and audio devices are listed separately
        if is_video {
            video.push(device);
        } else {
            audio.push(device);
        }
    }
    (video, audio)
}

/// avfoundation lists cameras before screens ("Capture screen N"), so a screen's device index shifts with the number
/// of attached cameras; resolve it by name instead of assuming 1 (spike S3, macOS 27 / FFmpeg 8.1.2).
pub fn find_avfoundation_screen_index(video: &[IndexedDevice], display_number: u32) -> Option<u32> {
    let wanted = format!("Capture screen {display_number}");
    video.iter().find(|d| d.name == wanted).map(|d| d.index)
}

/// Linux `pactl list short sources`: "index<TAB>name<TAB>module<TAB>format<TAB>state". Monitors are loopbacks.
pub fn parse_pulse_sources(output: &str) -> Vec<PulseSource> {
    output
        .lines()
        // One source per line, tab separated; the name is the second column
        .filter_map(|line| line.split('\t').nth(1))
        // A line without a name is not a source
        .filter(|name| !name.is_empty())
        // ".monitor" marks a system-audio loopback
        .map(|name| PulseSource {
            name: name.to_owned(),
            is_monitor: name.ends_with(".monitor"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(index: u32, name: &str) -> IndexedDevice {
        IndexedDevice {
            index,
            name: name.to_owned(),
        }
    }

    /// Covers: [F-REC-14]
    #[test]
    fn parses_the_old_dshow_layout() {
        // Ported: parsers.test.ts "devices › parses the old dshow layout"
        let out = [
            "[dshow @ 0000] DirectShow video devices (some may be both video and audio devices)",
            "[dshow @ 0000]  \"Integrated Camera\"",
            "[dshow @ 0000]     Alternative name \"@device_pnp_x\"",
            "[dshow @ 0000] DirectShow audio devices",
            "[dshow @ 0000]  \"Microphone (Realtek)\"",
        ]
        .join("\n");
        let devices = parse_dshow_devices(&out);
        assert_eq!(devices.video, ["Integrated Camera"]);
        assert_eq!(devices.audio, ["Microphone (Realtek)"]);
    }

    /// Covers: [F-REC-14]
    #[test]
    fn parses_the_new_dshow_layout_with_suffixes() {
        // Ported: parsers.test.ts "devices › parses the new dshow layout with (video)/(audio) suffixes"
        let out = [
            "[in#0 @ 0000] \"Cam\" (video)",
            "[in#0 @ 0000] \"Mic\" (audio)",
            "[in#0 @ 0000] \"Both\" (audio, video)",
        ]
        .join("\n");
        let devices = parse_dshow_devices(&out);
        assert!(devices.video.contains(&"Cam".to_owned()));
        assert!(devices.audio.contains(&"Mic".to_owned()));
    }

    /// Covers: [F-REC-14]
    #[test]
    fn parses_avfoundation() {
        // Ported: parsers.test.ts "devices › parses avfoundation"
        let out = [
            "[AVFoundation indev @ 0x1] AVFoundation video devices:",
            "[AVFoundation indev @ 0x1] [0] FaceTime HD Camera",
            "[AVFoundation indev @ 0x1] [1] Capture screen 0",
            "[AVFoundation indev @ 0x1] AVFoundation audio devices:",
            "[AVFoundation indev @ 0x1] [0] MacBook Pro Microphone",
        ]
        .join("\n");
        let (video, audio) = parse_avfoundation_devices(&out);
        assert_eq!(video, [dev(0, "FaceTime HD Camera"), dev(1, "Capture screen 0")]);
        assert_eq!(audio, [dev(0, "MacBook Pro Microphone")]);
    }

    /// Covers: [F-REC-14]
    #[test]
    fn resolves_the_screen_index_by_name_when_a_camera_precedes_the_screens() {
        // Ported: parsers.test.ts "devices › resolves the screen index by name…" (real macOS 27 / FFmpeg 8.1.2 output)
        let out = [
            "[AVFoundation indev @ 0x79dd014140] AVFoundation video devices:",
            "[AVFoundation indev @ 0x79dd014140] [0] USB Camera VID:1133 PID:2085",
            "[AVFoundation indev @ 0x79dd014140] [1] Capture screen 0",
            "[AVFoundation indev @ 0x79dd014140] [2] Capture screen 1",
            "[AVFoundation indev @ 0x79dd014140] AVFoundation audio devices:",
            "[AVFoundation indev @ 0x79dd014140] [0] Microphone",
            "[in#0 @ 0x79dd014000] Error opening input: Input/output error",
        ]
        .join("\n");
        let (video, audio) = parse_avfoundation_devices(&out);
        assert_eq!(find_avfoundation_screen_index(&video, 1), Some(2));
        assert_eq!(find_avfoundation_screen_index(&video, 5), None);
        assert_eq!(audio, [dev(0, "Microphone")]);
    }

    /// Covers: [F-REC-14]
    #[test]
    fn parses_pulse_sources_and_flags_monitors() {
        // Ported: parsers.test.ts "devices › parses pulse sources and flags monitors"
        let out = "0\talsa_output.pci.monitor\tmodule-alsa-card.c\ts16le 2ch 44100Hz\tRUNNING\n1\talsa_input.usb\tmodule\ts16le\tIDLE\n";
        assert_eq!(
            parse_pulse_sources(out),
            [
                PulseSource {
                    name: "alsa_output.pci.monitor".to_owned(),
                    is_monitor: true
                },
                PulseSource {
                    name: "alsa_input.usb".to_owned(),
                    is_monitor: false
                },
            ]
        );
    }

    /// Covers: [F-REC-14]
    #[test]
    fn empty_and_hostile_listings_give_nothing() {
        // Edge: empty text, lines without a name column, an index beyond u32, devices before any header
        assert_eq!(parse_dshow_devices(""), MediaDevices::default());
        assert!(parse_pulse_sources("").is_empty());
        assert!(parse_pulse_sources("no tabs\n7\t\n").is_empty());
        let (video, audio) = parse_avfoundation_devices(
            "[AVFoundation indev @ 0x1] [0] Early\n[AVFoundation indev @ 0x1] AVFoundation video devices:\n[AVFoundation indev @ 0x1] [99999999999] Huge\n",
        );
        assert!(video.is_empty() && audio.is_empty());
    }
}
