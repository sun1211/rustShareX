//! Fixtures for the history suites (`$TS` `support/history-fixture.ts`). `seed_history_db` arrives with the history
//! store (R7-14), which owns the database format.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use sx_test_support::images::{Rgba, encode_png};

/// A solid-colour PNG of the given size.
pub fn solid_png(width: u32, height: u32, rgba: [u8; 4]) -> Result<Vec<u8>, String> {
    // Every pixel gets the same colour
    let data: Vec<u8> = (0..width as usize * height as usize).flat_map(|_| rgba).collect();
    let image = Rgba::new(width, height, data).map_err(|e| e.to_string())?;
    encode_png(&image).map_err(|e| e.to_string())
}

/// A fresh folder for one suite, removed on drop.
pub struct FixtureFolder {
    /// The folder.
    pub folder: PathBuf,
}

impl Drop for FixtureFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Creates a fresh folder under the system temp folder.
pub fn make_fixture_folder(prefix: &str) -> Result<FixtureFolder, String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let folder = std::env::temp_dir().join(format!(
        "sharex-e2e-{prefix}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    Ok(FixtureFolder { folder })
}
