//! `WallpaperReader` on Windows: the desktop picture and its layout (R5-02).
//!
//! Original: `SystemParametersInfo(SPI_GETDESKWALLPAPER)` and the `WallpaperStyle` / `TileWallpaper` values of
//! `HKCU\Control Panel\Desktop`. A picture in a format the app does not encode (HEIC, WebP) is read from the JPEG or PNG copy
//! Windows keeps of the wallpaper it shows (`TranscodedWallpaper`).

use super::WindowsPlatform;
use super::support::{os_error, text};
use crate::capture::{DesktopWallpaper, WallpaperLayout, WallpaperReader};
use crate::error::PlatformResult;
use crate::native::frame::sniff;
use std::path::{Path, PathBuf};
use sx_contracts::image::EncodedImage;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::{PCWSTR, w};

/// The layout two registry values stand for.
fn layout(style: Option<&str>, tile: Option<&str>) -> WallpaperLayout {
    // A tiled picture has style 0, like a centred one
    if tile == Some("1") {
        return WallpaperLayout::Tile;
    }
    // 22 spans one picture over all displays: it is cropped to fill, only over a larger area
    match style {
        Some("0") => WallpaperLayout::Center,
        Some("2") => WallpaperLayout::Stretch,
        Some("6") => WallpaperLayout::Fit,
        // 10, 22 and no value (Windows' default)
        _ => WallpaperLayout::Fill,
    }
}

/// A text value of `HKCU\Control Panel\Desktop`.
fn desktop_value(name: PCWSTR) -> Option<String> {
    let mut buffer = [0_u16; 64];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: `size` is the size of the buffer in bytes, and the names are static NUL-terminated text
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Control Panel\\Desktop"),
            name,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    (status == ERROR_SUCCESS).then(|| text(&buffer))
}

/// The file of the desktop picture; `None` for a plain colour.
fn wallpaper_file() -> PlatformResult<Option<PathBuf>> {
    let mut buffer = [0_u16; 1024];
    // SAFETY: the length of the buffer in characters is passed with it
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buffer.len() as u32,
            Some(buffer.as_mut_ptr().cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .map_err(|e| os_error("SPI_GETDESKWALLPAPER", &e))?;
    let path = text(&buffer);
    Ok((!path.is_empty()).then(|| PathBuf::from(path)))
}

/// A picture file in a format the app knows; `None` when it is missing, unreadable or something else.
fn read_picture(file: &Path) -> Option<EncodedImage> {
    let bytes = std::fs::read(file).ok()?;
    let format = sniff(&bytes)?;
    Some(EncodedImage {
        bytes: bytes.into(),
        format,
    })
}

/// The copy Windows keeps of the wallpaper it shows.
fn transcoded() -> Option<PathBuf> {
    let roaming = std::env::var_os("APPDATA")?;
    Some(Path::new(&roaming).join(r"Microsoft\Windows\Themes\TranscodedWallpaper"))
}

impl WallpaperReader for WindowsPlatform {
    fn read(&self) -> PlatformResult<Option<DesktopWallpaper>> {
        // A plain colour has no picture
        let Some(file) = wallpaper_file()? else {
            return Ok(None);
        };
        let image = read_picture(&file).or_else(|| read_picture(&transcoded()?));
        let (style, tile) = (
            desktop_value(w!("WallpaperStyle")),
            desktop_value(w!("TileWallpaper")),
        );
        Ok(image.map(|image| DesktopWallpaper {
            image,
            layout: layout(style.as_deref(), tile.as_deref()),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-CAP-14] the registry values become the wallpaper layout; no value is Windows' default, fill
    #[test]
    fn registry_values_become_the_layout() {
        assert_eq!(layout(Some("0"), Some("1")), WallpaperLayout::Tile);
        assert_eq!(layout(Some("0"), Some("0")), WallpaperLayout::Center);
        assert_eq!(layout(Some("2"), None), WallpaperLayout::Stretch);
        assert_eq!(layout(Some("6"), None), WallpaperLayout::Fit);
        // Fill, span and nothing
        for style in [Some("10"), Some("22"), None] {
            assert_eq!(layout(style, Some("0")), WallpaperLayout::Fill);
        }
    }
}
