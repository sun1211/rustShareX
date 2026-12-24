//! The extra inputs of a screen recording: which FFmpeg inputs carry system audio, the microphone and the camera on
//! each OS, built from the task settings and the device catalog. A source that cannot be found is left out instead of
//! failing the recording.
//!
//! Ported from: `$TS features/recording/extras.ts`.

use crate::devices::{CatalogDevice, DeviceCatalog, StoredDeviceStatus, resolve_stored_device};
use crate::setup_bar::SetupCapture;
use sx_contracts::os::Os;
use sx_ffmpeg::camera::{CameraOverlay, CameraOverlayPosition, CameraOverlayShape};
use sx_ffmpeg::mix::{ExtraAudioInput, PCM_PIPE_ARGS};
use sx_ffmpeg::recording::RecordingExtras;

/// The capture settings the extras read.
#[derive(Clone, Debug, PartialEq)]
pub struct ExtrasSettings {
    /// Record system audio.
    pub system_audio: bool,
    /// Stored system-audio device id.
    pub system_audio_device_id: String,
    /// System-audio gain.
    pub system_audio_gain: f64,
    /// Record the microphone.
    pub microphone: bool,
    /// Stored microphone id.
    pub microphone_device_id: String,
    /// Microphone gain.
    pub microphone_gain: f64,
    /// Record the camera.
    pub camera: bool,
    /// Stored camera id.
    pub camera_device_id: String,
    /// Settings value such as `Size1280x720`.
    pub camera_resolution: String,
    /// Camera frame rate.
    pub camera_fps: u32,
    /// Corner name.
    pub camera_position: String,
    /// Shape name.
    pub camera_shape: String,
    /// Overlay width in percent of the capture.
    pub camera_width_percent: f64,
    /// Margin in pixels.
    pub camera_margin: f64,
}

impl From<&SetupCapture> for ExtrasSettings {
    fn from(settings: &SetupCapture) -> Self {
        Self {
            system_audio: settings.system_audio,
            system_audio_device_id: settings.system_audio_device_id.clone(),
            system_audio_gain: settings.system_audio_gain,
            microphone: settings.microphone,
            microphone_device_id: settings.microphone_device_id.clone(),
            microphone_gain: settings.microphone_gain,
            camera: settings.camera,
            camera_device_id: settings.camera_device_id.clone(),
            camera_resolution: settings.camera_resolution.clone(),
            camera_fps: u32::try_from(settings.camera_fps).unwrap_or(30),
            camera_position: settings.camera_position.clone(),
            camera_shape: settings.camera_shape.clone(),
            camera_width_percent: settings.camera_width_percent as f64,
            camera_margin: settings.camera_margin as f64,
        }
    }
}

/// `Size1280x720` → `1280x720`; anything else → `1280x720`.
pub fn camera_size(resolution: &str) -> String {
    // Take the trailing digits "x" digits
    let tail_start = resolution
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_digit() || *c == 'x')
        .last()
        .map(|(i, _)| i);
    // The candidate must be a number, an x and a number
    match tail_start.map(|i| &resolution[i..]) {
        Some(t) if matches!(t.split_once('x'), Some((w, h)) if !w.is_empty() && !h.is_empty() && !h.contains('x')) => {
            t.to_owned()
        }
        _ => "1280x720".to_owned(),
    }
}

/// The FFmpeg input arguments that capture an audio device on a platform.
pub fn audio_input_args(platform: Os, device_id: &str) -> Vec<String> {
    // Each OS has its own audio capture device and input name
    let (format, input) = match platform {
        Os::Windows => ("dshow", format!("audio={device_id}")),
        Os::Macos => ("avfoundation", format!("none:{device_id}")),
        Os::Linux => ("pulse", device_id.to_owned()),
    };
    ["-f", format, "-i", &input]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
}

