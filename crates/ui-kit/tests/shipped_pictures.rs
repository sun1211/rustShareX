//! Licence files of the pictures and fonts the app ships (plan v8 RL-AP-09, ADR 0025).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

/// Extensions of art that needs a licence: cursors, wallpapers, icons, fonts and videos.
const ART: [&str; 12] = [
    "png", "jpg", "jpeg", "webp", "gif", "svg", "cur", "ani", "icns", "mp4", "ttf", "otf",
];

/// Folders with shipped art below `dir` that hold no licence file; test data and build output do not ship.
fn unlicensed(dir: &Path, out: &mut Vec<PathBuf>, seen: &mut usize) {
    let mut art = false;
    let mut licensed = false;
    // Look at every file and folder of this level
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_lowercase();
        // A folder is judged by its own files
        if path.is_dir() {
            // Test data and build output never reach a user
            if !["tests", "target", "fixtures"].contains(&name.as_str()) {
                unlicensed(&path, out, seen);
            }
            continue;
        }
        art |= ART.iter().any(|ext| name.ends_with(&format!(".{ext}")));
        licensed |= name.starts_with("license") || name.starts_with("ofl");
    }
    *seen += usize::from(art);
    // Art needs its licence beside it
    if art && !licensed {
        out.push(dir.to_owned());
    }
}

/// Covers: [F-RL-AP-09]
#[test]
fn every_folder_with_shipped_art_has_its_licence_file() {
    // RL-AP-09: no unlicensed art ships; licensed assets keep their licence files
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut missing, mut seen) = (Vec::new(), 0);
    // The four source trees the app is built from
    for part in ["apps", "crates", "features", "libs"] {
        unlicensed(&root.join(part), &mut missing, &mut seen);
    }
    assert!(
        seen >= 3,
        "the walk must reach the icon and font folders, saw {seen}"
    );
    assert!(missing.is_empty(), "art without a licence file: {missing:?}");
}
