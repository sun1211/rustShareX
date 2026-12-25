//! `GdiPrinter`: prints an image on a Windows printer. Original: `PrintHelper` (`PrintDocument`, which prints through GDI).
//!
//! The picture sits at the top left of the printable area. Its own size is 96 pixels per inch; "fit" only makes it smaller.

use super::support::{bitmap_info, last_error, os_error, wide};
use crate::error::{PlatformError, PlatformResult};
use crate::print::{PrintSettings, Printer};
use sx_contracts::image::RgbaImage;
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Graphics::Gdi::{
    CreateDCW, DEVMODEW, DIB_RGB_COLORS, DM_IN_BUFFER, DM_ORIENTATION, DM_OUT_BUFFER, DMORIENT_LANDSCAPE,
    DMORIENT_PORTRAIT, DeleteDC, GetDeviceCaps, HALFTONE, HDC, HORZRES, LOGPIXELSX, LOGPIXELSY, SRCCOPY,
    SetStretchBltMode, StretchDIBits, VERTRES,
};
use windows::Win32::Graphics::Printing::{
    ClosePrinter, DocumentPropertiesW, GetDefaultPrinterW, OpenPrinterW, PRINTER_HANDLE,
};
use windows::Win32::Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::core::{PCWSTR, PWSTR, w};

/// Prints through GDI.
#[derive(Clone, Copy, Debug, Default)]
pub struct GdiPrinter;

/// The printable size and the resolution of a printer, in its own dots.
#[derive(Clone, Copy, Debug)]
struct Page {
    width: i32,
    height: i32,
    dpi_x: i32,
    dpi_y: i32,
}

/// The size of the picture on the page, in printer dots.
fn printed_size((width, height): (u32, u32), page: Page, fit: bool) -> (i32, i32) {
    let natural = (
        f64::from(width) * f64::from(page.dpi_x) / 96.0,
        f64::from(height) * f64::from(page.dpi_y) / 96.0,
    );
    // Only a picture larger than the page is scaled, by the same factor in both directions
    let factor = if fit {
        (f64::from(page.width) / natural.0)
            .min(f64::from(page.height) / natural.1)
            .min(1.0)
    } else {
        1.0
    };
    let dots = |length: f64| ((length * factor).round() as i32).max(1);
    (dots(natural.0), dots(natural.1))
}

/// The pixels on white paper, in the byte order of a GDI bitmap.
fn on_paper(image: &RgbaImage) -> Vec<u8> {
    image
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|[r, g, b, a]| {
            // Paper shows through what is transparent
            let mix =
                |c: u8| ((u32::from(c) * u32::from(*a) + 255 * (255 - u32::from(*a)) + 127) / 255) as u8;
            [mix(*b), mix(*g), mix(*r), 0]
        })
        .collect()
}

/// The name of the default printer, `NotFound` when there is none.
fn default_printer() -> PlatformResult<Vec<u16>> {
    let mut len = 0_u32;
    // SAFETY: without a buffer the call only tells the length, NUL included
    let _ = unsafe { GetDefaultPrinterW(None, &raw mut len) };
    let mut name = vec![0_u16; len as usize];
    // SAFETY: `len` is the size of the buffer
    let known =
        len > 0 && unsafe { GetDefaultPrinterW(Some(PWSTR(name.as_mut_ptr())), &raw mut len) }.as_bool();
    // No printer is installed
    if !known {
        return Err(PlatformError::NotFound("default printer".into()));
    }
    Ok(name)
}

/// An open printer, closed on drop.
struct OpenPrinter(PRINTER_HANDLE);

impl OpenPrinter {
    /// Opens the printer called `name` (NUL-terminated).
    fn open(name: &[u16]) -> PlatformResult<Self> {
        let mut handle = PRINTER_HANDLE::default();
        // SAFETY: `name` is NUL-terminated and outlives the call
        unsafe { OpenPrinterW(PCWSTR(name.as_ptr()), &raw mut handle, None) }.map_err(|e| {
            // Every other failure to open means Windows does not know or reach this printer
            if e.code() == E_ACCESSDENIED {
                os_error("printer", &e)
            } else {
                PlatformError::NotFound("printer".into())
            }
        })?;
        Ok(Self(handle))
    }

