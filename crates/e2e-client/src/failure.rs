//! What a failing test leaves behind (App. D §3 `failure.rs`): the `ui.inspect` tree, a screenshot of every viewport
//! and the last 200 log lines, in `target/e2e/failures/<file>/<test>/`.

use crate::session::Session;
use std::path::{Path, PathBuf};

/// The viewports the shell can have open.
const VIEWPORTS: &[&str] = &["main", "editor", "settings", "history", "toast"];

/// A file-system safe name.
fn safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            // Letters, digits, dash and underscore stay; everything else would be a path hazard
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Saves the evidence of a failed test and returns its folder.
pub fn save_failure(root: &Path, file: &str, test: &str, session: &mut Session) -> Result<PathBuf, String> {
    let folder = root.join(safe(file)).join(safe(test));
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    // Every viewport that exists gets its tree and picture; one that does not exist is skipped
    for viewport in VIEWPORTS {
        // A viewport without a tree is not open
        let Ok(tree) = session.client.inspect(viewport) else {
            continue;
        };
        std::fs::write(folder.join(format!("{viewport}.tree.json")), tree.to_string())
            .map_err(|e| e.to_string())?;
        // A viewport that cannot be drawn leaves only its tree
        if let Ok(png) = session.client.screenshot(viewport) {
            std::fs::write(folder.join(format!("{viewport}.png")), png).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(folder.join("app.log"), session.log_tail(200)).map_err(|e| e.to_string())?;
    Ok(folder)
}
