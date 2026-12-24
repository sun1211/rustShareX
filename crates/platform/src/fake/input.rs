//! Fakes for global hotkeys, input synthesis and hooks, the clipboard and media devices.
//!
//! Original: none. Ported from: `$TS packages/core/src/testing/fakes/misc-fakes.ts` (clipboard) and the hotkey and
//! scroll fakes of `apps/desktop/src/main/adapters/fake-scroll.ts`.

use super::lock;
use crate::clipboard::{Clipboard, ClipboardKind};
use crate::error::{PlatformError, PlatformResult};
use crate::input::{
    GlobalHotkeys, HotkeySink, HotkeyStatus, InputHooks, InputSynthesizer, MouseEvent, MouseSink,
};
use crate::media::{MediaDevice, MediaDevices, PcmStream, SystemAudio};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use sx_contracts::image::{EncodedImage, ImageFormat};
use sx_geometry::{Physical, Point};

/// Global hotkeys with press injection; `occupy` simulates another application owning a combination.
#[derive(Clone, Default)]
pub struct FakeGlobalHotkeys {
    state: Arc<Mutex<HotkeyState>>,
}

#[derive(Default)]
struct HotkeyState {
    // id → normalised combination
    registered: BTreeMap<String, String>,
    // id → the accelerator text as it was registered
    spelled: BTreeMap<String, String>,
    occupied: Vec<String>,
    // ids whose last registration lost to another application
    conflicted: std::collections::BTreeSet<String>,
    sink: Option<Arc<dyn Fn(&str) + Send + Sync>>,
}

/// Case and spacing of a combination do not matter: `ctrl + shift+4` equals `Ctrl+Shift+4`.
fn normalise(accelerator: &str) -> String {
    accelerator
        .split('+')
        .map(|p| p.trim().to_lowercase())
        .collect::<Vec<_>>()
        .join("+")
}

impl FakeGlobalHotkeys {
    /// Nothing registered.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks a combination as owned by another application: registering it reports a conflict.
    pub fn occupy(&self, accelerator: &str) {
        lock(&self.state).occupied.push(normalise(accelerator));
    }

    /// The registered accelerators as spelled at registration, in id order.
    pub fn accelerators(&self) -> Vec<String> {
        lock(&self.state).spelled.values().cloned().collect()
    }

    /// Presses the registered combination equal to `accelerator` (case and spacing ignored); false when none matches.
    pub fn press_accelerator(&self, accelerator: &str) -> bool {
        let key = normalise(accelerator);
        // The id registered under this combination, if any
        let id = lock(&self.state)
            .registered
            .iter()
            .find(|(_, k)| **k == key)
            .map(|(id, _)| id.clone());
        id.is_some_and(|id| self.press(&id))
    }

    /// Presses the combination registered under `id`; false when `id` is not registered or has no sink.
    pub fn press(&self, id: &str) -> bool {
        let sink = {
            let s = lock(&self.state);
            // Only registered ids can fire.
            if !s.registered.contains_key(id) {
                return false;
            }
            s.sink.clone()
        };
        // The sink runs outside the lock: it may call back into the fake.
        match sink {
            Some(sink) => {
                sink(id);
                true
            }
            None => false,
        }
    }
}

impl GlobalHotkeys for FakeGlobalHotkeys {
    fn register(&self, id: &str, accelerator: &str) -> PlatformResult<()> {
        let key = normalise(accelerator);
        // An empty combination (or one with an empty part such as `Ctrl+`) cannot be registered.
        if key.split('+').any(str::is_empty) {
            return Err(PlatformError::Invalid(format!("combination {accelerator:?}")));
        }
        let mut s = lock(&self.state);
        // Another id of this process owning the combination is an error; an id may re-register its own.
        if s.registered.iter().any(|(other, k)| other != id && *k == key) {
            return Err(PlatformError::AlreadyExists(accelerator.to_owned()));
        }
        // Another application owning it is recorded as a conflict, not silently ignored.
        if s.occupied.contains(&key) {
            s.registered.remove(id);
            s.spelled.remove(id);
            s.conflicted.insert(id.to_owned());
            // The caller learns about the conflict through the error.
            return Err(PlatformError::AlreadyExists(format!(
                "{accelerator} (owned by another application)"
            )));
        }
        s.conflicted.remove(id);
        s.registered.insert(id.to_owned(), key);
        s.spelled.insert(id.to_owned(), accelerator.to_owned());
        Ok(())
    }

