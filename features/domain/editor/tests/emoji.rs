//! The emoji pictures table is stored deflated and inflated on first use (plan v7 card K7-06, decision D-04): the data a
//! caller sees is the data of `data/emoji-noto.tsv`, byte for byte.
//!
//! Spec: card K7-06 "same data". Covers: [K7-06]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_feature_editor::emoji::{EMOJI_COUNT, emoji_svg};

/// Covers: [K7-06] every row of the source file comes back from `emoji_svg` as the same text: no row is missing, cut or changed
/// by the compression and the decoding.
#[test]
fn the_decoded_table_equals_the_source() {
    // The source file the build compresses
    let source =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/data/emoji-noto.tsv")).unwrap();
    let mut rows = 0;
    // One `sequence<TAB>svg` row per line
    for line in source.lines() {
        let (sequence, svg) = line.split_once('\t').unwrap();
        rows += 1;
        assert_eq!(emoji_svg(sequence), Some(svg), "the picture of {sequence}");
    }
    // The file holds a picture for every emoji of the catalog
    assert!(rows >= EMOJI_COUNT, "{rows} rows for {EMOJI_COUNT} emojis");
    // A sequence outside the table has no picture
    assert_eq!(emoji_svg("not-a-sequence"), None);
}
