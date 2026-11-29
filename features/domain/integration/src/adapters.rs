//! What an integration does for one OS: the adapter trait and the registry, files and login-item adapters.
//!
//! Original: `IntegrationHelpers`, `StartupManager`. Ported from: `$TS packages/core/src/services/integration-service.ts`
//! (the adapter half). Everything the OS owns comes in through a seam, so the choices are testable without the OS.

use crate::model::IntegrationState;
use crate::registry::{RegKey, reg_add_args, reg_delete_args, reg_query_args, root_keys};
use std::path::Path;
use std::sync::Arc;
use sx_platform::fs::FileSystem;
use sx_platform::process::{ProcessRunner, SpawnRequest};

/// What an adapter does for one integration. Errors are the text shown to the user.
pub trait Adapter: Send + Sync {
    /// The live state.
    fn check(&self) -> Result<IntegrationState, String>;
    /// Turns it on.
    fn create(&self) -> Result<(), String>;
    /// Turns it off.
    fn remove(&self) -> Result<(), String>;
}

/// Runs `reg.exe` (no shell) and reports its exit code.
pub trait RegistryRunner: Send + Sync {
    /// The exit code; a program that could not start is a failure code.
    fn run(&self, args: &[String]) -> i32;
}

/// `reg.exe` through the platform process runner.
pub struct ProcessRegistry(pub Arc<dyn ProcessRunner>);

impl RegistryRunner for ProcessRegistry {
    fn run(&self, args: &[String]) -> i32 {
        let request = SpawnRequest {
            program: "reg".to_owned(),
            args: args.to_vec(),
            ..SpawnRequest::default()
        };
        // A program that cannot start or wait counts as a failure, like a non-zero exit.
        let Ok(mut process) = self.0.spawn(request) else {
            return 1;
        };
        process.wait().ok().and_then(|o| o.code).unwrap_or(1)
    }
}

/// The OS login item (Windows and macOS).
pub trait LoginItem: Send + Sync {
    /// Enabled, disabled or switched off by the user.
    fn state(&self) -> IntegrationState;
    /// Turns it on or off (with `-silent`).
    fn set(&self, on: bool);
}

/// Writes a shortcut file (Windows SendTo `.lnk`).
pub trait ShortcutWriter: Send + Sync {
    /// Whether the shortcut at `path` pointing to `target` could be written.
    fn write(&self, path: &str, target: &str) -> bool;
}

/// A Windows integration over registry keys: present when every root key exists.
pub struct RegistryAdapter {
    keys: Vec<RegKey>,
    run: Arc<dyn RegistryRunner>,
}

impl RegistryAdapter {
    /// An adapter over `keys`.
    pub fn new(keys: Vec<RegKey>, run: Arc<dyn RegistryRunner>) -> Self {
        Self { keys, run }
    }
}

impl Adapter for RegistryAdapter {
    fn check(&self) -> Result<IntegrationState, String> {
        // The integration is on only when every root key can be read.
        for key in root_keys(&self.keys) {
            // A missing root key means the integration is off.
            if self.run.run(&reg_query_args(&key)) != 0 {
                return Ok(IntegrationState::Disabled);
            }
        }
        Ok(IntegrationState::Enabled)
    }

    fn create(&self) -> Result<(), String> {
        // Parents first, each value written with /f.
        for key in &self.keys {
            for value in &key.values {
                // A failed write is reported; the OS may refuse.
                if self.run.run(&reg_add_args(&key.path, value)) != 0 {
                    return Err("The registry could not be written.".to_owned());
                }
            }
        }
        Ok(())
    }

    fn remove(&self) -> Result<(), String> {
        // Deleting a root key deletes everything below it; a missing key is already gone.
        for key in root_keys(&self.keys) {
            self.run.run(&reg_delete_args(&key));
        }
        Ok(())
    }
}

/// An integration made of files: Linux autostart / handlers / MIME, native messaging manifests on macOS and Linux.
pub struct FilesAdapter {
    fs: Arc<dyn FileSystem>,
    files: Vec<(String, String)>,
}

