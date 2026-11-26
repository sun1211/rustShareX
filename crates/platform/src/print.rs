//! `Printer`: print an image (architect §7.11). Original: `PrintHelper` and `PrintForm`.

use crate::error::PlatformResult;
use sx_contracts::image::RgbaImage;

/// Print settings of the print tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintSettings {
    /// Printer name; `None` is the default printer.
    pub printer: Option<String>,
    /// Number of copies, at least 1.
    pub copies: u32,
    /// Landscape instead of portrait.
    pub landscape: bool,
    /// Scale the image down to fit the page.
    pub fit_to_page: bool,
}

/// Sends an image to a printer.
pub trait Printer: Send + Sync {
    /// Prints `image`; zero copies or an empty image is `Invalid`.
    fn print(&self, image: &RgbaImage, settings: &PrintSettings) -> PlatformResult<()>;
}
