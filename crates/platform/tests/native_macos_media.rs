//! D5: the native macOS `Platform` lists the real microphones, routing drivers (loopback devices) and cameras.
//!
//! Spec (cited per test): the `MediaDevices` trait (`crates/platform/src/media.rs:17`), the generic suite
//! `contract::media_devices` (`crates/platform/src/contract/media.rs:23`), the macOS catalog rules of
//! `libs/recording-model/src/devices.rs` (id = device name `:25`, routing-driver names `:72`), the `$TS` catalog test
//! (`git show 6f1119d1:packages/core/test/services/media-device-service.test.ts`: "macOS lists avfoundation", id =
//! name) and the real listing of this kind of machine (`fixtures/media-devices/avfoundation-real-macos-ffmpeg9.txt`).
//! Listing devices never needs the Camera or Microphone permission (only opening one does), so nothing here can
//! prompt. The independent oracle is `system_profiler`, which reads the same CoreAudio / camera registry.
//! Needs a macOS desktop session. Run: `cargo test -p sx-platform --features native-tests --test native_macos_media`.
#![cfg(all(target_os = "macos", feature = "native-tests"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use std::process::Command;
use std::sync::OnceLock;
use sx_platform::bundle::Platform;
use sx_platform::contract;
use sx_platform::error::PlatformError;
use sx_platform::fake::FakeMediaDevices;
use sx_platform::media::{MediaDevice, MediaDevices};
use sx_platform::native::platform::{NativeConfig, platform};

/// The bundle is built once: only one global hotkey manager can exist in a process.
static PLATFORM: OnceLock<Platform> = OnceLock::new();

/// The media devices of the native macOS platform bundle.
fn media() -> &'static dyn MediaDevices {
    // The immutable bundle is cached (one hotkey manager per process, so it cannot be rebuilt per test)
    let bundle = PLATFORM.get_or_init(|| {
        platform(&NativeConfig {
            user_name: "tester".to_owned(),
            secure_service: "ShareX-native-media-test".to_owned(),
            instance_id: "native-media-test".to_owned(),
            history_db: None,
            guard: None,
        })
        .expect("the macOS platform builds")
    });
    bundle.media.as_ref()
}

/// What the system says is attached: the names of the devices that can record sound and the names of the cameras.
struct SystemDevices {
    /// Every CoreAudio device with at least one input channel (`coreaudio_device_input` in `system_profiler`).
    audio_inputs: BTreeSet<String>,
    /// Every camera of `SPCameraDataType`.
    cameras: BTreeSet<String>,
}

/// Asks `system_profiler` (read-only, no permission prompt) once per run.
fn system() -> &'static SystemDevices {
    static SYSTEM: OnceLock<SystemDevices> = OnceLock::new();
    SYSTEM.get_or_init(|| {
        // 1. One call for both registries, as JSON
        let output = Command::new("/usr/sbin/system_profiler")
            .args(["SPAudioDataType", "SPCameraDataType", "-json"])
            .output()
            .expect("system_profiler runs");
        assert!(
            output.status.success(),
            "system_profiler failed: {:?}",
            output.status
        );
        let json: serde_json::Value =
            serde_json::from_slice(&output.stdout).expect("system_profiler prints JSON");
        // 2. The audio devices that have an input side (an output-only speaker is no microphone)
        let mut audio_inputs = BTreeSet::new();
        // `SPAudioDataType` is a list of groups; each group has `_items`
        for group in json["SPAudioDataType"].as_array().into_iter().flatten() {
            for item in group["_items"].as_array().into_iter().flatten() {
                // Only a device with the input-channel key records sound
                if item.get("coreaudio_device_input").is_some() {
                    audio_inputs.insert(item["_name"].as_str().expect("a device has a name").to_owned());
                }
            }
        }
        // 3. Every camera by its name (`SPCameraDataType` lists them directly)
        let cameras = json["SPCameraDataType"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|camera| camera["_name"].as_str().expect("a camera has a name").to_owned())
            .collect();
        SystemDevices {
            audio_inputs,
            cameras,
        }
    })
}

/// The names of a device list.
fn names(devices: &[MediaDevice]) -> BTreeSet<String> {
    devices.iter().map(|d| d.name.clone()).collect()
}

