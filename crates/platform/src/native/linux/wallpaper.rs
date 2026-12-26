//! `WallpaperReader` on Linux: the picture named in the settings of GNOME or Cinnamon, read with `gsettings` (R5-02).
//!
//! Original: `SystemParametersInfo(SPI_GETDESKWALLPAPER)` and the registry's wallpaper style. X11 has no such call; the
//! setting belongs to the desktop, so on a desktop this does not know the answer is "none".

use super::LinuxPlatform;
use crate::capture::{DesktopWallpaper, WallpaperLayout, WallpaperReader};
use crate::error::PlatformResult;
use crate::native::frame::sniff;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use sx_contracts::image::EncodedImage;

/// The settings group of the desktop named by `XDG_CURRENT_DESKTOP`.
fn schema(desktop: &str) -> Option<&'static str> {
    let is = |name: &str| desktop.split(':').any(|part| part.eq_ignore_ascii_case(name));
    // Cinnamon keeps its own copy of the settings GNOME introduced
    if is("X-Cinnamon") || is("Cinnamon") {
        Some("org.cinnamon.desktop.background")
    } else if is("GNOME") || is("Unity") || is("Budgie") {
        Some("org.gnome.desktop.background")
    } else {
        None
    }
}

/// One setting as text without its quotes; `None` when `gsettings` or the setting does not exist.
fn setting(schema: &str, key: &str) -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", schema, key])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let value = text.trim().trim_matches('\'').to_owned();
    (output.status.success() && !value.is_empty()).then_some(value)
}

/// The path of a `file://` address (percent-encoded), `None` for any other address.
pub(super) fn file_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?.as_bytes();
    let mut out = Vec::with_capacity(rest.len());
    let mut at = 0;
    // `%20` is one byte written as three characters
    while let Some(&byte) = rest.get(at) {
        let code = rest
            .get(at + 1..at + 3)
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        // A lone percent sign stays as it is
        match code.filter(|_| byte == b'%') {
            Some(decoded) => {
                out.push(decoded);
                at += 3;
            }
            None => {
                out.push(byte);
                at += 1;
            }
        }
    }
    Some(PathBuf::from(OsString::from_vec(out)))
}

/// The layout behind `picture-options`; `None` when the desktop shows no picture.
fn layout(options: &str) -> Option<WallpaperLayout> {
    match options {
        "none" => None,
        "wallpaper" => Some(WallpaperLayout::Tile),
        "centered" => Some(WallpaperLayout::Center),
        "scaled" => Some(WallpaperLayout::Fit),
        "stretched" => Some(WallpaperLayout::Stretch),
        // "zoom" is the default, "spanned" zooms over all displays
        _ => Some(WallpaperLayout::Fill),
    }
}

impl WallpaperReader for LinuxPlatform {
    fn read(&self) -> PlatformResult<Option<DesktopWallpaper>> {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        // Each step may have no answer, and then there is no wallpaper to return
        let found = schema(&desktop).and_then(|schema| {
            let dark = setting("org.gnome.desktop.interface", "color-scheme")
                .is_some_and(|scheme| scheme == "prefer-dark");
            let layout = layout(&setting(schema, "picture-options").unwrap_or_default())?;
            // The dark style has a picture of its own (not on Cinnamon)
            let uri = dark
                .then(|| setting(schema, "picture-uri-dark"))
                .flatten()
                .or_else(|| setting(schema, "picture-uri"))?;
            // A missing file and a format other than PNG, JPEG, GIF or BMP (slide shows are XML) are no picture
            let bytes = std::fs::read(file_of(&uri)?).ok()?;
            let format = sniff(&bytes)?;
            Some(DesktopWallpaper {
                image: EncodedImage {
                    bytes: bytes.into(),
                    format,
                },
                layout,
            })
        });
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-CAP-14] the desktop's own names of the settings, addresses and layouts.
    #[test]
    fn the_settings_of_the_desktop_are_understood() {
        // The names that `XDG_CURRENT_DESKTOP` holds in practice
        assert_eq!(schema("ubuntu:GNOME"), Some("org.gnome.desktop.background"));
        assert_eq!(schema("X-Cinnamon"), Some("org.cinnamon.desktop.background"));
        assert_eq!(schema("KDE"), None);
        assert_eq!(schema(""), None);
        assert_eq!(
            file_of("file:///a%20b/100%25.png"),
            Some(PathBuf::from("/a b/100%.png"))
        );
        assert_eq!(file_of("file:///50%"), Some(PathBuf::from("/50%")));
        assert_eq!(file_of("https://x/y.png"), None);
        assert_eq!(layout("none"), None);
        assert_eq!(layout("zoom"), Some(WallpaperLayout::Fill));
        assert_eq!(layout("wallpaper"), Some(WallpaperLayout::Tile));
        assert_eq!(layout("scaled"), Some(WallpaperLayout::Fit));
    }
}
