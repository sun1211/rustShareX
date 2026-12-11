//! The Debug ▸ Test entries that upload: what each one sends, free of effects (the command in the parent module starts the
//! tasks).
//!
//! Original: `MainWindowIntegration.Execute` (`TestImageUpload`, `TestTextUpload`, `TestFileUpload`, `TestUrlShortener`,
//! `TestUrlSharing`). Ported from: `$TS apps/desktop/src/main/test-uploads.ts`.

use serde::{Deserialize, Serialize};
use sx_raster::{RasterError, RgbaImage};

/// The Debug entries that upload, named as the menu names them (`DebugCommand::name`).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum DebugTest {
    /// `TestImageUpload`: the logo goes to the image destination.
    TestImageUpload,
    /// `TestTextUpload`: a fixed text goes to the text destination.
    TestTextUpload,
    /// `TestFileUpload`: the logo goes through the file uploader to the file destination.
    TestFileUpload,
    /// `TestUrlShortener`: the website link goes to the URL shortener.
    TestUrlShortener,
    /// `TestUrlSharing`: the website link goes to the URL sharing service.
    TestUrlSharing,
}

/// The text of the text test (original: `Strings.MainForm_tsmiTestTextUpload_Click_Text_upload_test`).
pub const TEST_TEXT: &str = "Text upload test";

/// The link of the shortener and sharing tests (original: `Links.Website`).
pub const TEST_URL: &str = "https://getsharex.com";

/// Side of the picture the image tests send, in pixels (`$TS` `LOGO_SIZE`).
const LOGO_SIZE: u32 = 256;

/// The picture the image tests send: a filled disc in the ShareX blue (`#09AAFF`) on a transparent square.
///
/// DEVIATION: the original sends `ShareXResources.Logo`; `$TS` draws the tray icon at this size (`renderTrayIcon`), which is
/// the same disc. That renderer lives in `sx-menu-model`, which this feature does not depend on, so the disc is drawn here.
pub fn logo() -> Result<RgbaImage, RasterError> {
    let side = f64::from(LOGO_SIZE);
    // The centre and the radius of the disc, measured on pixel centres like the tray icon's
    let (centre, radius) = ((side - 1.0) / 2.0, side / 2.0 - 0.5);
    let mut data = Vec::new();
    // Row by row, pixel by pixel
    for y in 0..LOGO_SIZE {
        for x in 0..LOGO_SIZE {
            let inside = (f64::from(x) - centre).hypot(f64::from(y) - centre) <= radius;
            // A pixel whose centre lies inside the circle is the opaque blue, any other one is transparent
            data.extend_from_slice(if inside {
                &[9, 170, 255, 255]
            } else {
                &[0, 0, 0, 0]
            });
        }
    }
    RgbaImage::new(LOGO_SIZE, LOGO_SIZE, data)
}