/// `libs/recording-model/src/devices.rs:72` `is_mac_loopback`: a macOS audio device that routes system audio, by name,
/// case-insensitive. The platform crate may not import that library, so the rule is written here from the spec.
fn is_routing_driver(name: &str) -> bool {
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

/// The checks of the real-machine oracle on any `MediaDevices`: everything the system reports is listed, in the right
/// list.
fn lists_what_the_system_reports(m: &dyn MediaDevices) {
    let inputs = m.audio_inputs().unwrap();
    let loopbacks = m.loopback_devices().unwrap();
    let cameras = m.cameras().unwrap();
    let (input_names, loopback_names, camera_names) = (names(&inputs), names(&loopbacks), names(&cameras));
    // 1. Every device that can record sound is a microphone, or a loopback when its name is a routing driver's
    for name in &system().audio_inputs {
        // The same split as the catalog rule: routing drivers are loopback devices and nothing else
        if is_routing_driver(name) {
            assert!(
                loopback_names.contains(name),
                "{name:?} is not a loopback device: {loopback_names:?}"
            );
            assert!(
                !input_names.contains(name),
                "{name:?} is both a loopback and an input"
            );
        } else {
            assert!(
                input_names.contains(name),
                "{name:?} is not an audio input: {input_names:?}"
            );
            assert!(
                !loopback_names.contains(name),
                "{name:?} is both an input and a loopback"
            );
        }
    }
    // 2. Every camera of the system is listed
    for name in &system().cameras {
        assert!(
            camera_names.contains(name),
            "{name:?} is not a camera: {camera_names:?}"
        );
    }
}

/// A fake that lists exactly what the system reports, split by the catalog rule: the answer a correct native
/// implementation gives on this machine.
fn fake_of_the_system() -> FakeMediaDevices {
    // One device per name, id = name (`libs/recording-model/src/devices.rs:25`)
    let device = |name: &String| MediaDevice {
        id: name.clone(),
        name: name.clone(),
    };
    let (loopbacks, inputs): (Vec<_>, Vec<_>) =
        system().audio_inputs.iter().partition(|n| is_routing_driver(n));
    FakeMediaDevices {
        inputs: inputs.into_iter().map(device).collect(),
        loopbacks: loopbacks.into_iter().map(device).collect(),
        cameras: system().cameras.iter().map(device).collect(),
        ..FakeMediaDevices::default()
    }
}

/// Covers: [D5][F-REC-14] G11 (docs/plan/v3/02-functionality.md:22): the native macOS platform answers a list for each
/// kind of device, never the `Unsupported` of the placeholder backend.
#[test]
fn native_media_does_not_answer_unsupported() {
    // Each call is a list (or Ok), whatever it holds
    let calls = [
        ("audio_inputs", media().audio_inputs().map(drop)),
        ("loopback_devices", media().loopback_devices().map(drop)),
        ("cameras", media().cameras().map(drop)),
        ("refresh", media().refresh()),
    ];
    // One assertion per call, naming the call that failed
    for (name, result) in calls {
        assert!(
            !matches!(result, Err(PlatformError::Unsupported(_))),
            "the native macOS platform still answers Unsupported for media {name}: {result:?}"
        );
    }
}

/// Covers: [D5][F-REC-14] D5 (docs/plan/v3/06-parity-map-and-next-steps.md:610): "contract suites pass natively"; the
/// generic suite `contract::media_devices` (ids and names non-empty, ids unique, no device both input and loopback,
/// repeated calls agree, `refresh` keeps the lists answering).
#[test]
fn native_media_passes_the_contract_suite() {
    contract::media_devices(media());
}

/// Covers: [D5][F-REC-14] `libs/recording-model/src/devices.rs:25` (the id is "the device name (Windows, macOS)", what
/// FFmpeg's `-i none:<name>` receives) and `:72` (a name with blackhole, soundflower, loopback, aggregate or multi-output
/// is a loopback device, every other audio input a microphone; `ZoomAudioDevice` and `Microsoft Teams Audio` stay
/// microphones, see `fixtures/media-devices/avfoundation-real-macos-ffmpeg9.txt`).
#[test]
fn ids_are_names_and_loopbacks_are_the_routing_drivers() {
    // 1. The id of every device of every list is its name
    for (what, list) in [
        ("audio input", media().audio_inputs().unwrap()),
        ("loopback", media().loopback_devices().unwrap()),
        ("camera", media().cameras().unwrap()),
    ] {
        // Every device of this list
        for d in &list {
            assert_eq!(d.id, d.name, "{what}: the id is not the device name");
        }
    }
    // 2. Only routing drivers are loopback devices, and none of them is a microphone
    // Every loopback device is a routing driver
    for d in media().loopback_devices().unwrap() {
        assert!(
            is_routing_driver(&d.name),
            "{:?} is no routing driver but is a loopback",
            d.name
        );
    }
    // No microphone is a routing driver
    for d in media().audio_inputs().unwrap() {
        assert!(
            !is_routing_driver(&d.name),
            "{:?} is a routing driver but is an input",
            d.name
        );
    }
}

/// Covers: [D5][F-REC-14] `MediaDevices` (`crates/platform/src/media.rs:19`): "Microphones and line inputs", "Cameras";
/// the registry the OS keeps (`system_profiler SPAudioDataType SPCameraDataType`) is the oracle: everything it lists
/// is listed, in the right list. On this machine's fixture that is `Microphone`, `Unknown USB Audio Device`,
/// `ZoomAudioDevice`, `Microsoft Teams Audio` and `USB Camera VID:1133 PID:2085`.
#[test]
fn lists_every_device_the_system_reports() {
    lists_what_the_system_reports(media());
}

/// Covers: control of the test above: a correct answer (a fake that lists exactly what the system reports) passes the
/// same checks and the generic suite, so a red run of the native test is the implementation's, not the checks'.
#[test]
fn control_a_correct_listing_passes_the_checks() {
    let fake = fake_of_the_system();
    lists_what_the_system_reports(&fake);
    contract::media_devices(&fake);
}

/// Covers: break-it check of `lists_every_device_the_system_reports`: an implementation that lists nothing is caught,
/// whenever the machine has a device at all.
#[test]
fn control_an_empty_listing_fails_the_checks() {
    // A machine without any input device or camera cannot show the failure: say so instead of passing silently
    if system().audio_inputs.is_empty() && system().cameras.is_empty() {
        std::eprintln!("NOT VERIFIED here: this machine reports no audio input and no camera");
        return;
    }
    let caught = std::panic::catch_unwind(|| lists_what_the_system_reports(&FakeMediaDevices::default()));
    // The checks must have panicked, and on a missing device (not on a failure of the checks themselves)
    let payload = caught.expect_err("an empty listing passed the checks");
    let message = payload.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(
        message.contains("is not an audio input") || message.contains("is not a camera"),
        "the checks failed for another reason: {message:?}"
    );
}