    /// The printer's own settings with the orientation changed. The buffer holds a `DEVMODEW` and the driver's data after it.
    fn settings(&self, name: &[u16], landscape: bool) -> PlatformResult<Vec<u64>> {
        let device = PCWSTR(name.as_ptr());
        // SAFETY: with no mode the call only tells the size of the settings
        let size = unsafe { DocumentPropertiesW(None, self.0, device, None, None, 0) };
        let bytes = usize::try_from(size)
            .ok()
            .filter(|bytes| *bytes >= size_of::<DEVMODEW>())
            .ok_or_else(|| last_error("DocumentProperties"))?;
        // Eight-byte units keep the structure aligned
        let mut buffer = vec![0_u64; bytes.div_ceil(8)];
        let mode = buffer.as_mut_ptr().cast::<DEVMODEW>();
        // DMORIENT_* names the direction
        let direction = if landscape {
            DMORIENT_LANDSCAPE
        } else {
            DMORIENT_PORTRAIT
        };
        // SAFETY: `mode` points to `bytes` aligned bytes, the size the driver asked for; it is a valid DEVMODEW after the first
        // call, and the second call may read and write the same buffer
        let merged = unsafe {
            let read = DocumentPropertiesW(None, self.0, device, Some(mode), None, DM_OUT_BUFFER.0);
            // Only settings the driver filled can be changed
            if read < 0 {
                return Err(last_error("DocumentProperties"));
            }
            (*mode).dmFields |= DM_ORIENTATION;
            (*mode).Anonymous1.Anonymous1.dmOrientation = direction as i16;
            let both = DM_IN_BUFFER.0 | DM_OUT_BUFFER.0;
            DocumentPropertiesW(None, self.0, device, Some(mode), Some(mode.cast_const()), both)
        };
        // The driver refused the change
        if merged < 0 {
            return Err(last_error("DocumentProperties"));
        }
        Ok(buffer)
    }
}

impl Drop for OpenPrinter {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by `open` and is closed once
        let _ = unsafe { ClosePrinter(self.0) };
    }
}

/// The drawing surface of a print job, deleted on drop.
struct PrinterDc(HDC);

impl Drop for PrinterDc {
    fn drop(&mut self) {
        // SAFETY: the context was created by `print_to` and is deleted once
        let _ = unsafe { DeleteDC(self.0) };
    }
}

