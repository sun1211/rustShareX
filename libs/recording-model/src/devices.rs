//! The media device catalog: microphones, system-audio sources, cameras and screens per OS, built from the listings
//! FFmpeg and the OS print, with stable ids and the legacy source mapping.
//!
//! Original: `DirectShowDevices`, `AudioCaptureDevices`, `CameraCaptureDevices`. Ported from: `$TS features/recording/devices.ts`.

use sx_contracts::os::Os;
use sx_ffmpeg::parse::devices::{parse_avfoundation_devices, parse_dshow_devices, parse_pulse_sources};

/// The kind of a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaDeviceKind {
    /// A microphone.
    Microphone,
    /// A system-audio (loopback) source.
    SystemAudio,
    /// A camera.
    Camera,
    /// A screen.
    Screen,
}

/// One device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogDevice {
    /// What is stored in settings and given to FFmpeg: the device name (Windows, macOS) or the source name (Linux).
    pub id: String,
    /// What the user sees.
    pub name: String,
    /// The kind.
    pub kind: MediaDeviceKind,
    /// avfoundation index at listing time (indexes shift, so recordings resolve by name again).
    pub index: Option<u32>,
}

/// All devices of a platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceCatalog {
    /// The platform.
    pub platform: Os,
    /// Microphones.
    pub microphones: Vec<CatalogDevice>,
    /// System-audio sources.
    pub system_audio: Vec<CatalogDevice>,
    /// Cameras.
    pub cameras: Vec<CatalogDevice>,
    /// Screens.
    pub screens: Vec<CatalogDevice>,
}

/// The raw text each OS prints; whatever the OS did not provide stays `None`.
#[derive(Clone, Debug, Default)]
pub struct DeviceListings {
    /// `ffmpeg -list_devices true -f dshow -i dummy` output.
    pub dshow: Option<String>,
    /// `ffmpeg -f avfoundation -list_devices true -i ""` output.
    pub avfoundation: Option<String>,
    /// `pactl list short sources` output.
    pub pulse: Option<String>,
    /// `/dev/video*` nodes.
    pub v4l2_nodes: Vec<String>,
}

/// DirectShow names that loop the system sound back (case-insensitive).
fn is_windows_loopback(name: &str) -> bool {
    let n = name.to_lowercase();
    ["virtual-audio-capturer", "stereo mix", "what u hear", "loopback"]
        .iter()
        .any(|k| n.contains(k))
}

/// macOS virtual devices that route system audio (case-insensitive).
fn is_mac_loopback(name: &str) -> bool {
    let n = name.to_lowercase();
    [
        "blackhole",
        "soundflower",
        "loopback",
        "aggregate",
        "multi-output",
    ]
    .iter()
    .any(|k| n.contains(k))
}

/// "Capture screen N" (screens are listed next to the cameras on macOS).
fn is_mac_screen(name: &str) -> bool {
    // The prefix and then only digits
    name.strip_prefix("Capture screen ")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// A device without an index.
fn device(name: &str, kind: MediaDeviceKind, index: Option<u32>) -> CatalogDevice {
    CatalogDevice {
        id: name.to_owned(),
        name: name.to_owned(),
        kind,
        index,
    }
}

/// Builds the catalog for a platform from its listings.
pub fn build_device_catalog(platform: Os, listings: &DeviceListings) -> DeviceCatalog {
    let mut catalog = DeviceCatalog {
        platform,
        microphones: vec![],
        system_audio: vec![],
        cameras: vec![],
        screens: vec![],
    };
    // Each OS lists its devices differently
    match platform {
        Os::Windows => {
            let devices = parse_dshow_devices(listings.dshow.as_deref().unwrap_or(""));
            // Audio devices split into loopbacks and microphones by name
            for name in &devices.audio {
                // Loopback names are system audio
                if is_windows_loopback(name) {
                    catalog
                        .system_audio
                        .push(device(name, MediaDeviceKind::SystemAudio, None));
                } else {
                    catalog
                        .microphones
                        .push(device(name, MediaDeviceKind::Microphone, None));
                }
            }
            catalog.cameras = devices
                .video
                .iter()
                .map(|n| device(n, MediaDeviceKind::Camera, None))
                .collect();
        }
        Os::Macos => {
            let (video, audio) = parse_avfoundation_devices(listings.avfoundation.as_deref().unwrap_or(""));
            // Audio devices split into routing drivers and microphones by name
            for d in &audio {
                // Routing drivers are system audio
                if is_mac_loopback(&d.name) {
                    catalog
                        .system_audio
                        .push(device(&d.name, MediaDeviceKind::SystemAudio, Some(d.index)));
                } else {
                    catalog
                        .microphones
                        .push(device(&d.name, MediaDeviceKind::Microphone, Some(d.index)));
                }
            }
            // Video devices are screens or cameras
            for d in &video {
                // "Capture screen N" is a screen
                if is_mac_screen(&d.name) {
                    catalog
                        .screens
                        .push(device(&d.name, MediaDeviceKind::Screen, Some(d.index)));
                } else {
                    catalog
                        .cameras
                        .push(device(&d.name, MediaDeviceKind::Camera, Some(d.index)));
                }
            }
        }
        Os::Linux => {
            // Monitors loop the system sound back; the other sources are real inputs
            for s in parse_pulse_sources(listings.pulse.as_deref().unwrap_or("")) {
                // Monitors are system audio
                if s.is_monitor {
                    catalog
                        .system_audio
                        .push(device(&s.name, MediaDeviceKind::SystemAudio, None));
                } else {
                    catalog
                        .microphones
                        .push(device(&s.name, MediaDeviceKind::Microphone, None));
                }
            }
            catalog.cameras = listings
                .v4l2_nodes
                .iter()
                .map(|n| device(n, MediaDeviceKind::Camera, None))
                .collect();
        }
    }
    catalog
}

/// How a stored device id resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoredDeviceStatus {
    /// The stored id is in the catalog.
    Found,
    /// Nothing is stored: the system default is used.
    Default,
    /// A name that is not attached any more: the default is used and the user is told.
    Missing,
    /// An id of the native recorder (WASAPI / PnP): kept as it is, never used.
    Inert,
}

