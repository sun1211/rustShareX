//! Puts the icon of the app into the Windows program file. Task Manager, Explorer and shortcuts read it from there; the icon that
//! the main window sets at run time reaches only the title bar and the taskbar.
//!
//! The resource file (`.res`) is written here: the format is a list of small records, and the linker of Visual Studio takes it
//! directly, so no resource compiler and no extra package is needed.

use std::error::Error;
use std::path::PathBuf;

/// The icon file; `tests/program_icon.rs` checks that it shows the logo of the design.
const ICON: &str = "../../packaging/windows/icon.ico";
/// `RT_ICON`: one picture of an icon.
const PICTURE: u16 = 3;
/// `RT_GROUP_ICON`: the list of the pictures of one icon.
const GROUP: u16 = 14;
/// The size of the header of an `.ico` file.
const HEAD: usize = 6;
/// The size of one line of the list in an `.ico` file.
const LINE: usize = 16;

fn main() -> Result<(), Box<dyn Error>> {
    // The result changes only with the icon or with this file
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed=build.rs");
    let target = |key: &str| std::env::var(key).unwrap_or_default();
    // The target decides, not the computer that builds; the GNU linker does not read `.res` files
    if target("CARGO_CFG_TARGET_OS") != "windows" || target("CARGO_CFG_TARGET_ENV") != "msvc" {
        // The other systems take the icon from elsewhere (macOS: `packaging/macos/icon.icns`)
        return Ok(());
    }
    // Cargo names the folder that holds what a build script makes
    let out = PathBuf::from(std::env::var("OUT_DIR")?).join("icon.res");
    std::fs::write(&out, resources(&std::fs::read(ICON)?)?)?;
    println!("cargo:rustc-link-arg-bins={}", out.display());
    Ok(())
}

/// The `.res` file with the pictures of the icon file `ico` and their list.
fn resources(ico: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    const CUT: &str = "the icon file is cut short";
    // An empty record marks the file as a 32-bit resource file
    let mut res = record(0, 0, &[])?;
    // The list in the program is the one of the file, but a line ends with the number of its picture (2 bytes), not its place (4)
    let mut group = ico.get(..HEAD).ok_or(CUT)?.to_vec();
    let count = u16::from_le_bytes([group[4], group[5]]);
    // Copy every picture; the numbers start at 1
    for id in 1..=count {
        let start = HEAD + usize::from(id - 1) * LINE;
        let line = ico.get(start..start + LINE).ok_or(CUT)?;
        // The last eight bytes of a line are the length and the place of the picture
        let length = u32::from_le_bytes([line[8], line[9], line[10], line[11]]) as usize;
        let place = u32::from_le_bytes([line[12], line[13], line[14], line[15]]) as usize;
        let picture = ico.get(place..place + length).ok_or(CUT)?;
        res.extend(record(PICTURE, id, picture)?);
        group.extend_from_slice(&line[..12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    // Windows shows the first icon list of a program, and this is the only one
    res.extend(record(GROUP, 1, &group)?);
    Ok(res)
}

/// One record of a `.res` file: a 32-byte header, then the data filled up to a multiple of four bytes.
fn record(kind: u16, id: u16, data: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut out = u32::try_from(data.len())?.to_le_bytes().to_vec();
    out.extend(32_u32.to_le_bytes());
    // The type and the name: 0xFFFF says that a number follows, not a text
    for number in [kind, id] {
        out.extend([0xff, 0xff]);
        out.extend(number.to_le_bytes());
    }
    // Data version, memory flags, language (0 = any), version and characteristics: none is used
    out.extend([0; 16]);
    out.extend_from_slice(data);
    out.resize(out.len().next_multiple_of(4), 0);
    Ok(out)
}
