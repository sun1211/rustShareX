//! Deflates the emoji pictures table for `src/emoji.rs` (plan v7 card K7-06, decision D-04): the table is 9 MB of SVG text and
//! about 2 MB deflated, and the app inflates it the first time a picture is asked for.

use std::error::Error;
use std::path::PathBuf;

/// The deflate level (0 to 10 for `miniz_oxide`): 9 is the one the card's measurement chose.
const LEVEL: u8 = 9;

fn main() -> Result<(), Box<dyn Error>> {
    // The result changes only with the table or with this file
    println!("cargo:rerun-if-changed=data/emoji-noto.tsv");
    println!("cargo:rerun-if-changed=build.rs");
    // The table as it is in the repository, deflated
    let source = std::fs::read("data/emoji-noto.tsv")?;
    let deflated = miniz_oxide::deflate::compress_to_vec(&source, LEVEL);
    // The size of the text goes first (four bytes), so the app can make its buffer the right size before it inflates
    let mut blob = u32::try_from(source.len())?.to_le_bytes().to_vec();
    blob.extend(deflated);
    // Cargo names the folder that holds what a build script makes
    let out = PathBuf::from(std::env::var("OUT_DIR")?);
    std::fs::write(out.join("emoji-noto.tsv.z"), blob)?;
    Ok(())
}