/// One page with the picture on it.
fn print_page(dc: HDC, image: &RgbaImage, pixels: &[u8], size: (i32, i32)) -> PlatformResult<()> {
    let (width, height) = (image.width as i32, image.height as i32);
    let info = bitmap_info(width, height);
    // SAFETY: the context is a started document; `pixels` holds `width` x `height` pixels as `info` describes them
    let drawn = unsafe {
        // Every step says "failed" with a number that is not positive
        StartPage(dc) > 0 && {
            SetStretchBltMode(dc, HALFTONE);
            let lines = StretchDIBits(
                dc,
                0,
                0,
                size.0,
                size.1,
                0,
                0,
                width,
                height,
                Some(pixels.as_ptr().cast()),
                &raw const info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            lines != 0 && EndPage(dc) > 0
        }
    };
    drawn.then_some(()).ok_or_else(|| last_error("printing the page"))
}

/// Prints on the printer called `name` (NUL-terminated); `output` is a file for printers that ask for one.
pub(super) fn print_to(
    name: &[u16],
    output: Option<&[u16]>,
    image: &RgbaImage,
    settings: &PrintSettings,
) -> PlatformResult<()> {
    let mode = OpenPrinter::open(name)?.settings(name, settings.landscape)?;
    // SAFETY: `name` is NUL-terminated and `mode` holds the settings the driver wrote; both outlive the call
    let dc = PrinterDc(unsafe {
        CreateDCW(
            w!("WINSPOOL"),
            PCWSTR(name.as_ptr()),
            PCWSTR::null(),
            Some(mode.as_ptr().cast()),
        )
    });
    // The driver could not start
    if dc.0.is_invalid() {
        return Err(last_error("CreateDC"));
    }
    // SAFETY: the reads accept any live context
    let page = unsafe {
        Page {
            width: GetDeviceCaps(Some(dc.0), HORZRES),
            height: GetDeviceCaps(Some(dc.0), VERTRES),
            dpi_x: GetDeviceCaps(Some(dc.0), LOGPIXELSX),
            dpi_y: GetDeviceCaps(Some(dc.0), LOGPIXELSY),
        }
    };
    let size = printed_size((image.width, image.height), page, settings.fit_to_page);
    let pixels = on_paper(image);
    let document = DOCINFOW {
        cbSize: size_of::<DOCINFOW>() as i32,
        lpszDocName: w!("ShareX"),
        lpszOutput: output.map_or(PCWSTR::null(), |file| PCWSTR(file.as_ptr())),
        ..DOCINFOW::default()
    };
    // SAFETY: the structure is complete and its texts outlive the call
    let started = unsafe { StartDocW(dc.0, &raw const document) };
    // Refused, or the user closed the printer's own file dialog
    if started <= 0 {
        return Err(last_error("StartDoc"));
    }
    // Each copy is a page of its own: not every driver repeats a job itself
    let printed = (0..settings.copies).try_for_each(|_| print_page(dc.0, image, &pixels, size));
    // A failed page takes the whole job back
    if printed.is_err() {
        // SAFETY: the document was started above and is not used again
        unsafe { AbortDoc(dc.0) };
        // Nothing more to end
        return printed;
    }
    // SAFETY: the document was started above and is ended once
    let ended = unsafe { EndDoc(dc.0) };
    (ended > 0).then_some(()).ok_or_else(|| last_error("EndDoc"))
}

impl Printer for GdiPrinter {
    fn print(&self, image: &RgbaImage, settings: &PrintSettings) -> PlatformResult<()> {
        // Nothing to print, or no copies, is a malformed request
        if settings.copies == 0 || image.width == 0 || image.height == 0 {
            return Err(PlatformError::Invalid("nothing to print".into()));
        }
        // A named printer, or the default one
        let name = match &settings.printer {
            Some(name) => wide(name),
            None => default_printer()?,
        };
        print_to(&name, None, image, settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A4 at 300 dpi.
    const PAGE: Page = Page {
        width: 2480,
        height: 3508,
        dpi_x: 300,
        dpi_y: 300,
    };

    /// Covers: [S-COM-07] the picture keeps its size at 96 pixels per inch; fit only shrinks, in proportion
    #[test]
    fn fit_only_shrinks_and_keeps_the_proportions() {
        // One inch
        assert_eq!(printed_size((96, 192), PAGE, false), (300, 600));
        assert_eq!(printed_size((96, 192), PAGE, true), (300, 600));
        // 1920 x 1080 is 6000 x 3375 dots: the width decides
        assert_eq!(printed_size((1920, 1080), PAGE, false), (6000, 3375));
        assert_eq!(printed_size((1920, 1080), PAGE, true), (2480, 1395));
        // Tall: the height decides
        assert_eq!(printed_size((960, 9600), PAGE, true), (351, 3508));
    }

    /// Covers: [S-COM-07] transparent parts print as paper, in blue, green, red order
    #[test]
    fn transparent_pixels_print_as_paper() {
        let image = RgbaImage {
            width: 3,
            height: 1,
            data: vec![10, 20, 30, 255, 10, 20, 30, 0, 0, 0, 0, 128].into(),
        };
        assert_eq!(
            on_paper(&image),
            [30, 20, 10, 0, 255, 255, 255, 0, 127, 127, 127, 0]
        );
    }
}
