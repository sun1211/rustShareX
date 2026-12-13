//! `MediaDevices` on macOS: the microphones, routing drivers (loopback devices) and cameras AVFoundation lists (D5).
//!
//! Original: `FFmpegHelper.GetDShowDevices` (Windows). `$TS media-device-service.ts` runs FFmpeg's avfoundation listing
//! and `libs/recording-model/src/devices.rs` turns it into a catalog (id = name, routing drivers by name); this module
//! asks AVFoundation for the same devices directly. Listing never needs the Camera or Microphone permission (only
//! opening a device does), so nothing here can prompt.

use super::MacPlatform;
use crate::error::{PlatformError, PlatformResult};
use crate::media::{MediaDevice, MediaDevices};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{msg_send, sel};
use objc2_foundation::{NSArray, NSString};
use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};

// AVFoundation is only reached through the runtime; linking it makes `AVCaptureDevice` resolvable.
#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}

/// The three lists of one enumeration of the OS.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Listing {
    /// Audio inputs that are not routing drivers.
    inputs: Vec<MediaDevice>,
    /// Audio inputs that are routing drivers (they carry what the speakers play).
    loopbacks: Vec<MediaDevice>,
    /// Cameras (screens are not among them).
    cameras: Vec<MediaDevice>,
}

/// The listing asked from the OS until `refresh` forgets it, like the `$TS` service caches its catalog.
static CACHE: Mutex<Option<Listing>> = Mutex::new(None);

/// A macOS audio device that routes system audio, by name, case-insensitive.
///
/// Twin of `is_mac_loopback` in `libs/recording-model/src/devices.rs` (this crate may not depend on that library):
/// keep the two name lists identical. `ZoomAudioDevice` and `Microsoft Teams Audio` are microphones, not routing
/// drivers.
fn is_mac_loopback(name: &str) -> bool {
    let lower = name.to_lowercase();
    // The five names of the catalog rule
    [
        "blackhole",
        "soundflower",
        "loopback",
        "aggregate",
        "multi-output",
    ]
    .iter()
    .any(|key| lower.contains(key))
}

