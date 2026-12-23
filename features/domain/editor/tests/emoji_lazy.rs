//! Nothing of the emoji pictures table is inflated until a picture is asked for (plan v7 card K7-06): the 9 MB of text would sit
//! on the heap for as long as the app runs. This test is a file of its own so that no other test of the crate asks for a picture
//! first in the same process.
//!
//! Spec: card K7-06 "decoded on first picker use". Covers: [K7-06]

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use sx_feature_editor::emoji::{emoji_summary, emoji_svg, emoji_text, groups, pictures_loaded, search_emoji};

/// Covers: [K7-06] the catalog (names, groups, search, the text of an emoji) is usable with the pictures table still deflated; the
/// first picture asked for inflates it, and a second ask does not change it.
#[test]
fn nothing_is_decoded_at_start() {
    // A new process: nothing was asked for yet
    assert!(!pictures_loaded(), "inflated before anything asked");
    // Everything the picker's list needs except the pictures
    assert!(!groups().is_empty());
    let found = search_emoji("grinning", "All");
    assert!(!found.is_empty());
    assert!(!emoji_text(&found[0]).is_empty());
    assert!(emoji_summary("grinning", "All", found.len()).contains("matches"));
    // The catalog work above did not touch the table
    assert!(!pictures_loaded(), "the catalog inflated the pictures");
    // The first picture inflates it
    let first = emoji_svg("1f600").expect("the grinning face has a picture");
    assert!(pictures_loaded());
    // The same text comes back the second time
    assert_eq!(emoji_svg("1f600"), Some(first));
}
