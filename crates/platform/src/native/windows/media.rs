//! `MediaDevices` on Windows: the DirectShow audio and video inputs (R8-02).
//!
//! Original: `FFmpegHelper.GetDShowDevices`. FFmpeg's `dshow` input opens a device by its friendly name, so the id is that name,
//! read from the same DirectShow categories FFmpeg lists.

use super::WindowsPlatform;
use super::support::{in_apartment, os_error};
use crate::error::PlatformResult;
use crate::media::{MediaDevice, MediaDevices};
use std::collections::BTreeSet;
use std::sync::{Mutex, PoisonError};
use windows::Win32::Media::DirectShow::ICreateDevEnum;
use windows::Win32::Media::MediaFoundation::{
    CLSID_AudioInputDeviceCategory, CLSID_SystemDeviceEnum, CLSID_VideoInputDeviceCategory,
};
use windows::Win32::System::Com::StructuredStorage::IPropertyBag;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, IBindCtx, IErrorLog, IMoniker,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, GUID, w};

/// The three lists of one enumeration of the OS.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Listing {
    /// Audio inputs that do not carry the speakers' sound.
    inputs: Vec<MediaDevice>,
    /// Audio inputs that do.
    loopbacks: Vec<MediaDevice>,
    cameras: Vec<MediaDevice>,
}

/// The listing asked from the OS until `refresh` forgets it.
static CACHE: Mutex<Option<Listing>> = Mutex::new(None);

/// A DirectShow device that loops the system sound back, by name, case-insensitive.
///
/// Twin of `is_windows_loopback` in `libs/recording-model/src/devices.rs` (this crate may not depend on that library): keep the
/// two name lists identical.
fn is_loopback(name: &str) -> bool {
    let lower = name.to_lowercase();
    ["virtual-audio-capturer", "stereo mix", "what u hear", "loopback"]
        .iter()
        .any(|key| lower.contains(key))
}

/// Devices from names, in order: the id is the name. A repeated name keeps its first device, and an empty one cannot be opened.
fn devices_of<'a>(names: impl Iterator<Item = &'a String>) -> Vec<MediaDevice> {
    let mut seen = BTreeSet::new();
    names
        .filter(|name| !name.is_empty() && seen.insert(name.as_str()))
        .map(|name| MediaDevice {
            id: name.clone(),
            name: name.clone(),
        })
        .collect()
}

/// The three lists from the names of the audio and video inputs.
fn listing_of(audio: &[String], video: &[String]) -> Listing {
    Listing {
        inputs: devices_of(audio.iter().filter(|name| !is_loopback(name))),
        loopbacks: devices_of(audio.iter().filter(|name| is_loopback(name))),
        cameras: devices_of(video.iter()),
    }
}

/// The friendly name of a device, `None` for one that has none.
fn friendly_name(device: &IMoniker) -> Option<String> {
    // SAFETY: no bind context and no moniker to the left, as documented for a device moniker
    let bag: IPropertyBag = unsafe { device.BindToStorage(None::<&IBindCtx>, None::<&IMoniker>) }.ok()?;
    let mut value = VARIANT::default();
    // SAFETY: `value` is an empty variant the call fills; it frees itself
    unsafe { bag.Read(w!("FriendlyName"), &raw mut value, None::<&IErrorLog>) }.ok()?;
    BSTR::try_from(&value).ok().map(|name| name.to_string())
}

/// The friendly names of one DirectShow category, in the OS's order.
fn names_of(category: &GUID) -> PlatformResult<Vec<String>> {
    let failed = |e: windows::core::Error| os_error("DirectShow devices", &e);
    // SAFETY: the class implements the interface; the calling thread is in a COM apartment
    let system: ICreateDevEnum =
        unsafe { CoCreateInstance(&CLSID_SystemDeviceEnum, None, CLSCTX_INPROC_SERVER) }.map_err(failed)?;
    let mut found = None;
    // SAFETY: both pointers are valid for the call
    unsafe { system.CreateClassEnumerator(category, &raw mut found, 0) }.map_err(failed)?;
    // An empty category has no enumerator
    let Some(found) = found else {
        return Ok(Vec::new());
    };
    let mut names = Vec::new();
    // One device at a time until the category ends
    loop {
        let mut device = [None];
        // SAFETY: the slice has room for the one element that is asked for
        let _ = unsafe { found.Next(&mut device, None) };
        // No more devices
        let [Some(device)] = device else {
            // No more devices
            return Ok(names);
        };
        names.extend(friendly_name(&device));
    }
}

/// The listing now: the cached one, or a fresh enumeration that is kept until `refresh`.
fn listing() -> PlatformResult<Listing> {
    // The cache is a whole listing or none, whatever a panicking thread did
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    // Served from the cache
    if let Some(known) = cache.as_ref() {
        return Ok(known.clone());
    }
    let fresh = in_apartment(COINIT_MULTITHREADED, || {
        Ok(listing_of(
            &names_of(&CLSID_AudioInputDeviceCategory)?,
            &names_of(&CLSID_VideoInputDeviceCategory)?,
        ))
    })?;
    *cache = Some(fresh.clone());
    Ok(fresh)
}

impl MediaDevices for WindowsPlatform {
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
        *CACHE.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-REC-17] names split into microphones and loopbacks; repeated and empty names are left out
    #[test]
    fn names_split_into_microphones_and_loopbacks() {
        // The driver's names, with one repeated and one empty
        let audio = [
            "Mic (USB)",
            "Stereo Mix (Realtek)",
            "",
            "Mic (USB)",
            "virtual-audio-capturer",
        ]
        .map(str::to_owned);
        let listing = listing_of(&audio, &["Webcam".to_owned()]);
        let ids = |list: &[MediaDevice]| list.iter().map(|d| d.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&listing.inputs), ["Mic (USB)"]);
        assert_eq!(
            ids(&listing.loopbacks),
            ["Stereo Mix (Realtek)", "virtual-audio-capturer"]
        );
        assert_eq!(ids(&listing.cameras), ["Webcam"]);
    }
}
