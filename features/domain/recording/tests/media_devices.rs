//! R8-02: media devices listed from real device-list output (FFmpeg dshow/avfoundation, `pactl`, `/dev/video*`).
//! Ported from: `$TS packages/core/test/features/recording/devices.test.ts`,
//! `packages/core/test/services/media-device-service.test.ts` and `packages/node/test/media-device-sources.test.ts`;
//! fixtures under `fixtures/media-devices` (one captured on macOS, the rest hand-written, see the manifest).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use sx_contracts::os::Os;
use sx_feature_recording::devices::{
    DeviceListingSource, ListedMediaDevices, ProcessListingSource, device_list_args, video_node_paths,
};
use sx_platform::contract;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fake::{FakeProcessRunner, MemoryFileSystem, ProcessRule};
use sx_platform::media::{MediaDevice, MediaDevices};
use sx_platform::process::ProcessOutput;
use sx_recording_model::devices::DeviceListings;

/// A fixture text from `fixtures/media-devices`.
fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/media-devices")
        .join(name);
    std::fs::read_to_string(path).unwrap()
}

fn dev(id: &str) -> MediaDevice {
    MediaDevice {
        id: id.to_owned(),
        name: id.to_owned(),
    }
}

/// A runner whose `ffmpeg` prints `listing` on stderr and exits 1 (FFmpeg always fails after a listing).
fn ffmpeg_printing(listing: &[u8]) -> FakeProcessRunner {
    let runner = FakeProcessRunner::new();
    runner.rule(ProcessRule {
        program: Some("ffmpeg".into()),
        arg: Some("-list_devices".into()),
        output: ProcessOutput {
            code: Some(1),
            stdout: vec![],
            stderr: listing.to_vec(),
        },
        writes_last_arg: None,
    });
    runner
}

/// A runner whose `pactl list short sources` prints `sources` and exits with `code`.
fn pactl_printing(sources: &str, code: i32) -> FakeProcessRunner {
    let runner = FakeProcessRunner::new();
    runner.rule(ProcessRule {
        program: Some("pactl".into()),
        arg: Some("sources".into()),
        output: ProcessOutput {
            code: Some(code),
            stdout: sources.as_bytes().to_vec(),
            stderr: vec![],
        },
        writes_last_arg: None,
    });
    runner
}

fn devices(os: Os, runner: &FakeProcessRunner, fs: &MemoryFileSystem) -> ListedMediaDevices {
    let source = ProcessListingSource::new(
        os,
        Arc::new(runner.clone()),
        Arc::new(fs.clone()),
        "/opt/ff/ffmpeg",
    );
    ListedMediaDevices::new(os, Arc::new(source))
}

/// Covers: [F-REC-14]
#[test]
fn windows_lists_directshow_through_ffmpeg_and_macos_avfoundation() {
    // Ported: media-device-service.test.ts "Windows lists DirectShow through FFmpeg; macOS lists avfoundation"
    assert_eq!(
        device_list_args(Os::Windows).unwrap(),
        [
            "-hide_banner",
            "-list_devices",
            "true",
            "-f",
            "dshow",
            "-i",
            "dummy"
        ]
    );
    assert_eq!(
        device_list_args(Os::Macos).unwrap(),
        [
            "-hide_banner",
            "-f",
            "avfoundation",
            "-list_devices",
            "true",
            "-i",
            ""
        ]
    );
    assert_eq!(device_list_args(Os::Linux), None);
}

/// Covers: [F-REC-14]
#[test]
fn windows_old_dshow_layout_gives_cameras_microphones_and_loopbacks() {
    // Ported: devices.test.ts "Windows: DirectShow cameras, microphones and loopback devices are told apart",
    // extended with Alternative-name lines and a CJK/Turkish device name from the fixture
    let runner = ffmpeg_printing(fixture("dshow-old-layout.txt").as_bytes());
    let m = devices(Os::Windows, &runner, &MemoryFileSystem::new());
    assert_eq!(m.cameras().unwrap(), [dev("Integrated Camera")]);
    assert_eq!(
        m.audio_inputs().unwrap(),
        [
            dev("Microphone (Realtek Audio)"),
            dev("Mikrofon (高清晰音频设备) – Çağrı")
        ]
    );
    assert_eq!(
        m.loopback_devices().unwrap(),
        [dev("virtual-audio-capturer"), dev("Stereo Mix (Realtek Audio)")]
    );
    // The process was started with the argv of the builder, never through a shell
    let spawned = runner.spawned();
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].program, "/opt/ff/ffmpeg");
    assert_eq!(Some(spawned[0].args.clone()), device_list_args(Os::Windows));
}

