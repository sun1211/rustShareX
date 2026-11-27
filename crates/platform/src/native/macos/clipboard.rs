//! `Clipboard` on macOS: the general `NSPasteboard` (R5-03).
//!
//! Original: `ClipboardHelpers` over `System.Windows.Forms.Clipboard`. Ported from `$TS adapters/clipboard.ts`.
//! Types are written as UTIs: `public.utf8-plain-text`, `public.png`, `public.tiff`, `public.html`, `public.file-url`.

use super::MacPlatform;
use crate::clipboard::{Clipboard, ClipboardKind};
use crate::error::{PlatformError, PlatformResult};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSPasteboard, NSPasteboardType, NSPasteboardWriting,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSString, NSURL};
use std::path::PathBuf;
use sx_contracts::image::{EncodedImage, ImageFormat};

/// The eight bytes that start every PNG file.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// A pasteboard type from its UTI text.
fn uti(name: &str) -> Retained<NSPasteboardType> {
    NSString::from_str(name)
}

/// The general pasteboard.
fn board() -> Retained<NSPasteboard> {
    NSPasteboard::generalPasteboard()
}

/// The pasteboard after `clearContents`, which every write starts with (a write replaces whatever was there).
fn cleared() -> Retained<NSPasteboard> {
    let board = board();
    board.clearContents();
    board
}

/// Writes `value` as a string of type `name`, `Io` when the pasteboard refuses it.
fn put_string(name: &str, value: &str) -> PlatformResult<()> {
    let board = cleared();
    // `setString:forType:` answers false when the pasteboard did not take the value
    if board.setString_forType(&NSString::from_str(value), &uti(name)) {
        return Ok(());
    }
    Err(PlatformError::Io(format!("the pasteboard refused {name}")))
}

/// Re-encodes image data of any type AppKit knows (TIFF, HEIC) as PNG, `None` when it is not an image.
fn to_png(data: &NSData) -> Option<Vec<u8>> {
    let rep = NSBitmapImageRep::imageRepWithData(data)?;
    // SAFETY: an empty property dictionary is a valid argument of representationUsingType:properties:.
    let png =
        unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    Some(png.to_vec())
}

impl Clipboard for MacPlatform {
    fn supports(&self) -> Vec<ClipboardKind> {
        vec![
            ClipboardKind::Text,
            ClipboardKind::Image,
            ClipboardKind::Files,
            ClipboardKind::Html,
        ]
    }

    fn read_text(&self) -> PlatformResult<Option<String>> {
        Ok(board()
            .stringForType(&uti("public.utf8-plain-text"))
            .map(|s| s.to_string()))
    }

    fn write_text(&self, text: &str) -> PlatformResult<()> {
        put_string("public.utf8-plain-text", text)
    }

    fn read_image(&self) -> PlatformResult<Option<EncodedImage>> {
        let board = board();
        // A PNG is returned as stored, so the round trip is pixel-exact
        if let Some(data) = board.dataForType(&uti("public.png")) {
            return Ok(Some(EncodedImage {
                bytes: data.to_vec().into(),
                format: ImageFormat::Png,
            }));
        }
        // Other apps put TIFF (screenshots, copied images): convert it
        let Some(tiff) = board.dataForType(&uti("public.tiff")) else {
            return Ok(None);
        };
        Ok(to_png(&tiff).map(|png| EncodedImage {
            bytes: png.into(),
            format: ImageFormat::Png,
        }))
    }

    fn write_image(&self, png: &[u8]) -> PlatformResult<()> {
        // Only a real PNG that AppKit can decode is accepted
        if !png.starts_with(&PNG_SIGNATURE) {
            return Err(PlatformError::Invalid("the bytes are not a PNG".into()));
        }
        let data = NSData::with_bytes(png);
        // Not decodable by AppKit
        let Some(rep) = NSBitmapImageRep::imageRepWithData(&data) else {
            // Nothing is written
            return Err(PlatformError::Invalid("the PNG cannot be decoded".into()));
        };
        let board = cleared();
        // Readers of the PNG type get the original bytes; TIFF readers (most apps) get the AppKit conversion
        let png_ok = board.setData_forType(Some(&data), &uti("public.png"));
        let tiff_ok = rep
            .TIFFRepresentation()
            .is_some_and(|tiff| board.setData_forType(Some(&tiff), &uti("public.tiff")));
        // The PNG is the contract; a missing TIFF only hurts other apps
        if png_ok && tiff_ok {
            return Ok(());
        }
        Err(PlatformError::Io("the pasteboard refused the image".into()))
    }

    fn read_files(&self) -> PlatformResult<Vec<PathBuf>> {
        let mut out = Vec::new();
        // Each pasteboard item may carry one file URL
        for item in board().pasteboardItems().iter().flat_map(|items| items.to_vec()) {
            // An item may carry no file URL
            let Some(text) = item.stringForType(&uti("public.file-url")) else {
                // Items without a file URL (plain text, images) are not files
                continue;
            };
            // The URL text is percent-encoded; NSURL decodes it into a path
            if let Some(path) = NSURL::URLWithString(&text).and_then(|url| url.path()) {
                out.push(PathBuf::from(path.to_string()));
            }
        }
        Ok(out)
    }

    fn write_files(&self, paths: &[PathBuf]) -> PlatformResult<()> {
        // Nothing to copy is a caller bug, not an empty clipboard (that is `clear`)
        if paths.is_empty() {
            return Err(PlatformError::Invalid("no files to copy".into()));
        }
        let mut urls: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = Vec::new();
        // Every path must be absolute so the URL means the same file for any reader
        for path in paths {
            // Relative paths mean different files to different readers
            if !path.is_absolute() {
                // Rejected before anything is written
                return Err(PlatformError::Invalid(format!(
                    "not an absolute path: {}",
                    path.display()
                )));
            }
            let text = path.to_string_lossy();
            let url = NSURL::fileURLWithPath(&NSString::from_str(&text));
            urls.push(ProtocolObject::from_retained(url));
        }
        let board = cleared();
        // `writeObjects:` adds one pasteboard item per URL
        if board.writeObjects(&NSArray::from_retained_slice(&urls)) {
            return Ok(());
        }
        Err(PlatformError::Io("the pasteboard refused the files".into()))
    }

    fn read_html(&self) -> PlatformResult<Option<String>> {
        Ok(board().stringForType(&uti("public.html")).map(|s| s.to_string()))
    }

    fn write_html(&self, html: &str) -> PlatformResult<()> {
        put_string("public.html", html)
    }

    fn clear(&self) -> PlatformResult<()> {
        cleared();
        Ok(())
    }
}
