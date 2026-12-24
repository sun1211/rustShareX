//! A small list that is kept in one file of the personal folder and used by every project.
//!
//! Original: none (deviation X19, plan v8 U-30 and U-36).

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_hotkeys_model::EditorShortcuts;
use sx_platform::fs::FileSystem;
use sx_studio_model::StylePresets;

/// Something with a text form.
pub trait Stored: Clone + Default {
    /// Reads it; what cannot be read is left out.
    fn read(text: &str) -> Self;
    /// Its text.
    fn text(&self) -> String;
    /// The value before there is a file.
    fn first() -> Self {
        Self::default()
    }
}

impl Stored for StylePresets {
    fn read(text: &str) -> Self {
        Self::from_json(text)
    }

    fn text(&self) -> String {
        self.to_json()
    }
}

impl Stored for EditorShortcuts {
    fn read(text: &str) -> Self {
        Self::from_json(text)
    }

    fn text(&self) -> String {
        self.to_json()
    }
}

/// The value and its file.
#[derive(Clone, Default)]
pub struct Kept<T> {
    /// `None` keeps it only until the app ends.
    file: Option<PathBuf>,
    /// `None` until the file was read.
    value: Arc<Mutex<Option<T>>>,
}

impl<T: Stored> Kept<T> {
    /// The value in `file`.
    pub fn new(file: PathBuf) -> Self {
        Self {
            file: Some(file),
            value: Arc::default(),
        }
    }

    /// The lock, also after a panic elsewhere: the value is valid after every statement.
    fn lock(&self) -> MutexGuard<'_, Option<T>> {
        self.value.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the file once; without one the value is the default.
    pub(crate) fn load(&self, fs: &dyn FileSystem) {
        let text = self.file.as_deref().and_then(|file| fs.read(file).ok());
        self.lock().get_or_insert_with(|| {
            text.map_or_else(T::first, |text| T::read(&String::from_utf8_lossy(&text)))
        });
    }

    /// The value now.
    pub(crate) fn get(&self) -> T {
        self.lock().clone().unwrap_or_default()
    }

    /// Changes it; `change` answers whether it did. Before the file was read nothing is changed.
    pub(crate) fn change(&self, change: impl FnOnce(&mut T) -> bool) -> bool {
        self.lock().as_mut().is_some_and(change)
    }

    /// Writes the value as it is when the lock is held, so the last of several jobs writes the newest one.
    pub(crate) fn write(&self, fs: &dyn FileSystem) -> bool {
        let value = self.lock();
        // Nothing was read, so nothing was changed
        let (Some(file), Some(value)) = (&self.file, &*value) else {
            return true;
        };
        // The backup keeps a file that could not be read
        fs.write_atomic(file, value.text().as_bytes(), true).is_ok()
    }
}