    fn unregister(&self, id: &str) -> PlatformResult<()> {
        let mut s = lock(&self.state);
        // Forget the key, its spelling and a conflict mark together
        s.registered.remove(id);
        s.spelled.remove(id);
        s.conflicted.remove(id);
        Ok(())
    }

    fn status(&self, id: &str) -> HotkeyStatus {
        let s = lock(&self.state);
        // Registered wins over conflicted; anything else is unregistered.
        if s.registered.contains_key(id) {
            HotkeyStatus::Registered
        } else if s.conflicted.contains(id) {
            HotkeyStatus::Conflict
        } else {
            HotkeyStatus::Unregistered
        }
    }

    fn set_sink(&self, sink: HotkeySink) -> PlatformResult<()> {
        lock(&self.state).sink = Some(Arc::from(sink));
        Ok(())
    }
}

/// One call of the input synthesizer.
#[derive(Clone, Debug, PartialEq)]
pub enum InputCall {
    /// `scroll`.
    Scroll(Point<Physical>, i32),
    /// `key`.
    Key(String),
}

/// Records synthesized input and runs an optional script on every scroll (scripted scroll frames).
#[derive(Clone, Default)]
pub struct FakeInputSynthesizer {
    calls: Arc<Mutex<Vec<InputCall>>>,
    on_scroll: Arc<Mutex<Option<Arc<dyn Fn(i32) + Send + Sync>>>>,
}

impl FakeInputSynthesizer {
    /// Records everything.
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs `script` with the delta after every scroll, e.g. to move the fake page to the next frame.
    pub fn on_scroll(&self, script: impl Fn(i32) + Send + Sync + 'static) {
        *lock(&self.on_scroll) = Some(Arc::new(script));
    }

    /// The calls so far.
    pub fn calls(&self) -> Vec<InputCall> {
        lock(&self.calls).clone()
    }
}

impl InputSynthesizer for FakeInputSynthesizer {
    fn scroll(&self, at: Point<Physical>, delta_y: i32) -> PlatformResult<()> {
        // A zero scroll does nothing and is a caller bug.
        if delta_y == 0 {
            return Err(PlatformError::Invalid("scroll by 0".into()));
        }
        lock(&self.calls).push(InputCall::Scroll(at, delta_y));
        let script = lock(&self.on_scroll).clone();
        // A test may script what the scroll does (e.g. move a viewport).
        if let Some(script) = script {
            script(delta_y);
        }
        Ok(())
    }

    fn key(&self, accelerator: &str) -> PlatformResult<()> {
        // An empty accelerator cannot be pressed.
        if accelerator.trim().is_empty() {
            // Not recorded as a call.
            return Err(PlatformError::Invalid("empty key".into()));
        }
        lock(&self.calls).push(InputCall::Key(accelerator.to_owned()));
        Ok(())
    }
}

/// Global mouse hook with event injection.
#[derive(Clone, Default)]
pub struct FakeInputHooks {
    sink: Arc<Mutex<Option<Arc<dyn Fn(MouseEvent) + Send + Sync>>>>,
    refused: bool,
}

impl FakeInputHooks {
    /// Not started.
    pub fn new() -> Self {
        Self::default()
    }

    /// Hooks the system does not permit.
    pub fn refused() -> Self {
        Self {
            refused: true,
            ..Self::default()
        }
    }