/// The FFmpeg input arguments that capture a camera.
pub fn camera_input_args(platform: Os, device_id: &str, size: &str, fps: u32) -> Vec<String> {
    // Each OS has its own camera capture device and input name
    let (format, input) = match platform {
        Os::Windows => ("dshow", format!("video={device_id}")),
        Os::Macos => ("avfoundation", format!("{device_id}:none")),
        Os::Linux => ("v4l2", device_id.to_owned()),
    };
    [
        "-f",
        format,
        "-framerate",
        &fps.to_string(),
        "-video_size",
        size,
        "-i",
        &input,
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect()
}

/// The stored device when attached, else the first of the list (the OS default), else nothing.
fn pick_device(devices: &[CatalogDevice], stored: &str) -> Option<CatalogDevice> {
    // A found device wins; default, missing and inert ids fall back to the first attached device
    resolve_stored_device(devices, stored)
        .device
        .or_else(|| devices.first().cloned())
}

/// The sources a recording was asked for but goes on without.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeftOut {
    /// The sound of the computer.
    pub system_audio: bool,
    /// The microphone.
    pub microphone: bool,
    /// The camera.
    pub camera: bool,
    /// Not a source: the pill of the Studio cannot be kept out of the video.
    pub pill_shows: bool,
}

impl LeftOut {
    /// Something is missing.
    pub fn any(self) -> bool {
        self.system_audio || self.microphone || self.camera || self.pill_shows
    }
}

/// Which of the wanted sources no device can deliver: the chosen one is gone, or there is none at all. The Studio never
/// records another device than the chosen one; [`build_recording_extras`] takes the first one instead.
pub fn left_out(settings: &ExtrasSettings, catalog: Option<&DeviceCatalog>) -> LeftOut {
    // Wanted, but its device is gone or there is none at all
    let gone = |wanted: bool, devices: Option<&Vec<CatalogDevice>>, stored: &str| {
        let devices = devices.map(Vec::as_slice).unwrap_or_default();
        let missing = resolve_stored_device(devices, stored).status == StoredDeviceStatus::Missing;
        wanted && (missing || devices.is_empty())
    };
    LeftOut {
        system_audio: gone(
            settings.system_audio,
            catalog.map(|c| &c.system_audio),
            &settings.system_audio_device_id,
        ),
        microphone: gone(
            settings.microphone,
            catalog.map(|c| &c.microphones),
            &settings.microphone_device_id,
        ),
        camera: gone(
            settings.camera,
            catalog.map(|c| &c.cameras),
            &settings.camera_device_id,
        ),
        pill_shows: false,
    }
}

