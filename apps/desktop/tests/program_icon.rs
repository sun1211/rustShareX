//! The icon inside the Windows program file (`build.rs`): Task Manager, Explorer and shortcuts show it.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use sx_menu_model::render_logo;

/// The sides of the pictures in the icon file: the small and the large icon of Windows at 100 to 250 %, and the one of Explorer.
const SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

/// Where the icon file is.
fn icon_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/windows/icon.ico")
}

/// The number of `length` little-endian bytes at `at`.
fn number(bytes: &[u8], at: usize, length: usize) -> usize {
    bytes[at..at + length]
        .iter()
        .rev()
        .fold(0, |sum, byte| sum * 256 + usize::from(*byte))
}

/// The PNG pictures of an `.ico` file: its list starts at byte 6, 16 bytes a line, with length and place in the last eight.
fn pictures(ico: &[u8]) -> Vec<&[u8]> {
    (0..number(ico, 4, 2))
        .map(|index| 6 + index * 16)
        .map(|line| &ico[number(ico, line + 12, 4)..][..number(ico, line + 8, 4)])
        .collect()
}

/// Covers: [S-SHELL-01] The icon file shows the logo that the taskbar shows, without a margin, in every size Windows asks for.
#[test]
fn the_icon_file_shows_the_logo_in_every_size() {
    let ico = std::fs::read(icon_path()).unwrap();
    let found: Vec<_> = pictures(&ico)
        .into_iter()
        .map(|png| image::load_from_memory(png).unwrap().to_rgba8())
        .collect();
    assert_eq!(found.iter().map(|p| p.width()).collect::<Vec<_>>(), SIZES);
    // Compare every picture with the logo; the drawing may round a colour differently on another processor
    for picture in found {
        let logo = render_logo(picture.width(), 0);
        assert_eq!(picture.len(), logo.data.len());
        let same = picture
            .iter()
            .zip(logo.data.iter())
            .all(|(a, b)| a.abs_diff(*b) <= 2);
        assert!(same, "the {} px picture is not the logo", picture.width());
    }
}

/// Covers: [S-SHELL-01] The program file holds every picture of the icon file and the list that names them.
#[cfg(all(windows, target_env = "msvc"))]
#[test]
fn the_program_file_holds_the_icon() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_sharex-desktop")).unwrap();
    // Search from the end: the linker puts the resources behind the code, and the file is about 100 MB
    let holds = |part: &[u8]| program.windows(part.len()).rev().any(|window| window == part);
    let ico = std::fs::read(icon_path()).unwrap();
    // The list in the program: the header, then each line with the number of its picture in place of its position
    let mut list = ico[..6].to_vec();
    // Every picture must be there, and its line joins the list
    for (index, png) in pictures(&ico).into_iter().enumerate() {
        assert!(holds(png), "picture {index} is missing");
        list.extend_from_slice(&ico[6 + index * 16..][..12]);
        list.extend_from_slice(&u16::try_from(index + 1).unwrap().to_le_bytes());
    }
    assert!(holds(&list), "the list of the pictures is missing");
}

/// Writes the icon file again after a change of the logo:
/// `cargo test -p sharex-desktop --test program_icon -- --ignored`.
#[test]
#[ignore = "writes packaging/windows/icon.ico"]
fn write_the_icon_file() {
    let count = u16::try_from(SIZES.len()).unwrap();
    // Header: reserved, type 1 (icon), number of pictures
    let mut list: Vec<u8> = [0, 1, count].into_iter().flat_map(u16::to_le_bytes).collect();
    let mut data = Vec::new();
    // Draw each size and append its line and its picture
    for size in SIZES {
        let logo = render_logo(size, 0);
        let picture = image::RgbaImage::from_raw(size, size, logo.data.to_vec()).unwrap();
        let mut png = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let png = png.into_inner();
        // Width and height (0 stands for 256), no palette, one plane, 32 bits a pixel, then length and place
        let side = u8::try_from(size).unwrap_or(0);
        list.extend([side, side, 0, 0, 1, 0, 32, 0]);
        list.extend(u32::try_from(png.len()).unwrap().to_le_bytes());
        let place = 6 + SIZES.len() * 16 + data.len();
        list.extend(u32::try_from(place).unwrap().to_le_bytes());
        data.extend(png);
    }
    list.extend(data);
    std::fs::write(icon_path(), list).unwrap();
}
