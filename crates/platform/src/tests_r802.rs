//! R8-02 acceptance, platform side: the media contract suites on the fake, and the system-audio rules that need no OS.
//! (The listing of real device output lives in `features/domain/recording/tests/media_devices.rs`: a platform crate
//! may not depend on the libraries that parse it, architect §5.1.)

use crate::contract;
use crate::fake::FakeMediaDevices;
use crate::media::MediaDevice;
use crate::native::system_audio::{
    Flow, PcmBackpressure, SYSTEM_AUDIO_HIGH_WATER_BYTES, SYSTEM_AUDIO_LOW_WATER_BYTES, dropped_audio_ms,
};

fn dev(id: &str) -> MediaDevice {
    MediaDevice {
        id: id.to_owned(),
        name: id.to_owned(),
    }
}

#[test]
fn fake_and_unsupported_pass_the_media_contracts() {
    // The fake runs both generic suites; the stub answers Unsupported, which the system-audio suite accepts
    let fake = FakeMediaDevices {
        inputs: vec![dev("mic")],
        loopbacks: vec![dev("loop")],
        cameras: vec![dev("cam")],
        system_audio: Some(b"0123456789abcdefghij".to_vec()),
        ..FakeMediaDevices::default()
    };
    contract::media_devices(&fake);
    assert_eq!(fake.refresh_count(), 1);
    contract::system_audio(&fake, Some(b"0123456789abcdefghij"));
    // Permission denied is a refusal too
    contract::system_audio(&FakeMediaDevices::default(), None);
    contract::system_audio(&crate::native::unsupported::Unsupported, None);
}

#[test]
#[should_panic(expected = "both input and loopback")]
fn the_media_contract_rejects_a_device_that_is_input_and_loopback() {
    // A suite that cannot fail proves nothing: this implementation breaks the disjoint-lists rule
    let bad = FakeMediaDevices {
        inputs: vec![dev("x")],
        loopbacks: vec![dev("x")],
        ..FakeMediaDevices::default()
    };
    contract::media_devices(&bad);
}

/// Covers: [F-REC-18]
#[test]
fn reads_the_drop_report_only_when_it_stands_on_a_line_of_its_own() {
    // Ported: system-audio.test.ts "[RR-01] reads the report line only when it stands on a line of its own"
    assert_eq!(dropped_audio_ms("dropped-audio-ms=40\n"), Some(40));
    assert_eq!(
        dropped_audio_ms("warning: something\ndropped-audio-ms=4000\n"),
        Some(4000)
    );
    assert_eq!(dropped_audio_ms(""), None);
    assert_eq!(
        dropped_audio_ms("note: dropped-audio-ms=5 is not a report\n"),
        None
    );
    // Edge: CRLF line ends, a report without digits, a number beyond u64, a zero report
    assert_eq!(dropped_audio_ms("dropped-audio-ms=7\r\n"), Some(7));
    assert_eq!(dropped_audio_ms("dropped-audio-ms=\n"), None);
    assert_eq!(
        dropped_audio_ms("dropped-audio-ms=99999999999999999999999\n"),
        None
    );
    assert_eq!(dropped_audio_ms("dropped-audio-ms=0\n"), Some(0));
}

/// Covers: [F-REC-18]
#[test]
fn the_helper_is_paused_above_the_high_water_mark_and_resumed_below_the_low_one() {
    // Ported: system-audio.test.ts "[F-REC-18][PS-05][IR-01] the helper is held back while the reader is slow"
    let mut flow = PcmBackpressure::new();
    // 1. Up to the high-water mark nothing happens; one byte past it pauses, and only once
    assert_eq!(flow.on_data(SYSTEM_AUDIO_HIGH_WATER_BYTES), Flow::Keep);
    assert_eq!(flow.on_data(1), Flow::Pause);
    assert_eq!(flow.on_data(65536), Flow::Keep);
    // 2. Reading down to the low-water mark keeps it paused (no flapping); below it resumes, and only once
    let backlog = flow.queued();
    assert_eq!(flow.on_read(backlog - SYSTEM_AUDIO_LOW_WATER_BYTES), Flow::Keep);
    assert_eq!(flow.on_read(1), Flow::Resume);
    assert_eq!(flow.on_read(1), Flow::Keep);
    // 3. Never negative: reading more than was queued leaves zero
    assert_eq!(flow.on_read(usize::MAX), Flow::Keep);
    assert_eq!(flow.queued(), 0);
}

/// Covers: [F-REC-18]
#[test]
fn stop_lets_a_paused_helper_run_and_nothing_pauses_after_it() {
    // Ported: system-audio.test.ts "stop while the helper is held back lets it finish its last write and end"
    let mut flow = PcmBackpressure::new();
    assert_eq!(flow.on_data(SYSTEM_AUDIO_HIGH_WATER_BYTES + 1), Flow::Pause);
    assert_eq!(flow.on_stop(), Flow::Resume);
    assert_eq!(flow.on_data(10 * SYSTEM_AUDIO_HIGH_WATER_BYTES), Flow::Keep);
    // Stopping an unpaused source or twice changes nothing
    assert_eq!(flow.on_stop(), Flow::Keep);
    assert_eq!(PcmBackpressure::new().on_stop(), Flow::Keep);
}
