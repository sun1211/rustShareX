//! Media-device enumeration from real device-list output (R8-02).
//!
//! Original: `FFmpegHelper.GetDShowDevices`, `AudioCaptureDevices`, `CameraCaptureDevices`.
//! Ported from: `$TS packages/node/src/media-device-sources.ts` and `packages/core/src/services/media-device-service.ts`.
//!
//! The text is parsed and classified by `sx_recording_model::devices` (loopback rules per OS); this module only
//! asks the OS: FFmpeg's DirectShow listing (Windows), its avfoundation listing (macOS), `pactl` and `/dev/video*`
//! (Linux, PulseAudio and PipeWire). Everything runs through `ProcessRunner` and `FileSystem`, so it is tested with
//! captured output; the native WASAPI/CoreAudio/PipeWire enumerations are not part of this module.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::os::Os;
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::fs::FileSystem;
use sx_platform::media::{MediaDevice, MediaDevices};
use sx_platform::process::{ProcessOutput, ProcessRunner, SpawnRequest};
use sx_recording_model::devices::{CatalogDevice, DeviceCatalog, DeviceListings, build_device_catalog};

/// The FFmpeg argv that makes a device list print (it always ends in an error exit; the listing is in the log);
/// `None` where FFmpeg is not needed (Linux asks the OS).
pub fn device_list_args(os: Os) -> Option<Vec<String>> {
    // Windows lists DirectShow, macOS avfoundation; Linux does not need FFmpeg for its lists
    let args: &[&str] = match os {
        Os::Windows => &[
            "-hide_banner",
            "-list_devices",
            "true",
            "-f",
            "dshow",
            "-i",
            "dummy",
        ],
        Os::Macos => &[
            "-hide_banner",
            "-f",
            "avfoundation",
            "-list_devices",
            "true",
            "-i",
            "",
        ],
        Os::Linux => return None,
    };
    Some(args.iter().map(|a| (*a).to_owned()).collect())
}

/// `/dev/videoN` paths among the entry names of `/dev`, in numeric order; `video-x`, `videoa` and the like are not
/// cameras.
pub fn video_node_paths(entries: &[String]) -> Vec<String> {
    // Keep `video` followed by ASCII digits only, with its number for ordering
    let mut nodes: Vec<(u64, &String)> = entries
        .iter()
        .filter_map(|name| {
            let digits = name.strip_prefix("video")?;
            // An empty or non-ASCII-digit suffix is not a camera node
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            // A number beyond u64 cannot be ordered, so it is not listed
            Some((digits.parse().ok()?, name))
        })
        .collect();
    // video2 before video10
    nodes.sort_by_key(|(number, _)| *number);
    nodes
        .into_iter()
        .map(|(_, name)| format!("/dev/{name}"))
        .collect()
}

/// Where the raw listings come from.
pub trait DeviceListingSource: Send + Sync {
    /// Asks the OS; whatever it cannot provide is left out of the result.
    fn listings(&self) -> PlatformResult<DeviceListings>;
}

/// Listings from child processes: FFmpeg (Windows, macOS) or `pactl` plus `/dev` (Linux).
pub struct ProcessListingSource {
    os: Os,
    runner: Arc<dyn ProcessRunner>,
    fs: Arc<dyn FileSystem>,
    ffmpeg: String,
}

impl ProcessListingSource {
    /// `ffmpeg` is the program to run for the Windows and macOS listings.
    pub fn new(os: Os, runner: Arc<dyn ProcessRunner>, fs: Arc<dyn FileSystem>, ffmpeg: &str) -> Self {
        Self {
            os,
            runner,
            fs,
            ffmpeg: ffmpeg.to_owned(),
        }
    }

    /// Runs a program to its end; `None` when it is not installed.
    fn run(&self, program: &str, args: Vec<String>) -> PlatformResult<Option<ProcessOutput>> {
        let request = SpawnRequest {
            program: program.to_owned(),
            args,
            ..SpawnRequest::default()
        };
        // A missing program means no listing, not an error
        let mut process = match self.runner.spawn(request) {
            Ok(process) => process,
            Err(PlatformError::NotFound(_)) => return Ok(None),
            Err(other) => return Err(other),
        };
        process.wait().map(Some)
    }