    /// Delivers `event` when started; false when stopped.
    pub fn inject(&self, event: MouseEvent) -> bool {
        let sink = lock(&self.sink).clone();
        // Only a started hook receives events.
        match sink {
            Some(sink) => {
                sink(event);
                true
            }
            None => false,
        }
    }
}

impl InputHooks for FakeInputHooks {
    fn start(&self, sink: MouseSink) -> PlatformResult<()> {
        // As macOS without the permission
        if self.refused {
            return Err(PlatformError::Permission("input-monitoring".into()));
        }
        *lock(&self.sink) = Some(Arc::from(sink));
        Ok(())
    }

    fn stop(&self) -> PlatformResult<()> {
        *lock(&self.sink) = None;
        Ok(())
    }
}

/// What the clipboard holds: one kind at a time.
#[derive(Clone, Debug, Default, PartialEq)]
enum Held {
    #[default]
    Empty,
    Text(String),
    Image(Vec<u8>),
    Files(Vec<PathBuf>),
    Html(String),
}

/// An in-memory clipboard that records every write. `without_files` models a platform that lacks file support.
#[derive(Clone)]
pub struct RecordingClipboard {
    held: Arc<Mutex<Held>>,
    writes: Arc<Mutex<Vec<ClipboardKind>>>,
    kinds: Vec<ClipboardKind>,
}

impl Default for RecordingClipboard {
    fn default() -> Self {
        Self {
            held: Arc::default(),
            writes: Arc::default(),
            kinds: vec![
                ClipboardKind::Text,
                ClipboardKind::Image,
                ClipboardKind::Files,
                ClipboardKind::Html,
            ],
        }
    }
}

impl RecordingClipboard {
    /// Supports every kind.
    pub fn new() -> Self {
        Self::default()
    }

    /// Supports only `kinds`; writing another kind is `Unsupported`.
    pub fn with_kinds(kinds: Vec<ClipboardKind>) -> Self {
        Self {
            kinds,
            ..Self::default()
        }
    }

    /// The kinds written so far, oldest first.
    pub fn writes(&self) -> Vec<ClipboardKind> {
        lock(&self.writes).clone()
    }

    /// Empties the clipboard and forgets the writes (shared by clones).
    pub fn clear(&self) {
        *lock(&self.held) = Held::Empty;
        lock(&self.writes).clear();
    }

    fn put(&self, kind: ClipboardKind, value: Held, name: &'static str) -> PlatformResult<()> {
        // A kind the platform cannot hold is Unsupported, never a silent no-op.
        if !self.kinds.contains(&kind) {
            return Err(PlatformError::Unsupported(name));
        }
        // A write replaces whatever was there, whatever its kind.
        *lock(&self.held) = value;
        lock(&self.writes).push(kind);
        Ok(())
    }
}

impl Clipboard for RecordingClipboard {
    fn supports(&self) -> Vec<ClipboardKind> {
        self.kinds.clone()
    }

    fn read_text(&self) -> PlatformResult<Option<String>> {
        Ok(match &*lock(&self.held) {
            Held::Text(t) => Some(t.clone()),
            Held::Empty | Held::Image(_) | Held::Files(_) | Held::Html(_) => None,
        })
    }

    fn write_text(&self, text: &str) -> PlatformResult<()> {
        self.put(ClipboardKind::Text, Held::Text(text.to_owned()), "clipboard.text")
    }

    fn read_image(&self) -> PlatformResult<Option<EncodedImage>> {
        Ok(match &*lock(&self.held) {
            Held::Image(b) => Some(EncodedImage {
                bytes: b.clone().into(),
                format: ImageFormat::Png,
            }),
            Held::Empty | Held::Text(_) | Held::Files(_) | Held::Html(_) => None,
        })
    }

