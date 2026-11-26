//! R3-02: self-tests of the golden-image harness with known differences.

// Tests assert with unwrap/panic on purpose.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;
use sx_test_support::golden::{GoldenError, GoldenStore};
use sx_test_support::images::{
    ImageError, Rgba, Tolerance, compare_images, decode_png, diff_image, encode_png,
};

/// A fresh scratch folder below the cargo target dir.
fn scratch(label: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("golden-selftest")
        .join(label);
    // Start empty so earlier runs cannot satisfy a "missing" or "written" assertion.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A store whose Rust goldens and artefacts live in a scratch folder, reading the real oracle.
fn store(label: &str, bless: bool) -> GoldenStore {
    let real = GoldenStore::from_env();
    let dir = scratch(label);
    GoldenStore {
        golden_dir: dir.join("golden"),
        oracle_dir: real.oracle_dir,
        out_dir: dir.join("out"),
        bless,
    }
}

/// A `w`x`h` image with a deterministic gradient.
fn gradient(w: u32, h: u32) -> Rgba {
    let mut data = Vec::new();
    // One pixel per index, a deterministic gradient.
    for i in 0..(w * h) {
        data.extend_from_slice(&[(i % 251) as u8, (i % 13) as u8 * 10, 7, 255]);
    }
    Rgba::new(w, h, data).unwrap()
}

/// `image` with channel `channel` of pixel `index` moved by `delta`.
fn nudged(image: &Rgba, index: usize, channel: usize, delta: u8) -> Rgba {
    let mut data = image.data().to_vec();
    data[index * 4 + channel] = data[index * 4 + channel].wrapping_add(delta);
    Rgba::new(image.width(), image.height(), data).unwrap()
}

#[test]
fn identical_images_pass_with_infinite_psnr() {
    // Identical inputs must measure as zero difference and pass even the exact tolerance.
    let a = gradient(8, 8);
    let diff = compare_images(&a, &a.clone(), Tolerance::EXACT).unwrap();
    assert_eq!(diff.differing_pixels, 0);
    assert_eq!(diff.max_channel_delta, 0);
    assert!(diff.psnr.is_infinite());
    assert!(diff.within(Tolerance::EXACT));
}

#[test]
fn one_pixel_change_fails_exact_with_a_useful_message() {
    let store = store("one-pixel", true);
    let golden = gradient(8, 4);
    // Bless the golden, then check a copy with pixel 10 (x=2, y=1) changed.
    store.check("blur/case", &golden, Tolerance::EXACT).unwrap();
    let strict = GoldenStore {
        bless: false,
        ..store.clone()
    };
    strict.check("blur/case", &golden, Tolerance::EXACT).unwrap();
    let bad = nudged(&golden, 10, 0, 5);
    let message = strict
        .check("blur/case", &bad, Tolerance::EXACT)
        .unwrap_err()
        .to_string();
    // The message names the golden, the counts, the position and the artefacts.
    assert!(message.contains("\"blur/case\""), "{message}");
    assert!(message.contains("1 of 32 pixels"), "{message}");
    assert!(message.contains("max channel delta 5"), "{message}");
    assert!(message.contains("(2, 1)"), "{message}");
    assert!(message.contains("blur/case.diff.png"), "{message}");
    // The diff picture marks exactly that pixel red.
    let diff = decode_png(&std::fs::read(strict.out_dir.join("blur/case.diff.png")).unwrap()).unwrap();
    assert_eq!(&diff.data()[10 * 4..10 * 4 + 4], &[255, 0, 0, 255]);
    assert_ne!(&diff.data()[11 * 4..11 * 4 + 4], &[255, 0, 0, 255]);
    let actual = decode_png(&std::fs::read(strict.out_dir.join("blur/case.actual.png")).unwrap()).unwrap();
    assert_eq!(actual, bad);
}

#[test]
fn channel_delta_boundary_is_inclusive() {
    let a = gradient(4, 4);
    let tol = Tolerance {
        max_channel_delta: 2,
        max_differing_ratio: 0.0,
    };
    // Exactly the allowed delta passes, one more fails.
    assert!(compare_images(&nudged(&a, 3, 1, 2), &a, tol).unwrap().within(tol));
    let over = compare_images(&nudged(&a, 3, 1, 3), &a, tol).unwrap();
    assert!(!over.within(tol));
    assert_eq!(over.differing_pixels, 1);
}

#[test]
fn differing_ratio_boundary_is_inclusive() {
    // 1000 pixels at 0.1%: one differing pixel is allowed, two are not.
    let a = gradient(40, 25);
    let one = compare_images(&nudged(&a, 0, 0, 9), &a, Tolerance::FLOAT).unwrap();
    assert!(one.within(Tolerance::FLOAT), "{one:?}");
    let two = nudged(&nudged(&a, 0, 0, 9), 1, 0, 9);
    assert!(
        !compare_images(&two, &a, Tolerance::FLOAT)
            .unwrap()
            .within(Tolerance::FLOAT)
    );
}

#[test]
fn missing_golden_is_an_error_not_a_pass() {
    let store = store("missing", false);
    let err = store
        .check("nothing_here/default", &gradient(2, 2), Tolerance::EXACT)
        .unwrap_err();
    assert!(matches!(err, GoldenError::Missing { .. }), "{err}");
    assert!(err.to_string().contains("UPDATE_GOLDENS=1"), "{err}");
}

#[test]
fn size_mismatch_is_reported_with_both_sizes() {
    let err = compare_images(&gradient(4, 3), &gradient(3, 4), Tolerance::FLOAT).unwrap_err();
    assert!(matches!(err, ImageError::SizeMismatch { .. }));
    assert!(err.to_string().contains("actual 4x3, expected 3x4"), "{err}");
    assert!(diff_image(&gradient(4, 3), &gradient(3, 4), Tolerance::EXACT).is_err());
    // The same through the store.
    let store = store("size", true);
    store.check("fx/a", &gradient(4, 3), Tolerance::EXACT).unwrap();
    let err = store.check("fx/a", &gradient(3, 4), Tolerance::EXACT);
    // Blessing is on but the size differs: the PNG golden is replaced, so re-check strictly instead.
    assert!(err.is_ok());
    let strict = GoldenStore {
        bless: false,
        ..store
    };
    let err = strict
        .check("fx/a", &gradient(4, 3), Tolerance::EXACT)
        .unwrap_err();
    assert!(matches!(err, GoldenError::Size { .. }), "{err}");
}

#[test]
fn bless_writes_a_new_golden_and_refuses_oracle_ones() {
    let store = store("bless", true);
    let image = gradient(5, 5);
    store.check("rustonly/default", &image, Tolerance::EXACT).unwrap();
    assert!(store.golden_dir.join("rustonly/default.png").is_file());
    // A differing image is blessed over the Rust golden too.
    store
        .check("rustonly/default", &nudged(&image, 0, 0, 1), Tolerance::EXACT)
        .unwrap();
    // An oracle golden is never rewritten, even when the image differs.
    let source = store.oracle_source("invert").unwrap();
    let err = store
        .check("invert/default", &source, Tolerance::EXACT)
        .unwrap_err();
    assert!(matches!(err, GoldenError::BlessRefused(_)), "{err}");
}

#[test]
fn bad_names_are_refused() {
    let store = store("names", false);
    // Each malformed name must be rejected before any file is touched.
    for name in ["no_slash", "../x/y", "a/../b", "a/b/c", ""] {
        let err = store.check(name, &gradient(1, 1), Tolerance::EXACT).unwrap_err();
        assert!(matches!(err, GoldenError::BadName(_)), "{name}: {err}");
    }
}

#[test]
fn png_round_trips() {
    let image = gradient(7, 3);
    assert_eq!(decode_png(&encode_png(&image).unwrap()).unwrap(), image);
    assert!(decode_png(b"not a png").is_err());
    assert!(Rgba::new(2, 2, vec![0; 3]).is_err());
}

#[test]
fn real_oracle_goldens_pass_through_and_fail_when_perturbed() {
    // A trivial pass-through "effect": the actual image is the golden itself.
    let store = store("oracle", false);
    // Several real exported goldens, across categories and parameter sets.
    for name in [
        "invert/default",
        "brightness/default",
        "grayscale/max",
        "gaussian_blur/default",
    ] {
        let golden = store.load(name).unwrap();
        store.check(name, &golden, Tolerance::EXACT).unwrap();
        // One changed channel must be caught.
        let bad = nudged(&golden, 0, 2, 1);
        assert!(store.check(name, &bad, Tolerance::EXACT).is_err(), "{name}");
        // And an image of another size is a size error.
        let err = store.check(name, &gradient(3, 3), Tolerance::EXACT).unwrap_err();
        assert!(matches!(err, GoldenError::Size { .. }), "{name}: {err}");
    }
    // The 16x12 source is exported next to the results.
    let source = store.oracle_source("invert").unwrap();
    assert_eq!((source.width(), source.height()), (16, 12));
    // An unknown case of a known effect is missing.
    assert!(matches!(
        store.check("invert/nope", &source, Tolerance::EXACT).unwrap_err(),
        GoldenError::Missing { .. }
    ));
}

#[test]
fn hash_only_golden_compares_the_digest() {
    // A synthetic oracle folder: one 1x1 case that stores only sha256 of four zero bytes.
    let dir = scratch("hash");
    std::fs::create_dir_all(dir.join("oracle/filters")).unwrap();
    std::fs::write(
        dir.join("oracle/filters/big.json"),
        r#"{"results":{"default":{"width":1,"height":1,"sha256":"df3f619804a92fdb4057192dc43dd748ea778adc52bc498ce80524c014b81119"}}}"#,
    )
    .unwrap();
    let store = GoldenStore {
        golden_dir: dir.join("golden"),
        oracle_dir: dir.join("oracle"),
        out_dir: dir.join("out"),
        bless: false,
    };
    let zero = Rgba::new(1, 1, vec![0; 4]).unwrap();
    store.check("big/default", &zero, Tolerance::EXACT).unwrap();
    let err = store
        .check("big/default", &nudged(&zero, 0, 0, 1), Tolerance::EXACT)
        .unwrap_err();
    assert!(matches!(err, GoldenError::HashMismatch { .. }), "{err}");
    assert!(store.out_dir.join("big/default.actual.png").is_file());
    // Hash-only goldens have no pixels to load.
    assert!(store.load("big/default").is_err());
}

#[test]
fn assert_golden_macro_passes_on_a_match() {
    let store = GoldenStore::from_env();
    let golden = store.load("invert/default").unwrap();
    sx_test_support::assert_golden!("invert/default", &golden, Tolerance::EXACT);
}

#[test]
#[should_panic(expected = "differs")]
fn assert_golden_macro_panics_on_a_difference() {
    let store = GoldenStore::from_env();
    let bad = nudged(&store.load("invert/default").unwrap(), 0, 0, 1);
    sx_test_support::assert_golden!("invert/default", &bad, Tolerance::EXACT);
}
