//! The colour dialog of Windows. Original: `ColorDialog`.

use crate::error::{PlatformError, PlatformResult};
use std::sync::{Mutex, PoisonError};
use windows::Win32::Foundation::COLORREF;
use windows::Win32::UI::Controls::Dialogs::{
    CC_ANYCOLOR, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW, CommDlgExtendedError,
};

/// The custom colours of the dialog, kept while the app runs. The lock also allows one dialog at a time.
static CUSTOM: Mutex<[COLORREF; 16]> = Mutex::new([COLORREF(0x00FF_FFFF); 16]);

/// A colour as Windows stores it: blue, green, red from the high byte down.
fn to_colorref([r, g, b, _]: [u8; 4]) -> COLORREF {
    COLORREF(u32::from_le_bytes([r, g, b, 0]))
}

/// An opaque colour from Windows' form.
fn from_colorref(color: COLORREF) -> [u8; 4] {
    let [r, g, b, _] = color.0.to_le_bytes();
    [r, g, b, 255]
}

/// Asks the user for a colour, starting at `initial`; `None` when the user cancels.
pub fn pick_color(initial: [u8; 4]) -> PlatformResult<Option<[u8; 4]>> {
    let mut custom = CUSTOM.lock().unwrap_or_else(PoisonError::into_inner);
    let mut dialog = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        rgbResult: to_colorref(initial),
        lpCustColors: custom.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN | CC_ANYCOLOR,
        ..CHOOSECOLORW::default()
    };
    // SAFETY: the structure is complete and the 16 custom colours outlive the dialog
    let chosen = unsafe { ChooseColorW(&raw mut dialog) };
    // OK gives the colour
    if chosen.as_bool() {
        return Ok(Some(from_colorref(dialog.rgbResult)));
    }
    // SAFETY: the call has no arguments; 0 means the user cancelled
    let code = unsafe { CommDlgExtendedError() }.0;
    // Any other code is a dialog that could not open
    if code == 0 {
        return Ok(None);
    }
    Err(PlatformError::Io(format!("the colour dialog failed ({code})")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-T-02] red is the low byte of Windows' colour, and the result is opaque
    #[test]
    fn colours_convert_both_ways() {
        assert_eq!(to_colorref([0x12, 0x34, 0x56, 0x78]), COLORREF(0x0056_3412));
        assert_eq!(from_colorref(COLORREF(0x0056_3412)), [0x12, 0x34, 0x56, 255]);
    }
}
