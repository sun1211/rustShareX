//! Contract suites for `MediaDevices` and `SystemAudio` (R8-02).
//!
//! Original: none. Ported from: `$TS packages/core/test/services/media-device-service.test.ts` (lists once until
//! refreshed, ids usable as FFmpeg inputs) and `packages/node/test/system-audio.test.ts` (bytes in order, stop twice).

use crate::error::PlatformError;
use crate::media::{MediaDevice, MediaDevices, SystemAudio};
use std::collections::BTreeSet;

/// Checks one list: every id is non-empty (FFmpeg gets it as `-i`) and unique, every name is non-empty.
fn check_list(what: &str, devices: &[MediaDevice]) {
    let mut seen = BTreeSet::new();
    // One pass: an empty id or name, or a repeated id, is a violation
    for d in devices {
        assert!(!d.id.is_empty(), "{what}: empty id");
        assert!(!d.name.is_empty(), "{what}: empty name for {:?}", d.id);
        assert!(seen.insert(d.id.clone()), "{what}: duplicate id {:?}", d.id);
    }
}

/// Device lists are well formed, a device is never both a microphone and a loopback, repeated calls agree and
/// `refresh` keeps the lists answering.
pub fn media_devices(m: &dyn MediaDevices) {
    // 1. Every list is well formed
    let inputs = m.audio_inputs().unwrap();
    let loopbacks = m.loopback_devices().unwrap();
    let cameras = m.cameras().unwrap();
    check_list("audio inputs", &inputs);
    check_list("loopbacks", &loopbacks);
    check_list("cameras", &cameras);
    // 2. A device is a microphone or a loopback, never both
    for d in &inputs {
        assert!(
            !loopbacks.iter().any(|l| l.id == d.id),
            "{:?} is both input and loopback",
            d.id
        );
    }
    // 3. A second call (served from the cache or asked again) gives the same lists
    assert_eq!(m.audio_inputs().unwrap(), inputs);
    assert_eq!(m.loopback_devices().unwrap(), loopbacks);
    assert_eq!(m.cameras().unwrap(), cameras);
    // 4. Refresh succeeds and the lists are still there
    m.refresh().unwrap();
    assert_eq!(m.audio_inputs().unwrap(), inputs);
}

/// `expected` is the PCM the implementation delivers, or `None` when it refuses (permission, unsupported OS).
pub fn system_audio(s: &dyn SystemAudio, expected: Option<&[u8]>) {
    // 1. A refusal is Permission or Unsupported, so the recording can go on without system audio
    let Some(expected) = expected else {
        assert!(matches!(
            s.start().err(),
            Some(PlatformError::Permission(_) | PlatformError::Unsupported(_))
        ));
        // Nothing more to check on a refusal
        return;
    };
    // 2. The bytes arrive in order through a buffer smaller than the data, then `Ok(0)` marks the end
    let mut stream = s.start().unwrap();
    let mut got = Vec::new();
    let mut buf = [0_u8; 7];
    // Read until the source ends
    loop {
        let n = stream.read(&mut buf).unwrap();
        // The end of the source
        if n == 0 {
            break;
        }
        got.extend_from_slice(buf.get(..n).unwrap());
    }
    assert_eq!(got, expected);
    // 3. Stopping twice is fine and a stopped stream stays at its end
    stream.stop().unwrap();
    stream.stop().unwrap();
    assert_eq!(stream.read(&mut buf).unwrap(), 0);
}
