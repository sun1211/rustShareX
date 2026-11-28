//! `Typeface::from_system` finds an installed face, and falls back to the system default for an unknown family.
use sx_raster::{Font, Typeface};

/// Covers: [F-ED-08] text annotations resolve an installed face so they are drawn
#[test]
fn a_system_face_is_found_by_family_and_by_fallback() {
    // A family that is not installed still resolves, to the system default
    for family in ["Arial", "No Such Family 42"] {
        let face = Typeface::from_system(family, false, false).expect("a face");
        let font = Font::new(&face, 20.0).expect("font");
        // The face measures real glyphs
        assert!(font.measure("Hello").width > 20.0, "{family}");
    }
}
