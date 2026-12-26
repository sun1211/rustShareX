//! `MediaDevices` on Linux: the sources of PulseAudio or PipeWire (`pactl`) and the video nodes of the kernel (R8-02).
//!
//! Original: `FFmpegHelper.GetDShowDevices`. The ids are what FFmpeg opens: a source name for `-f pulse`, a node for `-f v4l2`.

use super::LinuxPlatform;
use crate::error::PlatformResult;
use crate::media::{MediaDevice, MediaDevices};
use std::process::{Command, Stdio};

/// The audio sources as (microphones, loopbacks) from the table `pactl list short sources` prints.
fn sources_of(table: &str) -> (Vec<MediaDevice>, Vec<MediaDevice>) {
    // Columns are separated by tabs: number, name, driver, format, state
    table
        .lines()
        .filter_map(|line| line.split('\t').nth(1))
        .filter(|name| !name.is_empty())
        .map(|name| MediaDevice {
            id: name.to_owned(),
            name: name.to_owned(),
        })
        // The server names the source that repeats an output after it
        .partition(|source| !source.name.ends_with(".monitor"))
}

/// The sources now; none when no sound server answers.
fn sources() -> (Vec<MediaDevice>, Vec<MediaDevice>) {
    let output = Command::new("pactl")
        .args(["list", "short", "sources"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match output {
        Ok(output) if output.status.success() => sources_of(&String::from_utf8_lossy(&output.stdout)),
        // Not installed, or the server does not run: a machine without sound
        Ok(_) | Err(_) => (Vec::new(), Vec::new()),
    }
}

/// The number of a video node name (`video0`), `None` for any other name.
fn node_number(name: &str) -> Option<u32> {
    let digits = name.strip_prefix("video")?;
    // `parse` alone would accept a plus sign
    if digits.bytes().all(|b| b.is_ascii_digit()) {
        digits.parse().ok()
    } else {
        None
    }
}

impl MediaDevices for LinuxPlatform {
    fn audio_inputs(&self) -> PlatformResult<Vec<MediaDevice>> {
        Ok(sources().0)
    }

    fn loopback_devices(&self) -> PlatformResult<Vec<MediaDevice>> {
        Ok(sources().1)
    }

    fn cameras(&self) -> PlatformResult<Vec<MediaDevice>> {
        // An unreadable /dev (a sandbox) means no cameras
        let mut numbers: Vec<u32> = std::fs::read_dir("/dev")
            .into_iter()
            .flatten()
            .filter_map(|entry| node_number(&entry.ok()?.file_name().to_string_lossy()))
            .collect();
        numbers.sort_unstable();
        Ok(numbers
            .into_iter()
            .map(|number| {
                let id = format!("/dev/video{number}");
                // The kernel keeps the name of the device; without it the node itself is shown
                let name = std::fs::read_to_string(format!("/sys/class/video4linux/video{number}/name"))
                    .map(|name| name.trim().to_owned())
                    .ok()
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| id.clone());
                MediaDevice { id, name }
            })
            .collect())
    }

    fn refresh(&self) -> PlatformResult<()> {
        // Nothing is kept: every call asks again
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{node_number, sources_of};

    /// Covers: [F-REC-17] the table of `pactl` splits into microphones and monitors; other lines are left out.
    #[test]
    fn sources_split_into_microphones_and_monitors() {
        // Two real lines of `pactl`, one that is no source, and an empty one
        let table = "0\talsa_output.pci.monitor\tmodule-alsa-card.c\ts16le 2ch 48000Hz\tSUSPENDED\n\
                     1\talsa_input.pci\tmodule-alsa-card.c\ts16le 2ch 48000Hz\tRUNNING\nnoise\n\n";
        let (inputs, monitors) = sources_of(table);
        assert_eq!(inputs.len(), 1);
        assert_eq!(inputs[0].id, "alsa_input.pci");
        assert_eq!(monitors.len(), 1);
        assert_eq!(monitors[0].id, "alsa_output.pci.monitor");
    }

    /// Covers: [F-REC-17] only `video` and a number is a camera node.
    #[test]
    fn camera_nodes_are_numbered() {
        assert_eq!(node_number("video12"), Some(12));
        assert_eq!(
            ["video", "video-1", "video+1", "videoa", "audio0"].map(node_number),
            [None; 5]
        );
    }
}
