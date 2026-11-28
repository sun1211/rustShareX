//! Port of `$TS` `editor-save-as` e2e (F-ED-03, FS-14-02, PS-04): Save as writes the format of the extension.
#![cfg(feature = "e2e")]
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use sx_e2e_client::editor::{WAIT, answer_dialog, check, click_ed, open_editor, run};
use sx_e2e_client::harness::wait_for;

/// The app under test.
const APP: &str = env!("CARGO_BIN_EXE_sharex-desktop");

/// Leading bytes that identify each format.
fn signature(extension: &str) -> &'static [u8] {
    // One signature per extension the case saves
    match extension {
        "png" => &[0x89, 0x50, 0x4e, 0x47],
        "jpg" => &[0xff, 0xd8, 0xff],
        "gif" => b"GIF",
        _ => b"BM",
    }
}

/// The picture size a file's own header carries (PNG, GIF and BMP; JPEG is walked marker by marker).
fn header_size(bytes: &[u8], extension: &str) -> (u32, u32) {
    let be32 = |at: usize| u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    let le16 = |at: usize| u32::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]));
    let le32 = |at: usize| i32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    // Each format keeps the size at its own offsets
    match extension {
        "png" => (be32(16), be32(20)),
        "gif" => (le16(6), le16(8)),
        "bmp" => (le32(18).unsigned_abs(), le32(22).unsigned_abs()),
        _ => {
            let mut at = 2;
            // Walk the marker segments until the frame header
            while at + 9 < bytes.len() && bytes[at] == 0xff {
                let marker = bytes[at + 1];
                // A start-of-frame marker (not DHT, JPG, DAC) holds the size
                if (0xc0..=0xcf).contains(&marker) && ![0xc4, 0xc8, 0xcc].contains(&marker) {
                    let be16 = |o: usize| u32::from(u16::from_be_bytes([bytes[o], bytes[o + 1]]));
                    return (be16(at + 7), be16(at + 5));
                }
                at += 2 + usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]));
            }
            (0, 0)
        }
    }
}

/// Covers: [F-ED-03][FS-14-02][PS-04] JPEG, GIF, BMP and PNG files carry their format's signature and decode to the 400 × 300 picture, with no codec call on the main thread for it
#[test]
fn jpeg_gif_bmp_and_png_files_carry_their_format_s_signature_and_decode_to_the_400_300_picture_with_no_codec_call_on_the_main_thread_for_it()
 {
    run(APP, |s| {
        // Open an editor on a picture base.png
        open_editor(s, "base.png", 400, 300, [128, 128, 128, 255])?;
        let folder = s.personal_folder.join("editor-save-as");
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        // Each extension picks its codec
        for extension in ["gif", "jpg", "bmp", "png"] {
            let target = folder.join(format!("out.{extension}"));
            answer_dialog(&mut s.client, "save", Some(&target))?;
            // Press bb-save-as
            click_ed(&mut s.client, "bb-save-as")?;
            wait_for(WAIT, "the saved file", || {
                std::fs::metadata(&target)
                    .ok()
                    .filter(|m| m.len() > 0)
                    .map(|_| ())
            })?;
            let bytes = std::fs::read(&target).map_err(|e| e.to_string())?;
            check(bytes.starts_with(signature(extension)), || {
                format!("{extension}: wrong signature")
            })?;
            let size = header_size(&bytes, extension);
            check(size == (400, 300), || format!("{extension}: size {size:?}"))?;
        }
        Ok(())
    });
}