    fn write_image(&self, png: &[u8]) -> PlatformResult<()> {
        // The PNG signature is the cheapest check that the bytes are a PNG.
        if !png.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
            return Err(PlatformError::Invalid("not a PNG".into()));
        }
        self.put(ClipboardKind::Image, Held::Image(png.to_vec()), "clipboard.image")
    }

    fn read_files(&self) -> PlatformResult<Vec<PathBuf>> {
        Ok(match &*lock(&self.held) {
            Held::Files(f) => f.clone(),
            Held::Empty | Held::Text(_) | Held::Image(_) | Held::Html(_) => Vec::new(),
        })
    }

    fn write_files(&self, paths: &[PathBuf]) -> PlatformResult<()> {
        self.put(
            ClipboardKind::Files,
            Held::Files(paths.to_vec()),
            "clipboard.files",
        )
    }

    fn read_html(&self) -> PlatformResult<Option<String>> {
        Ok(match &*lock(&self.held) {
            Held::Html(h) => Some(h.clone()),
            Held::Empty | Held::Text(_) | Held::Image(_) | Held::Files(_) => None,
        })
    }

    fn write_html(&self, html: &str) -> PlatformResult<()> {
        self.put(ClipboardKind::Html, Held::Html(html.to_owned()), "clipboard.html")
    }

    fn clear(&self) -> PlatformResult<()> {
        *lock(&self.held) = Held::Empty;
        Ok(())
    }
}

/// Fixed device lists; `system_audio` is the PCM the fake loopback delivers (`None` = permission denied).
#[derive(Clone, Default)]
pub struct FakeMediaDevices {
    /// Microphones.
    pub inputs: Vec<MediaDevice>,
    /// Loopback devices.
    pub loopbacks: Vec<MediaDevice>,
    /// Cameras.
    pub cameras: Vec<MediaDevice>,
    /// PCM bytes the system-audio stream yields; `None` makes `start` fail with `Permission`.
    pub system_audio: Option<Vec<u8>>,
    /// How many times `refresh` was called (shared by clones).
    pub refreshes: Arc<AtomicUsize>,
}

impl FakeMediaDevices {
    /// The number of `refresh` calls so far.
    pub fn refresh_count(&self) -> usize {
        self.refreshes.load(Ordering::SeqCst)
    }
}

impl MediaDevices for FakeMediaDevices {
    fn refresh(&self) -> PlatformResult<()> {
        self.refreshes.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn audio_inputs(&self) -> PlatformResult<Vec<MediaDevice>> {
        Ok(self.inputs.clone())
    }

    fn loopback_devices(&self) -> PlatformResult<Vec<MediaDevice>> {
        Ok(self.loopbacks.clone())
    }

    fn cameras(&self) -> PlatformResult<Vec<MediaDevice>> {
        Ok(self.cameras.clone())
    }
}

/// The stream of [`FakeMediaDevices`].
struct FakePcm {
    data: Vec<u8>,
    at: usize,
    stopped: bool,
}

impl PcmStream for FakePcm {
    fn read(&mut self, buf: &mut [u8]) -> PlatformResult<usize> {
        // A stopped stream is at its end.
        if self.stopped {
            return Ok(0);
        }
        let rest = self.data.get(self.at..).unwrap_or(&[]);
        let n = rest.len().min(buf.len());
        // Both slices are in range by construction; the guard avoids indexing.
        if let (Some(dst), Some(src)) = (buf.get_mut(..n), rest.get(..n)) {
            dst.copy_from_slice(src);
        }
        self.at += n;
        Ok(n)
    }

    fn stop(&mut self) -> PlatformResult<()> {
        self.stopped = true;
        Ok(())
    }
}

impl SystemAudio for FakeMediaDevices {
    fn start(&self) -> PlatformResult<Box<dyn PcmStream>> {
        match &self.system_audio {
            Some(data) => Ok(Box::new(FakePcm {
                data: data.clone(),
                at: 0,
                stopped: false,
            })),
            None => Err(PlatformError::Permission("system audio".into())),
        }
    }
}