/// Covers: [F-REC-14]
#[test]
fn windows_new_dshow_layout_is_read_by_suffix() {
    // Ported: parsers.test.ts "parses the new dshow layout with (video)/(audio) suffixes", on a whole listing
    let runner = ffmpeg_printing(fixture("dshow-new-layout.txt").as_bytes());
    let m = devices(Os::Windows, &runner, &MemoryFileSystem::new());
    assert_eq!(
        m.cameras().unwrap(),
        [dev("Integrated Camera"), dev("OBS Virtual Camera")]
    );
    assert_eq!(
        m.audio_inputs().unwrap(),
        [dev("Microphone Array (Realtek(R) Audio)")]
    );
    assert_eq!(
        m.loopback_devices().unwrap(),
        [dev("Stereo Mix (Realtek(R) Audio)")]
    );
}

/// Covers: [F-REC-14]
#[test]
fn macos_real_listing_keeps_screens_out_of_cameras_and_finds_no_loopback() {
    // Real FFmpeg 9.0.2 output captured on macOS: a camera before two screens, four audio devices, error tail
    let runner = ffmpeg_printing(fixture("avfoundation-real-macos-ffmpeg9.txt").as_bytes());
    let m = devices(Os::Macos, &runner, &MemoryFileSystem::new());
    assert_eq!(m.cameras().unwrap(), [dev("USB Camera VID:1133 PID:2085")]);
    assert_eq!(
        m.audio_inputs().unwrap(),
        [
            dev("Microphone"),
            dev("ZoomAudioDevice"),
            dev("Microsoft Teams Audio"),
            dev("Unknown USB Audio Device")
        ]
    );
    // No BlackHole-style driver is installed, so there is no system-audio device through avfoundation
    assert!(m.loopback_devices().unwrap().is_empty());
    // Screens and avfoundation indexes stay available for the recorder
    let catalog = m.catalog().unwrap();
    let screens: Vec<_> = catalog
        .screens
        .iter()
        .map(|d| (d.name.as_str(), d.index))
        .collect();
    assert_eq!(
        screens,
        [("Capture screen 0", Some(1)), ("Capture screen 1", Some(2))]
    );
}

/// Covers: [F-REC-14]
#[test]
fn macos_loopback_drivers_are_system_audio() {
    // Ported: devices.test.ts "macOS: screens are separate from cameras … loopback drivers are system audio"
    let runner = ffmpeg_printing(fixture("avfoundation-blackhole.txt").as_bytes());
    let m = devices(Os::Macos, &runner, &MemoryFileSystem::new());
    assert_eq!(m.audio_inputs().unwrap(), [dev("MacBook Pro Microphone")]);
    assert_eq!(m.loopback_devices().unwrap(), [dev("BlackHole 2ch")]);
    assert_eq!(m.cameras().unwrap(), [dev("FaceTime HD Camera")]);
    assert_eq!(
        runner.spawned()[0].args,
        [
            "-hide_banner",
            "-f",
            "avfoundation",
            "-list_devices",
            "true",
            "-i",
            ""
        ]
    );
}

/// Covers: [F-REC-14]
#[test]
fn linux_asks_pactl_and_dev_not_ffmpeg_and_monitors_are_loopbacks() {
    // Ported: media-device-service.test.ts "Linux asks the OS, not FFmpeg; monitors are loopback devices" and
    // media-device-sources.test.ts "returns pactl's stdout and calls it with an argv, never a shell"
    let runner = pactl_printing(&fixture("pactl-short-sources.txt"), 0);
    let fs = MemoryFileSystem::new();
    // Seed /dev with camera nodes in a shuffled order and entries that are not cameras
    for node in [
        "video10", "video2", "video0", "tty0", "video-x", "videoa", "video",
    ] {
        fs.seed(&PathBuf::from("/dev").join(node), b"");
    }
    let m = devices(Os::Linux, &runner, &fs);
    assert_eq!(
        m.loopback_devices().unwrap(),
        [
            dev("alsa_output.pci-0000_00_1f.3.analog-stereo.monitor"),
            dev("bluez_output.AA_BB_CC_DD_EE_FF.1.monitor")
        ]
    );
    assert_eq!(
        m.audio_inputs().unwrap(),
        [
            dev("alsa_input.pci-0000_00_1f.3.analog-stereo"),
            dev("alsa_input.usb-Logitech_USB_Camera-02.mono-fallback")
        ]
    );
    assert_eq!(
        m.cameras().unwrap(),
        [dev("/dev/video0"), dev("/dev/video2"), dev("/dev/video10")]
    );
    // Exactly one process: `pactl list short sources`, and no FFmpeg
    let spawned = runner.spawned();
    assert_eq!(spawned.len(), 1);
    assert_eq!(spawned[0].program, "pactl");
    assert_eq!(spawned[0].args, ["list", "short", "sources"]);
}