/// FFmpeg's pseudo camera for a display, "Capture screen N": a screen, not a camera.
///
/// Twin of `is_mac_screen` in `libs/recording-model/src/devices.rs`: the prefix and then only digits.
fn is_mac_screen(name: &str) -> bool {
    name.strip_prefix("Capture screen ")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Devices from names, in order: the id is the name (what FFmpeg's `-i none:<name>` receives).
///
/// Ids must be unique and non-empty (the contract suite), so a name that repeats keeps only its first device and an
/// empty name (nothing to pass to FFmpeg) is skipped.
fn devices_of(names: &[String]) -> Vec<MediaDevice> {
    let mut seen = BTreeSet::new();
    let mut devices = Vec::new();
    // One device per distinct, non-empty name
    for name in names {
        // `insert` is false for a name already listed
        if !name.is_empty() && seen.insert(name.as_str()) {
            devices.push(MediaDevice {
                id: name.clone(),
                name: name.clone(),
            });
        }
    }
    devices
}

/// The three lists from the names of the OS's audio and video devices.
fn listing_of(audio: &[String], video: &[String]) -> Listing {
    // Routing drivers are loopback devices and nothing else; every other audio input is a microphone
    let (loopbacks, inputs): (Vec<String>, Vec<String>) =
        audio.iter().cloned().partition(|n| is_mac_loopback(n));
    // Screens are listed next to the cameras by FFmpeg, but they are not cameras
    let cameras: Vec<String> = video.iter().filter(|n| !is_mac_screen(n)).cloned().collect();
    Listing {
        inputs: devices_of(&inputs),
        loopbacks: devices_of(&loopbacks),
        cameras: devices_of(&cameras),
    }
}

/// The localized names of the capture devices of one AVFoundation media type (`soun` or `vide`), in the OS's order.
fn device_names(media_type: &str) -> PlatformResult<Vec<String>> {
    // The class is looked up at run time
    let Some(class) = AnyClass::get(c"AVCaptureDevice") else {
        // AVFoundation is part of every supported macOS; a missing class means a broken install
        return Err(PlatformError::Unsupported("media.av-foundation"));
    };
    // SAFETY: `respondsToSelector:` is sent to a class and answers whether it implements a class method.
    let known: bool = unsafe { msg_send![class, respondsToSelector: sel!(devicesWithMediaType:)] };
    // An unknown selector would raise an Objective-C exception, so a macOS that dropped it is `Unsupported`
    if !known {
        return Err(PlatformError::Unsupported("media.devices"));
    }
    let media = NSString::from_str(media_type);
    // SAFETY: `devicesWithMediaType:` is a class method taking an NSString and returning an NSArray of
    // AVCaptureDevice (or nil).
    let devices: Option<Retained<NSArray<AnyObject>>> =
        unsafe { msg_send![class, devicesWithMediaType: &*media] };
    // No array means no device of this type
    let Some(devices) = devices else {
        return Ok(Vec::new());
    };
    let mut names = Vec::new();
    // `localizedName` is what FFmpeg's avfoundation listing prints and what `-i none:<name>` selects
    for device in devices.iter() {
        // SAFETY: `localizedName` is a getter of AVCaptureDevice returning an NSString (or nil).
        let name: Option<Retained<NSString>> = unsafe { msg_send![&*device, localizedName] };
        // A device without a name cannot be selected
        if let Some(name) = name {
            names.push(name.to_string());
        }
    }
    Ok(names)
}

/// The listing now: the cached one, or a fresh enumeration that is kept until `refresh`.
fn listing() -> PlatformResult<Listing> {
    // A poisoned lock only means another thread panicked while listing; the cache is still a whole listing or none
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    // Served from the cache
    if let Some(known) = cache.as_ref() {
        return Ok(known.clone());
    }
    // Ask the OS once for both media types
    let fresh = listing_of(&device_names("soun")?, &device_names("vide")?);
    *cache = Some(fresh.clone());
    Ok(fresh)
}

impl MediaDevices for MacPlatform {
    fn audio_inputs(&self) -> PlatformResult<Vec<MediaDevice>> {
        Ok(listing()?.inputs)
    }

    fn loopback_devices(&self) -> PlatformResult<Vec<MediaDevice>> {
        Ok(listing()?.loopbacks)
    }

    fn cameras(&self) -> PlatformResult<Vec<MediaDevice>> {
        Ok(listing()?.cameras)
    }

    fn refresh(&self) -> PlatformResult<()> {
        // Forget the listing: the next call asks the OS again
        *CACHE.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of a device list.
    fn names(devices: &[MediaDevice]) -> Vec<&str> {
        devices.iter().map(|d| d.name.as_str()).collect()
    }

    /// Owned names from literals.
    fn strings(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    /// Covers: [D5][F-REC-14] `libs/recording-model/src/devices.rs:72`: a name with blackhole, soundflower, loopback,
    /// aggregate or multi-output is a routing driver, whatever its case; every other name is a microphone.
    #[test]
    fn routing_drivers_are_found_by_name() {
        // Each key of the rule, in the case the OS spells it and in another one
        for name in [
            "BlackHole 2ch",
            "blackhole 16ch",
            "Soundflower (2ch)",
            "LOOPBACK Audio",
            "Aggregate Device",
            "Multi-Output Device",
        ] {
            assert!(is_mac_loopback(name), "{name:?}");
        }
        // The real devices of `fixtures/media-devices/avfoundation-real-macos-ffmpeg9.txt` are microphones
        for name in [
            "Microphone",
            "ZoomAudioDevice",
            "Microsoft Teams Audio",
            "Unknown USB Audio Device",
            "MacBook Pro Microphone",
            "",
        ] {
            assert!(!is_mac_loopback(name), "{name:?}");
        }
    }

    /// Covers: [D5][F-REC-14] `libs/recording-model/src/devices.rs:86`: "Capture screen N" (digits only, exact case)
    /// is a screen; other names stay cameras.
    #[test]
    fn screens_are_found_by_their_pseudo_name() {
        // FFmpeg's names for displays
        for name in ["Capture screen 0", "Capture screen 12"] {
            assert!(is_mac_screen(name), "{name:?}");
        }
        // Near misses are real cameras
        for name in [
            "Capture screen ",
            "Capture screen",
            "Capture screen 1a",
            "capture screen 0",
            "USB Camera VID:1133 PID:2085",
        ] {
            assert!(!is_mac_screen(name), "{name:?}");
        }
    }

    /// Covers: [D5][F-REC-14] owner decision: the id of a device is its name, ids are unique, so a second device with
    /// a name already listed is skipped and the first one is kept; an empty name has no usable id and is skipped.
    #[test]
    fn the_first_device_of_a_name_wins_and_empty_names_are_skipped() {
        let devices = devices_of(&strings(&["Mic A", "", "Mic B", "Mic A", "Mic C", "Mic B"]));
        // Order of first appearance, one device per name, id = name
        assert_eq!(
            devices,
            vec![
                MediaDevice {
                    id: "Mic A".to_owned(),
                    name: "Mic A".to_owned()
                },
                MediaDevice {
                    id: "Mic B".to_owned(),
                    name: "Mic B".to_owned()
                },
                MediaDevice {
                    id: "Mic C".to_owned(),
                    name: "Mic C".to_owned()
                },
            ]
        );
        // Nothing in, nothing out
        assert!(devices_of(&[]).is_empty());
    }

    /// Covers: [D5][F-REC-14] the real machine of `fixtures/media-devices/avfoundation-real-macos-ffmpeg9.txt`: four
    /// microphones (Zoom and Teams are not routing drivers), no loopback, one camera, the two screens left out.
    #[test]
    fn the_real_machine_lists_microphones_and_one_camera() {
        let listing = listing_of(
            &strings(&[
                "Microphone",
                "ZoomAudioDevice",
                "Microsoft Teams Audio",
                "Unknown USB Audio Device",
            ]),
            &strings(&[
                "USB Camera VID:1133 PID:2085",
                "Capture screen 0",
                "Capture screen 1",
            ]),
        );
        assert_eq!(
            names(&listing.inputs),
            [
                "Microphone",
                "ZoomAudioDevice",
                "Microsoft Teams Audio",
                "Unknown USB Audio Device"
            ]
        );
        assert!(listing.loopbacks.is_empty());
        assert_eq!(names(&listing.cameras), ["USB Camera VID:1133 PID:2085"]);
    }

    /// Covers: [D5][F-REC-14] `fixtures/media-devices/avfoundation-blackhole.txt`: BlackHole is a loopback device and
    /// not a microphone; a duplicated routing driver is listed once.
    #[test]
    fn a_routing_driver_is_a_loopback_and_not_a_microphone() {
        let listing = listing_of(
            &strings(&["MacBook Pro Microphone", "BlackHole 2ch", "BlackHole 2ch"]),
            &strings(&["FaceTime HD Camera", "Capture screen 0"]),
        );
        assert_eq!(names(&listing.inputs), ["MacBook Pro Microphone"]);
        assert_eq!(names(&listing.loopbacks), ["BlackHole 2ch"]);
        assert_eq!(names(&listing.cameras), ["FaceTime HD Camera"]);
    }
}