/// The extras for the settings, `None` when none apply. `system_audio_pipe` says the OS helper can feed PCM on stdin.
pub fn build_recording_extras(
    settings: &ExtrasSettings,
    catalog: Option<&DeviceCatalog>,
    platform: Os,
    system_audio_pipe: bool,
) -> Option<RecordingExtras> {
    // Without a device list nothing can be found
    let catalog = catalog?;
    let mut audio: Vec<ExtraAudioInput> = Vec::new();
    let chosen = settings
        .system_audio
        .then(|| resolve_stored_device(&catalog.system_audio, &settings.system_audio_device_id));
    // System audio first in the mix order: a chosen device, else the OS helper's PCM pipe, else the first loopback device
    if let Some(chosen) = &chosen {
        let gain = settings.system_audio_gain;
        // A device the user chose wins
        if let Some(device) = &chosen.device {
            audio.push(ExtraAudioInput {
                input_args: audio_input_args(platform, &device.id),
                gain,
            });
        } else if system_audio_pipe {
            // The OS helper's PCM pipe
            audio.push(ExtraAudioInput {
                input_args: PCM_PIPE_ARGS.iter().map(|s| (*s).to_owned()).collect(),
                gain,
            });
        } else if let Some(first) = catalog.system_audio.first() {
            // The first loopback device
            audio.push(ExtraAudioInput {
                input_args: audio_input_args(platform, &first.id),
                gain,
            });
        }
    }
    // Then the microphone
    let microphone = settings
        .microphone
        .then(|| pick_device(&catalog.microphones, &settings.microphone_device_id))
        .flatten();
    // A microphone was found
    if let Some(mic) = microphone {
        audio.push(ExtraAudioInput {
            input_args: audio_input_args(platform, &mic.id),
            gain: settings.microphone_gain,
        });
    }
    let camera_device = settings
        .camera
        .then(|| pick_device(&catalog.cameras, &settings.camera_device_id))
        .flatten();
    // The camera becomes an overlay; macOS addresses it by index
    let camera = camera_device.map(|device| {
        // avfoundation takes an index, the others the id
        let id = if platform == Os::Macos {
            device.index.unwrap_or(0).to_string()
        } else {
            device.id.clone()
        };
        CameraOverlay {
            input_args: camera_input_args(
                platform,
                &id,
                &camera_size(&settings.camera_resolution),
                settings.camera_fps,
            ),
            position: CameraOverlayPosition::from_name(&settings.camera_position),
            shape: CameraOverlayShape::from_name(&settings.camera_shape),
            width_percent: settings.camera_width_percent,
            margin: settings.camera_margin,
        }
    });
    // Nothing found: no extras at all
    if audio.is_empty() && camera.is_none() {
        return None;
    }
    Some(RecordingExtras { audio, camera })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devices::{DeviceListings, build_device_catalog};

    fn settings() -> ExtrasSettings {
        ExtrasSettings {
            system_audio: true,
            system_audio_device_id: String::new(),
            system_audio_gain: 1.0,
            microphone: false,
            microphone_device_id: String::new(),
            microphone_gain: 1.0,
            camera: false,
            camera_device_id: String::new(),
            camera_resolution: "Size1280x720".into(),
            camera_fps: 30,
            camera_position: "BottomRight".into(),
            camera_shape: "Rectangle".into(),
            camera_width_percent: 20.0,
            camera_margin: 10.0,
        }
    }

    fn linux() -> DeviceCatalog {
        let pulse = "0\tout.monitor\tm\tf\ts\n1\tmic0\tm\tf\ts\n2\tmic1\tm\tf\ts\n";
        build_device_catalog(
            Os::Linux,
            &DeviceListings {
                pulse: Some(pulse.into()),
                v4l2_nodes: vec!["/dev/video0".into()],
                ..Default::default()
            },
        )
    }

    fn last_args(e: &Option<RecordingExtras>) -> Vec<String> {
        e.as_ref()
            .map(|x| {
                x.audio
                    .iter()
                    .filter_map(|a| a.input_args.last().cloned())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Covers: [F-REC-18]
    #[test]
    fn system_audio_uses_the_first_loopback_and_mic_and_camera_are_off() {
        // Ported: extras.test.ts "system audio is on by default and uses the first loopback source"
        let e = build_recording_extras(&settings(), Some(&linux()), Os::Linux, false);
        let audio = e.as_ref().map(|x| x.audio.clone()).unwrap_or_default();
        assert_eq!(
            audio,
            vec![ExtraAudioInput {
                input_args: ["-f", "pulse", "-i", "out.monitor"].map(String::from).to_vec(),
                gain: 1.0
            }]
        );
        assert!(e.is_some_and(|x| x.camera.is_none()));
    }

    /// Covers: [F-REC-18]
    #[test]
    fn the_microphone_follows_system_audio_and_gains_travel_along() {
        let s = ExtrasSettings {
            microphone: true,
            microphone_device_id: "mic1".into(),
            microphone_gain: 0.5,
            ..settings()
        };
        let e = build_recording_extras(&s, Some(&linux()), Os::Linux, false);
        assert_eq!(last_args(&e), ["out.monitor", "mic1"]);
        assert_eq!(e.map(|x| x.audio[1].gain), Some(0.5));
    }

    /// Covers: [F-REC-18], [F-REC-19]
    #[test]
    fn a_missing_or_native_id_falls_back_to_the_first_device() {
        // A stored id that is gone, and one of the native recorder, both pick mic0
        let base = ExtrasSettings {
            system_audio: false,
            microphone: true,
            ..settings()
        };
        let missing = ExtrasSettings {
            microphone_device_id: "gone".into(),
            ..base.clone()
        };
        assert_eq!(
            last_args(&build_recording_extras(
                &missing,
                Some(&linux()),
                Os::Linux,
                false
            )),
            ["mic0"]
        );
        let native = ExtrasSettings {
            microphone_device_id: "{0.0.1.00000000}.{8f6b9a3c-1111-2222-3333-444455556666}".into(),
            ..base
        };
        assert_eq!(
            last_args(&build_recording_extras(&native, Some(&linux()), Os::Linux, false)),
            ["mic0"]
        );
    }

    /// U-U08-1: a chosen device that is gone and a kind without any device are left out, everything else is there.
    /// Covers: [F-RL-REC-12]
    #[test]
    fn missing_sources_are_named() {
        let wanted = ExtrasSettings {
            microphone: true,
            microphone_device_id: "gone".into(),
            camera: true,
            ..settings()
        };
        let mic = LeftOut {
            microphone: true,
            ..LeftOut::default()
        };
        assert_eq!(left_out(&wanted, Some(&linux())), mic);
        // The default microphone is attached
        let default = ExtrasSettings {
            microphone_device_id: String::new(),
            ..wanted.clone()
        };
        assert!(!left_out(&default, Some(&linux())).any());
        // Nobody could list the devices; what was not asked for is not missing
        let unlisted = left_out(
            &ExtrasSettings {
                camera: false,
                ..wanted
            },
            None,
        );
        assert_eq!(
            (unlisted.system_audio, unlisted.microphone, unlisted.camera),
            (true, true, false)
        );
    }

    /// Covers: [F-REC-19]
    #[test]
    fn the_camera_becomes_an_overlay() {
        let s = ExtrasSettings {
            system_audio: false,
            camera: true,
            camera_resolution: "Size1920x1080".into(),
            camera_fps: 24,
            camera_position: "TopLeft".into(),
            camera_shape: "Circle".into(),
            camera_width_percent: 15.0,
            camera_margin: 12.0,
            ..settings()
        };
        let camera = build_recording_extras(&s, Some(&linux()), Os::Linux, false).and_then(|e| e.camera);
        assert_eq!(
            camera,
            Some(CameraOverlay {
                input_args: [
                    "-f",
                    "v4l2",
                    "-framerate",
                    "24",
                    "-video_size",
                    "1920x1080",
                    "-i",
                    "/dev/video0"
                ]
                .map(String::from)
                .to_vec(),
                position: CameraOverlayPosition::TopLeft,
                shape: CameraOverlayShape::Circle,
                width_percent: 15.0,
                margin: 12.0,
            })
        );
    }

    /// Covers: [F-REC-18], [F-REC-19]
    #[test]
    fn nothing_attached_or_no_catalog_gives_no_extras() {
        let empty = build_device_catalog(Os::Linux, &DeviceListings::default());
        assert_eq!(
            build_recording_extras(
                &ExtrasSettings {
                    microphone: true,
                    ..settings()
                },
                Some(&empty),
                Os::Linux,
                false
            ),
            None
        );
        assert_eq!(build_recording_extras(&settings(), None, Os::Linux, false), None);
        assert_eq!(
            build_recording_extras(
                &ExtrasSettings {
                    system_audio: false,
                    ..settings()
                },
                Some(&linux()),
                Os::Linux,
                false
            ),
            None
        );
        // The PCM pipe stands in when the loopback device is not chosen but the helper is there
        let piped = build_recording_extras(&settings(), Some(&empty), Os::Linux, true);
        assert_eq!(piped.map(|e| e.audio.len()), Some(1));
    }

    /// Covers: [F-REC-18], [F-REC-19]
    #[test]
    fn inputs_per_os() {
        // Ported: extras.test.ts "inputs per OS: DirectShow names, avfoundation indexes for cameras and names for audio"
        assert_eq!(
            audio_input_args(Os::Windows, "Mic"),
            ["-f", "dshow", "-i", "audio=Mic"]
        );
        assert_eq!(
            audio_input_args(Os::Macos, "BlackHole 2ch"),
            ["-f", "avfoundation", "-i", "none:BlackHole 2ch"]
        );
        assert_eq!(
            camera_input_args(Os::Windows, "Cam", "640x480", 30),
            [
                "-f",
                "dshow",
                "-framerate",
                "30",
                "-video_size",
                "640x480",
                "-i",
                "video=Cam"
            ]
        );
        assert_eq!(
            camera_input_args(Os::Macos, "0", "1280x720", 30)
                .last()
                .map(String::as_str),
            Some("0:none")
        );
        let text = "[AVFoundation indev @ 0x1] AVFoundation video devices:\n[AVFoundation indev @ 0x1] [0] FaceTime HD Camera\n[AVFoundation indev @ 0x1] AVFoundation audio devices:\n";
        let mac = build_device_catalog(
            Os::Macos,
            &DeviceListings {
                avfoundation: Some(text.into()),
                ..Default::default()
            },
        );
        let s = ExtrasSettings {
            system_audio: false,
            camera: true,
            ..settings()
        };
        let cam = build_recording_extras(&s, Some(&mac), Os::Macos, false).and_then(|e| e.camera);
        assert_eq!(
            cam.and_then(|c| c.input_args.last().cloned()).as_deref(),
            Some("0:none")
        );
        assert_eq!(
            [camera_size("Size640x480"), camera_size("weird"), camera_size("")],
            ["640x480", "1280x720", "1280x720"]
        );
    }
}
