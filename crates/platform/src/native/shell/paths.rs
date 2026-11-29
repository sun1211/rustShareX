//! `Paths`: the well-known folders of the current user.
//!
//! Original: `Environment.GetFolderPath` and `Application.StartupPath` as used by `ShareX.HelpersLib`.
//! Ported from: `$TS apps/desktop/src/main/` Electron `app.getPath`. The folder names come from the environment
//! (a pure function over a lookup, so every OS layout is tested on any machine); nothing is created here.

use super::os::Os;
use crate::fs::Paths;
use std::path::PathBuf;

/// The product folder name inside the per-user config, data and cache roots.
const APP_DIR: &str = "ShareX";

/// The folders of one user on one OS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativePaths {
    documents: PathBuf,
    config: PathBuf,
    data: PathBuf,
    cache: PathBuf,
    temp: PathBuf,
    executable_dir: PathBuf,
}

impl NativePaths {
    /// The folders of the running user on this OS (reads the environment and the executable location).
    pub fn detect() -> Self {
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(PathBuf::from))
            .unwrap_or_default();
        let mut paths = Self::resolve(
            Os::current(),
            &|key| std::env::var(key).ok(),
            std::env::temp_dir(),
            exe,
        );
        // A test run keeps its recordings out of the user's real Documents folder
        if let Some(folder) = std::env::var_os("SHAREX_DOCUMENTS_FOLDER").filter(|v| !v.is_empty()) {
            paths.documents = PathBuf::from(folder);
        }
        paths
    }

    /// The layout of `os` computed from an environment lookup. A missing home falls back to the temp folder, so
    /// the accessors never fail.
    pub fn resolve(
        os: Os,
        env: &dyn Fn(&str) -> Option<String>,
        temp: PathBuf,
        executable_dir: PathBuf,
    ) -> Self {
        // An empty variable counts as unset (a launcher that clears it must not give `""`)
        let var = |key: &str| env(key).filter(|v| !v.is_empty()).map(PathBuf::from);
        // The layout of each OS (the match arms below set every folder)
        match os {
            Os::MacOs => {
                let home = var("HOME").unwrap_or_else(|| temp.clone());
                let support = home.join("Library").join("Application Support").join(APP_DIR);
                Self {
                    documents: home.join("Documents"),
                    config: support.clone(),
                    data: support,
                    cache: home.join("Library").join("Caches").join(APP_DIR),
                    temp,
                    executable_dir,
                }
            }
            Os::Windows => {
                let home = var("USERPROFILE").unwrap_or_else(|| temp.clone());
                // Roaming settings, local data and cache, as the original keeps them
                let roaming = var("APPDATA").unwrap_or_else(|| home.join("AppData").join("Roaming"));
                let local = var("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData").join("Local"));
                Self {
                    documents: home.join("Documents"),
                    config: roaming.join(APP_DIR),
                    data: local.join(APP_DIR),
                    cache: local.join(APP_DIR).join("Cache"),
                    temp,
                    executable_dir,
                }
            }
            Os::Linux => {
                let home = var("HOME").unwrap_or_else(|| temp.clone());
                // The XDG base directories, each with its documented default under the home folder
                let xdg = |key: &str, fallback: &[&str]| {
                    var(key).unwrap_or_else(|| fallback.iter().fold(home.clone(), |p, s| p.join(s)))
                };
                Self {
                    documents: home.join("Documents"),
                    config: xdg("XDG_CONFIG_HOME", &[".config"]).join(APP_DIR),
                    data: xdg("XDG_DATA_HOME", &[".local", "share"]).join(APP_DIR),
                    cache: xdg("XDG_CACHE_HOME", &[".cache"]).join(APP_DIR),
                    temp,
                    executable_dir,
                }
            }
        }
    }
}

impl Paths for NativePaths {
    fn documents(&self) -> PathBuf {
        self.documents.clone()
    }

    fn config(&self) -> PathBuf {
        self.config.clone()
    }

    fn data(&self) -> PathBuf {
        self.data.clone()
    }

    fn cache(&self) -> PathBuf {
        self.cache.clone()
    }

    fn temp(&self) -> PathBuf {
        self.temp.clone()
    }

    fn executable_dir(&self) -> PathBuf {
        self.executable_dir.clone()
    }
}