/// A resolved device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedDevice {
    /// The status.
    pub status: StoredDeviceStatus,
    /// The device when found.
    pub device: Option<CatalogDevice>,
}

/// WASAPI endpoint ids (`{0.0.1.00000000}.{guid}`) and PnP paths (`@device_pnp_...`) of the original's native recorder.
fn is_native_device_id(id: &str) -> bool {
    let lower = id.to_lowercase();
    // PnP / software / camera-manager device paths
    let pnp = ["@device_pnp_", "@device_sw_", "@device_cm_"]
        .iter()
        .any(|p| lower.starts_with(p));
    // `{a.b.c.d}.{guid}`: four dot-separated numbers, then a braced guid of hex digits and dashes
    let endpoint = lower
        .strip_prefix('{')
        .and_then(|rest| rest.split_once("}.{"))
        .and_then(|(numbers, guid)| Some((numbers, guid.strip_suffix('}')?)))
        .is_some_and(|(numbers, guid)| {
            let parts: Vec<&str> = numbers.split('.').collect();
            parts.len() == 4
                && parts
                    .iter()
                    .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
                && !guid.is_empty()
                && guid.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
        });
    pnp || endpoint
}

/// Finds the device a stored id names (case-insensitive, like DirectShow lookups).
pub fn resolve_stored_device(devices: &[CatalogDevice], stored_id: &str) -> ResolvedDevice {
    // 1. Nothing stored: the default device
    if stored_id.trim().is_empty() {
        return ResolvedDevice {
            status: StoredDeviceStatus::Default,
            device: None,
        };
    }
    // 2. Ids of the native recorder cannot be matched by name; they stay in the settings but are not used
    if is_native_device_id(stored_id) {
        return ResolvedDevice {
            status: StoredDeviceStatus::Inert,
            device: None,
        };
    }
    // 3. A name match
    match devices
        .iter()
        .find(|d| d.id.to_lowercase() == stored_id.to_lowercase())
    {
        Some(found) => ResolvedDevice {
            status: StoredDeviceStatus::Found,
            device: Some(found.clone()),
        },
        None => ResolvedDevice {
            status: StoredDeviceStatus::Missing,
            device: None,
        },
    }
}

