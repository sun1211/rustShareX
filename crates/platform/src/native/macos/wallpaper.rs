//! `WallpaperReader` on macOS: the desktop picture of the main display (R5-02).
//!
//! Original: `IDesktopWallpaperService` / `SystemParametersInfo(SPI_GETDESKWALLPAPER)`. Ported from
//! `$TS adapters/wallpaper.ts`. The file is returned as stored when it is PNG/JPEG/GIF/BMP; HEIC, TIFF and other
//! formats are converted to PNG because `ImageFormat` has no other encodings.

use super::MacPlatform;
use super::support::ns_image_png;
use crate::capture::{DesktopWallpaper, WallpaperLayout, WallpaperReader};
use crate::error::{PlatformError, PlatformResult};
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSImage, NSScreen, NSWorkspace};
use objc2_foundation::{MainThreadMarker, NSDictionary, NSNumber, NSString};
use sx_contracts::image::{EncodedImage, ImageFormat};

/// The format of `bytes` by magic number, `None` for anything the app does not encode.
fn sniff(bytes: &[u8]) -> Option<ImageFormat> {
    // Each format starts with a fixed signature
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(b"GIF8") {
        Some(ImageFormat::Gif)
    } else if bytes.starts_with(b"BM") {
        Some(ImageFormat::Bmp)
    } else {
        None
    }
}

/// The layout from NSWorkspace's desktop-image options.
fn layout(options: Option<Retained<NSDictionary<NSString, AnyObject>>>) -> WallpaperLayout {
    // No options at all
    let Some(options) = options else {
        // No options: the system default is "fill screen"
        return WallpaperLayout::Fill;
    };
    let get = |key: &str| {
        options
            .objectForKey(&NSString::from_str(key))
            .and_then(|v| v.downcast::<NSNumber>().ok())
            .map(|n| n.longLongValue())
    };
    // NSImageScaling: 0 proportionally down (fit), 1 axes independently (stretch), 2 none (centre), 3 up or down
    match get("NSWorkspaceDesktopImageScalingKey") {
        Some(0) => WallpaperLayout::Fit,
        Some(1) => WallpaperLayout::Stretch,
        Some(2) => WallpaperLayout::Center,
        // Scale up or down: "fill" crops, otherwise the whole picture shows (fit)
        Some(3) => {
            // Clipping allowed means fill
            if get("NSWorkspaceDesktopImageAllowClippingKey").unwrap_or(0) != 0 {
                WallpaperLayout::Fill
            } else {
                WallpaperLayout::Fit
            }
        }
        // Unknown scaling values behave like the default
        Some(_) | None => WallpaperLayout::Fill,
    }
}

impl WallpaperReader for MacPlatform {
    fn read(&self) -> PlatformResult<Option<DesktopWallpaper>> {
        // SAFETY: only the main screen object is read; AppKit getters used here do not touch UI state.
        let mtm = MainThreadMarker::new().unwrap_or_else(|| unsafe { MainThreadMarker::new_unchecked() });
        // The main screen, if any
        let Some(screen) = NSScreen::mainScreen(mtm) else {
            // No screen, no wallpaper
            return Ok(None);
        };
        let workspace = NSWorkspace::sharedWorkspace();
        // The desktop picture's file URL, if one is set
        let Some(url) = workspace.desktopImageURLForScreen(&screen) else {
            // No picture set
            return Ok(None);
        };
        // The URL's file path
        let Some(path) = url.path().map(|p| p.to_string()) else {
            // Not a file URL
            return Ok(None);
        };
        // Read the whole file
        let mut bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            // A folder (rotating wallpaper), a missing or unreadable file: there is no single picture to return
            Err(_) => return Ok(None),
        };
        let mut format = sniff(&bytes);
        // HEIC and TIFF wallpapers are re-encoded as PNG through AppKit
        if format.is_none() {
            let image = NSImage::initWithContentsOfURL(NSImage::alloc(), &url);
            let png = image
                .as_ref()
                .and_then(ns_image_png)
                .ok_or_else(|| PlatformError::Io("the wallpaper could not be converted to PNG".into()))?;
            bytes = png;
            format = Some(ImageFormat::Png);
        }
        // Still not a known format after conversion
        let Some(format) = format else {
            // Nothing returnable
            return Ok(None);
        };
        Ok(Some(DesktopWallpaper {
            image: EncodedImage {
                bytes: bytes.into(),
                format,
            },
            layout: layout(workspace.desktopImageOptionsForScreen(&screen)),
        }))
    }
}