    /// FFmpeg's listing: everything it printed (the exit code is an error by design).
    fn ffmpeg_listing(&self, args: Vec<String>) -> PlatformResult<Option<String>> {
        // Without FFmpeg there is no listing
        let Some(output) = self.run(&self.ffmpeg, args)? else {
            return Ok(None);
        };
        // The device lines are on stderr; stdout is added in case a build prints there; bad UTF-8 is replaced
        let mut text = String::from_utf8_lossy(&output.stderr).into_owned();
        text.push('\n');
        text.push_str(&String::from_utf8_lossy(&output.stdout));
        Ok(Some(text))
    }

    /// `pactl list short sources`; `None` when pactl is missing or PulseAudio does not answer.
    fn pulse_listing(&self) -> PlatformResult<Option<String>> {
        let args = ["list", "short", "sources"].map(String::from).to_vec();
        // pactl is not installed
        let Some(output) = self.run("pactl", args)? else {
            // No listing without it
            return Ok(None);
        };
        // A stopped server exits non-zero: its text is not a source list
        if output.code != Some(0) {
            return Ok(None);
        }
        Ok(Some(String::from_utf8_lossy(&output.stdout).into_owned()))
    }
}

impl DeviceListingSource for ProcessListingSource {
    fn listings(&self) -> PlatformResult<DeviceListings> {
        let mut listings = DeviceListings::default();
        // Each OS lists its devices differently
        match self.os {
            Os::Windows => {
                let args = device_list_args(self.os).unwrap_or_default();
                listings.dshow = self.ffmpeg_listing(args)?;
            }
            Os::Macos => {
                let args = device_list_args(self.os).unwrap_or_default();
                listings.avfoundation = self.ffmpeg_listing(args)?;
            }
            Os::Linux => {
                listings.pulse = self.pulse_listing()?;
                // An unreadable /dev (sandbox) means no cameras
                let entries = self.fs.list(Path::new("/dev")).unwrap_or_default();
                let names: Vec<String> = entries.into_iter().map(|e| e.name).collect();
                listings.v4l2_nodes = video_node_paths(&names);
            }
        }
        Ok(listings)
    }
}

/// `MediaDevices` over a listing source; the catalog is built on the first call and kept until `refresh`.
pub struct ListedMediaDevices {
    os: Os,
    source: Arc<dyn DeviceListingSource>,
    cached: Mutex<Option<DeviceCatalog>>,
}

impl ListedMediaDevices {
    /// Devices of `os` listed by `source`.
    pub fn new(os: Os, source: Arc<dyn DeviceListingSource>) -> Self {
        Self {
            os,
            source,
            cached: Mutex::new(None),
        }
    }

    /// The whole catalog (screens and avfoundation indexes too), listed once until `refresh`.
    pub fn catalog(&self) -> PlatformResult<DeviceCatalog> {
        // A panic in another thread must not hide the cache
        let mut cached = self.cached.lock().unwrap_or_else(PoisonError::into_inner);
        // Served from the cache
        if let Some(catalog) = cached.as_ref() {
            return Ok(catalog.clone());
        }
        // Not listed yet: ask the OS; a failure is not cached, so the next call asks again
        let catalog = build_device_catalog(self.os, &self.source.listings()?);
        *cached = Some(catalog.clone());
        Ok(catalog)
    }
}

/// The platform shape of a catalog device.
fn media_device(device: &CatalogDevice) -> MediaDevice {
    MediaDevice {
        id: device.id.clone(),
        name: device.name.clone(),
    }
}

impl MediaDevices for ListedMediaDevices {
    fn audio_inputs(&self) -> PlatformResult<Vec<MediaDevice>> {
        Ok(self.catalog()?.microphones.iter().map(media_device).collect())
    }

    fn loopback_devices(&self) -> PlatformResult<Vec<MediaDevice>> {
        Ok(self.catalog()?.system_audio.iter().map(media_device).collect())
    }

    fn cameras(&self) -> PlatformResult<Vec<MediaDevice>> {
        Ok(self.catalog()?.cameras.iter().map(media_device).collect())
    }

    fn refresh(&self) -> PlatformResult<()> {
        // Forget the listing so the next call asks the OS again
        *self.cached.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }
}