/// Legacy sources of older versions → what this platform records from. The screen grabbers exist per platform;
/// `virtual-audio-capturer` only on Windows, elsewhere the first system-audio source takes its place (empty when none).
pub fn map_legacy_source(source: &str, platform: Os, catalog: Option<&DeviceCatalog>) -> String {
    let lower = source.to_lowercase();
    // The screen grabbers of Windows become the platform's own grabber
    if ["gdigrab", "ddagrab", "screen-capture-recorder", "gdi grab"].contains(&lower.as_str()) {
        // One grabber per OS; Windows keeps ddagrab when it was chosen
        return match platform {
            Os::Windows if lower == "ddagrab" => "ddagrab",
            Os::Windows => "gdigrab",
            Os::Macos => "avfoundation",
            Os::Linux => "x11grab",
        }
        .to_owned();
    }
    // The virtual audio device is the system-audio source: itself on Windows, the first loopback elsewhere
    if lower == "virtual-audio-capturer" {
        // Windows keeps the name; the others take the first loopback source
        return match platform {
            Os::Windows => source.to_owned(),
            Os::Macos | Os::Linux => catalog
                .and_then(|c| c.system_audio.first())
                .map(|d| d.id.clone())
                .unwrap_or_default(),
        };
    }
    source.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// Covers: [F-REC-18]
    #[test]
    fn splits_pulse_sources_into_microphones_and_loopbacks() {
        let c = linux();
        assert_eq!(
            c.system_audio.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
            ["out.monitor"]
        );
        assert_eq!(
            c.microphones.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
            ["mic0", "mic1"]
        );
        assert_eq!(c.cameras[0].id, "/dev/video0");
    }

    /// Covers: [F-REC-19]
    #[test]
    fn macos_lists_screens_apart_from_cameras() {
        // One camera, one screen, one routing driver and one microphone
        let text = "[AVFoundation indev @ 0x1] AVFoundation video devices:\n[AVFoundation indev @ 0x1] [0] FaceTime HD Camera\n[AVFoundation indev @ 0x1] [1] Capture screen 0\n[AVFoundation indev @ 0x1] AVFoundation audio devices:\n[AVFoundation indev @ 0x1] [0] BlackHole 2ch\n[AVFoundation indev @ 0x1] [1] MacBook Microphone\n";
        let c = build_device_catalog(
            Os::Macos,
            &DeviceListings {
                avfoundation: Some(text.into()),
                ..Default::default()
            },
        );
        assert_eq!(c.cameras.len(), 1);
        assert_eq!(c.screens[0].name, "Capture screen 0");
        assert_eq!(c.system_audio[0].name, "BlackHole 2ch");
        assert_eq!(c.microphones[0].index, Some(1));
        assert!(!is_mac_screen("Capture screen "));
        assert!(!is_mac_screen("Capture screen x"));
    }

    /// Covers: [F-REC-18]
    #[test]
    fn resolves_stored_ids() {
        let c = linux();
        assert_eq!(
            resolve_stored_device(&c.microphones, "").status,
            StoredDeviceStatus::Default
        );
        assert_eq!(
            resolve_stored_device(&c.microphones, "   ").status,
            StoredDeviceStatus::Default
        );
        assert_eq!(
            resolve_stored_device(&c.microphones, "MIC1").device.map(|d| d.id),
            Some("mic1".into())
        );
        assert_eq!(
            resolve_stored_device(&c.microphones, "gone").status,
            StoredDeviceStatus::Missing
        );
        let wasapi = "{0.0.1.00000000}.{8f6b9a3c-1111-2222-3333-444455556666}";
        assert_eq!(
            resolve_stored_device(&c.microphones, wasapi).status,
            StoredDeviceStatus::Inert
        );
        assert_eq!(
            resolve_stored_device(&c.microphones, "@device_pnp_\\\\?\\usb").status,
            StoredDeviceStatus::Inert
        );
        // Near misses are plain names
        assert_eq!(
            resolve_stored_device(&c.microphones, "{0.0.1}.{abc}").status,
            StoredDeviceStatus::Missing
        );
    }

    /// Covers: [F-REC-18]
    #[test]
    fn maps_legacy_sources() {
        // Grabbers per OS, then the virtual audio device
        let c = linux();
        assert_eq!(map_legacy_source("gdigrab", Os::Linux, None), "x11grab");
        assert_eq!(
            map_legacy_source("screen-capture-recorder", Os::Macos, None),
            "avfoundation"
        );
        assert_eq!(map_legacy_source("ddagrab", Os::Windows, None), "ddagrab");
        assert_eq!(map_legacy_source("GDIGRAB", Os::Windows, None), "gdigrab");
        assert_eq!(
            map_legacy_source("virtual-audio-capturer", Os::Windows, Some(&c)),
            "virtual-audio-capturer"
        );
        assert_eq!(
            map_legacy_source("virtual-audio-capturer", Os::Linux, Some(&c)),
            "out.monitor"
        );
        assert_eq!(map_legacy_source("virtual-audio-capturer", Os::Linux, None), "");
        assert_eq!(map_legacy_source("mic", Os::Linux, None), "mic");
    }
}
