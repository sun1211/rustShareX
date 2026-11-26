//! `MediaDevices` and `SystemAudio` for recording (architect §7.11).
//!
//! Original: `FFmpegHelper.GetDShowDevices` and the screen-recorder audio sources.
//! Ported from: `$TS packages/core/src/interfaces/recording.ts` (`MediaDeviceCatalog`, `PcmSource`).

use crate::error::PlatformResult;

/// One audio or video device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaDevice {
    /// Id passed to FFmpeg.
    pub id: String,
    /// Name shown to the user.
    pub name: String,
}

/// Lists capture devices.
pub trait MediaDevices: Send + Sync {
    /// Microphones and line inputs.
    fn audio_inputs(&self) -> PlatformResult<Vec<MediaDevice>>;
    /// Devices that carry what the speakers play.
    fn loopback_devices(&self) -> PlatformResult<Vec<MediaDevice>>;
    /// Cameras.
    fn cameras(&self) -> PlatformResult<Vec<MediaDevice>>;
    /// Forgets any cached listing so the next call asks the OS again (the options window's refresh).
    fn refresh(&self) -> PlatformResult<()>;
}

/// A running source of raw PCM audio: signed 16-bit little-endian stereo, 48 kHz.
pub trait PcmStream: Send {
    /// Reads up to `buf.len()` bytes; `Ok(0)` means the source ended.
    fn read(&mut self, buf: &mut [u8]) -> PlatformResult<usize>;
    /// Stops capturing; stopping twice is fine.
    fn stop(&mut self) -> PlatformResult<()>;
}

/// System audio capture per OS.
pub trait SystemAudio: Send + Sync {
    /// Starts capturing; `Permission` or `Unsupported` lets the recording go on without it.
    fn start(&self) -> PlatformResult<Box<dyn PcmStream>>;
}