/// Covers: [F-REC-14]
#[test]
fn a_missing_tool_or_a_stopped_server_gives_empty_lists_not_an_error() {
    // Ported: media-device-sources.test.ts "answers undefined when pactl cannot run" and "an unreadable /dev";
    // media-device-service.test.ts "an unavailable FFmpeg gives empty lists"
    // 1. No pactl rule: spawn is NotFound; no /dev folder either
    let linux = devices(Os::Linux, &FakeProcessRunner::new(), &MemoryFileSystem::new());
    assert!(linux.audio_inputs().unwrap().is_empty());
    assert!(linux.cameras().unwrap().is_empty());
    // 2. pactl runs but PulseAudio does not answer (exit 1): its text is ignored
    let stopped = devices(
        Os::Linux,
        &pactl_printing("0\tx.monitor\tm\tf\tIDLE\n", 1),
        &MemoryFileSystem::new(),
    );
    assert!(stopped.loopback_devices().unwrap().is_empty());
    // 3. No FFmpeg on Windows and macOS
    for os in [Os::Windows, Os::Macos] {
        let m = devices(os, &FakeProcessRunner::new(), &MemoryFileSystem::new());
        assert!(m.audio_inputs().unwrap().is_empty() && m.cameras().unwrap().is_empty());
    }
}

/// Covers: [F-REC-14]
#[test]
fn empty_and_hostile_output_gives_no_devices_and_bad_utf8_is_replaced() {
    // Edge: empty listing, garbage, binary bytes, a listing with only the error tail
    // Each hostile text, on both FFmpeg-listed OSes
    for text in [
        "",
        "garbage\n\n\n",
        "Error opening input file .\n",
        "\u{0}\u{1}\u{fffd}",
    ] {
        // Both OSes that list devices through FFmpeg
        for os in [Os::Windows, Os::Macos] {
            let m = devices(os, &ffmpeg_printing(text.as_bytes()), &MemoryFileSystem::new());
            assert!(m.audio_inputs().unwrap().is_empty(), "{os:?} {text:?}");
            assert!(m.loopback_devices().unwrap().is_empty());
            assert!(m.cameras().unwrap().is_empty());
        }
    }
    // Invalid UTF-8 in a device name is replaced, not a failure
    let m = devices(
        Os::Windows,
        &ffmpeg_printing(b"[dshow @ 0x1]  \"Mic \xff\" (audio)\n"),
        &MemoryFileSystem::new(),
    );
    assert_eq!(m.audio_inputs().unwrap(), [dev("Mic \u{fffd}")]);
}

/// Covers: [F-REC-14]
#[test]
fn video_nodes_are_numeric_ordered_and_only_video_digits() {
    // Ported: media-device-sources.test.ts "lists video nodes in numeric order and ignores everything else"
    let entries: Vec<String> = ["tty", "video10", "video2", "video0", "video-x", "videoa"]
        .map(String::from)
        .to_vec();
    assert_eq!(
        video_node_paths(&entries),
        ["/dev/video0", "/dev/video2", "/dev/video10"]
    );
    // Edge: nothing, a digit run too long for a number, non-ASCII digits
    assert!(video_node_paths(&[]).is_empty());
    assert!(video_node_paths(&["video99999999999999999999999".to_owned(), "video٣".to_owned()]).is_empty());
}

/// A listing source whose first call fails.
struct Flaky(AtomicUsize);

impl DeviceListingSource for Flaky {
    fn listings(&self) -> PlatformResult<DeviceListings> {
        // First call fails, later calls succeed
        if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
            Err(PlatformError::Io("boom".into()))
        } else {
            Ok(DeviceListings::default())
        }
    }
}

/// Covers: [F-REC-14]
#[test]
fn lists_once_until_refreshed_and_failures_are_not_cached() {
    // Ported: media-device-service.test.ts "lists once until refreshed"
    let runner = pactl_printing("0\ta.monitor\tm\tf\tIDLE\n", 0);
    let m = devices(Os::Linux, &runner, &MemoryFileSystem::new());
    m.catalog().unwrap();
    m.catalog().unwrap();
    assert_eq!(runner.spawned().len(), 1);
    m.refresh().unwrap();
    m.catalog().unwrap();
    assert_eq!(runner.spawned().len(), 2);
    // A source that fails is asked again next time
    let flaky = ListedMediaDevices::new(Os::Linux, Arc::new(Flaky(AtomicUsize::new(0))));
    assert!(matches!(flaky.cameras(), Err(PlatformError::Io(_))));
    assert!(flaky.cameras().unwrap().is_empty());
}

#[test]
fn listed_devices_of_each_os_pass_the_media_contract() {
    // The listed devices of each OS run the same generic suite as the fake
    let fs = MemoryFileSystem::new();
    let win = ffmpeg_printing(fixture("dshow-old-layout.txt").as_bytes());
    contract::media_devices(&devices(Os::Windows, &win, &fs));
    let mac = ffmpeg_printing(fixture("avfoundation-blackhole.txt").as_bytes());
    contract::media_devices(&devices(Os::Macos, &mac, &fs));
    let linux = pactl_printing(&fixture("pactl-short-sources.txt"), 0);
    contract::media_devices(&devices(Os::Linux, &linux, &fs));
}