impl FilesAdapter {
    /// An adapter over `(path, content)` pairs.
    pub fn new(fs: Arc<dyn FileSystem>, files: Vec<(String, String)>) -> Self {
        Self { fs, files }
    }
}

impl Adapter for FilesAdapter {
    fn check(&self) -> Result<IntegrationState, String> {
        // Every file must exist with the expected content (a stale manifest counts as off so it gets rewritten).
        for (path, content) in &self.files {
            // Compare the file with the expected content.
            match self.fs.read(Path::new(path)) {
                Ok(bytes) if bytes == content.as_bytes() => {}
                // Missing, unreadable or stale.
                Ok(_) | Err(_) => return Ok(IntegrationState::Disabled),
            }
        }
        Ok(IntegrationState::Enabled)
    }

    fn create(&self) -> Result<(), String> {
        // Every file of the integration is written.
        for (path, content) in &self.files {
            // `write_atomic` creates the missing folders.
            self.fs
                .write_atomic(Path::new(path), content.as_bytes(), false)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn remove(&self) -> Result<(), String> {
        // Every file of the integration is deleted.
        for (path, _) in &self.files {
            // Deleting a missing file is not an error.
            self.fs.delete(Path::new(path)).map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

/// The login item as an adapter.
pub struct LoginItemAdapter(pub Arc<dyn LoginItem>);

impl Adapter for LoginItemAdapter {
    fn check(&self) -> Result<IntegrationState, String> {
        Ok(self.0.state())
    }

    fn create(&self) -> Result<(), String> {
        self.0.set(true);
        Ok(())
    }

    fn remove(&self) -> Result<(), String> {
        self.0.set(false);
        Ok(())
    }
}

/// The SendTo shortcut: present when the `.lnk` exists, created through the writer, removed by deleting it.
pub struct ShortcutAdapter {
    /// Where the `.lnk` lives.
    pub path: String,
    /// What it points to.
    pub target: String,
    /// The OS shortcut writer.
    pub writer: Arc<dyn ShortcutWriter>,
    /// Files, for the existence check and the removal.
    pub fs: Arc<dyn FileSystem>,
}

impl Adapter for ShortcutAdapter {
    fn check(&self) -> Result<IntegrationState, String> {
        // Present when the file exists.
        Ok(if self.fs.stat(Path::new(&self.path)).is_ok() {
            IntegrationState::Enabled
        } else {
            IntegrationState::Disabled
        })
    }

    fn create(&self) -> Result<(), String> {
        // The OS reports whether the shortcut could be written.
        if self.writer.write(&self.path, &self.target) {
            Ok(())
        } else {
            Err("The SendTo shortcut could not be created.".to_owned())
        }
    }

    fn remove(&self) -> Result<(), String> {
        self.fs.delete(Path::new(&self.path)).map_err(|e| e.to_string())
    }
}

/// An integration made of several adapters: on when all are on, created and removed together.
struct Combined(Vec<Box<dyn Adapter>>);

impl Adapter for Combined {
    fn check(&self) -> Result<IntegrationState, String> {
        // All parts must be on for the whole to be on.
        for part in &self.0 {
            // One part that is off turns the whole integration off.
            if part.check()? != IntegrationState::Enabled {
                return Ok(IntegrationState::Disabled);
            }
        }
        Ok(IntegrationState::Enabled)
    }

    fn create(&self) -> Result<(), String> {
        // In order; the first failure stops.
        for part in &self.0 {
            part.create()?;
        }
        Ok(())
    }

    fn remove(&self) -> Result<(), String> {
        // In order; the first failure stops.
        for part in &self.0 {
            part.remove()?;
        }
        Ok(())
    }
}

/// Several adapters as one.
pub fn combine(parts: Vec<Box<dyn Adapter>>) -> Box<dyn Adapter> {
    Box::new(Combined(parts))
}
