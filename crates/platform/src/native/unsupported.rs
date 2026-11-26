//! One type that implements every fallible platform trait with `Unsupported` (R1-10 step 4, R1-11 step 4).
//!
//! Original: none. Each native card replaces the stubs of its traits; nothing may silently succeed here.

use crate::dialogs::{Dialogs, FileDialogOptions};
use crate::error::{PlatformError, PlatformResult};
use crate::fs::{DirEntry, FileStat, FileSystem, FileWatcher, WatchHandle, WatchSink};
use crate::integration::{Integration, IntegrationKind};
use crate::launcher::Launcher;
use crate::permissions::{PermissionInspector, PermissionKind, PermissionStatus};
use crate::policy::{PolicyMap, PolicySource};
use crate::print::{PrintSettings, Printer};
use crate::process::{Process, ProcessRunner, SpawnRequest};
use crate::single_instance::{ArgsSink, InstanceRole, SingleInstance};
use crate::sound::{Sound, SoundPlayer};
use crate::tray::{Tray, TrayMenuItem, TraySink};
use crate::updater::{StagedUpdate, Updater};
use std::path::{Path, PathBuf};
use sx_contracts::image::RgbaImage;

/// The stand-in for every platform trait on an OS (or build) that has no native implementation yet.
#[derive(Clone, Copy, Debug, Default)]
pub struct Unsupported;

/// The one answer of every method here.
fn no<T>(what: &'static str) -> PlatformResult<T> {
    Err(PlatformError::Unsupported(what))
}

impl FileSystem for Unsupported {
    fn read(&self, _: &Path) -> PlatformResult<Vec<u8>> {
        no("fs.read")
    }
    fn write_atomic(&self, _: &Path, _: &[u8], _: bool) -> PlatformResult<()> {
        no("fs.write")
    }
    fn write_if_absent(&self, _: &Path, _: &[u8]) -> PlatformResult<bool> {
        no("fs.write")
    }
    fn append(&self, _: &Path, _: &[u8]) -> PlatformResult<()> {
        no("fs.append")
    }
    fn copy(&self, _: &Path, _: &Path) -> PlatformResult<()> {
        no("fs.copy")
    }
    fn list(&self, _: &Path) -> PlatformResult<Vec<DirEntry>> {
        no("fs.list")
    }
    fn stat(&self, _: &Path) -> PlatformResult<FileStat> {
        no("fs.stat")
    }
    fn rename(&self, _: &Path, _: &Path) -> PlatformResult<()> {
        no("fs.rename")
    }
    fn delete(&self, _: &Path) -> PlatformResult<()> {
        no("fs.delete")
    }
    fn create_dir_all(&self, _: &Path) -> PlatformResult<()> {
        no("fs.mkdir")
    }
    fn free_space(&self, _: &Path) -> PlatformResult<u64> {
        no("fs.freeSpace")
    }
}

impl FileWatcher for Unsupported {
    fn watch(&self, _: &Path, _: &str, _: WatchSink) -> PlatformResult<Box<dyn WatchHandle>> {
        no("fs.watch")
    }
}

impl Launcher for Unsupported {
    fn open_url(&self, _: &str) -> PlatformResult<()> {
        no("launcher.url")
    }
    fn open_path(&self, _: &Path) -> PlatformResult<()> {
        no("launcher.path")
    }
    fn reveal(&self, _: &Path) -> PlatformResult<()> {
        no("launcher.reveal")
    }
}

impl ProcessRunner for Unsupported {
    fn spawn(&self, _: SpawnRequest) -> PlatformResult<Box<dyn Process>> {
        no("process.spawn")
    }
}

impl Tray for Unsupported {
    fn set_visible(&self, _: bool) -> PlatformResult<()> {
        no("tray")
    }
    fn set_tooltip(&self, _: &str) -> PlatformResult<()> {
        no("tray")
    }
    fn set_menu(&self, _: Vec<TrayMenuItem>) -> PlatformResult<()> {
        no("tray")
    }
    fn set_sink(&self, _: TraySink) -> PlatformResult<()> {
        no("tray")
    }
}

impl Dialogs for Unsupported {
    fn open_files(&self, _: &FileDialogOptions) -> PlatformResult<Vec<PathBuf>> {
        no("dialogs")
    }
    fn save_file(&self, _: &FileDialogOptions) -> PlatformResult<Option<PathBuf>> {
        no("dialogs")
    }
    fn pick_folder(&self, _: &FileDialogOptions) -> PlatformResult<Option<PathBuf>> {
        no("dialogs")
    }
    fn pick_color(&self, _: [u8; 4]) -> PlatformResult<Option<[u8; 4]>> {
        no("dialogs")
    }
}

impl SoundPlayer for Unsupported {
    fn play(&self, _: &Sound) -> PlatformResult<()> {
        no("sound")
    }
}

impl Printer for Unsupported {
    fn print(&self, _: &RgbaImage, _: &PrintSettings) -> PlatformResult<()> {
        no("print")
    }
}

impl Integration for Unsupported {
    fn set_enabled(&self, _: IntegrationKind, _: bool) -> PlatformResult<()> {
        no("integration")
    }
    fn is_enabled(&self, _: IntegrationKind) -> PlatformResult<bool> {
        no("integration")
    }
}

impl PolicySource for Unsupported {
    fn read(&self) -> PlatformResult<PolicyMap> {
        no("policy")
    }
}

impl PermissionInspector for Unsupported {
    fn status(&self, _: PermissionKind) -> PlatformResult<PermissionStatus> {
        no("permissions")
    }
    fn request(&self, _: PermissionKind) -> PlatformResult<PermissionStatus> {
        no("permissions")
    }
}

impl SingleInstance for Unsupported {
    fn acquire(&self) -> PlatformResult<InstanceRole> {
        no("singleInstance")
    }
    fn forward(&self, _: Vec<String>) -> PlatformResult<()> {
        no("singleInstance")
    }
    fn set_receiver(&self, _: ArgsSink) -> PlatformResult<()> {
        no("singleInstance")
    }
    fn release(&self) -> PlatformResult<()> {
        no("singleInstance")
    }
}

impl Updater for Unsupported {
    fn stage(&self, _: &str, _: &str, _: &str) -> PlatformResult<StagedUpdate> {
        no("updater")
    }
    fn pending(&self) -> PlatformResult<Option<StagedUpdate>> {
        no("updater")
    }
    fn apply_on_quit(&self) -> PlatformResult<()> {
        no("updater")
    }
}
