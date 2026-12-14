//! The run-time lists of the task settings window: the microphones, system audio devices, cameras and OCR languages.
//!
//! Spec (`$TS` = commit `6f1119d1`, `task-settings.tsx`): the combos are filled from the media device service and the OCR
//! service; the "Default" entry is the window's own (`list_choices`). The devices come from the one catalog of the recording
//! feature (`recording.devices`), which the recorder setup bar and the FFmpeg options window read too, so a Refresh in one
//! window reaches the others. The list is asked for when a window draws a combo, not at start-up.

use crate::app::FrameHook;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::origin::Origin;
use sx_feature_recording::commands::RecordingState;
use sx_feature_workflows::task::values::ListEntry;
use sx_feature_workflows::ui::ListSource;
use sx_kernel::Request;
use sx_recording_model::devices::CatalogDevice;

/// Reads the OCR host's languages (one call lists them all).
pub type OcrLanguages = Box<dyn Fn() -> Vec<ListEntry> + Send + Sync>;

/// What the window drew and what the hook found.
#[derive(Default)]
struct Lists {
    /// The entries of each source, by the source name the window asks for.
    entries: HashMap<&'static str, Vec<ListEntry>>,
    /// A device combo was drawn since the last frame.
    devices_wanted: bool,
    /// The OCR language combo was drawn since the last frame.
    ocr_wanted: bool,
    /// The catalog was asked for already (once per run: the windows' Refresh buttons list again).
    asked: bool,
    /// The listing of the catalog the entries were made from.
    shown_lists: u32,
    /// The OCR languages were read already.
    ocr_read: bool,
}

/// The lists the task settings window shows, filled once per listing by [`TaskLists::frame_hook`].
#[derive(Clone)]
pub struct TaskLists {
    inner: Arc<Mutex<Lists>>,
    ocr: Arc<OcrLanguages>,
}

impl TaskLists {
    /// Lists whose OCR languages come from `ocr`.
    pub fn new(ocr: OcrLanguages) -> Self {
        Self {
            inner: Arc::default(),
            ocr: Arc::new(ocr),
        }
    }

    /// The source the window reads each frame; a combo that is drawn marks its list as needed.
    pub fn source(&self) -> ListSource {
        let inner = Arc::clone(&self.inner);
        Box::new(move |name| {
            let mut lists = inner.lock().unwrap_or_else(PoisonError::into_inner);
            // Each source marks what it needs; the time zones and unknown names need nothing from the host
            match name {
                "microphones" | "system-audio" | "cameras" => lists.devices_wanted = true,
                "ocr-languages" => lists.ocr_wanted = true,
                _ => {}
            }
            lists.entries.get(name).cloned().unwrap_or_default()
        })
    }

    /// The frame hook: asks for the catalog when a combo needs it and copies the catalog and the languages into the lists.
    pub fn frame_hook(&self) -> FrameHook {
        let this = self.clone();
        Box::new(move |dispatcher| {
            let mut lists = this.inner.lock().unwrap_or_else(PoisonError::into_inner);
            // 1. A device combo was drawn and nobody asked yet: list the devices (a failure shows as empty combos)
            if std::mem::take(&mut lists.devices_wanted) && !lists.asked {
                lists.asked = true;
                // A refused request leaves the combos empty; the windows' Refresh buttons can ask again
                let _ = dispatcher.dispatch(
                    Request::new("recording.devices", Origin::Ui).params(json!({ "fresh": false })),
                );
            }
            // 2. A new listing of the shared catalog replaces the device entries
            let view = dispatcher.view();
            // Only a catalog that was listed has entries
            if let Some(rec) = view.get::<RecordingState>()
                && let Some(catalog) = &rec.devices
                && rec.device_lists != lists.shown_lists
            {
                lists.shown_lists = rec.device_lists;
                lists
                    .entries
                    .insert("microphones", entries_of(&catalog.microphones));
                lists
                    .entries
                    .insert("system-audio", entries_of(&catalog.system_audio));
                lists.entries.insert("cameras", entries_of(&catalog.cameras));
            }
            // 3. The OCR languages are read once, when the combo is first drawn
            if std::mem::take(&mut lists.ocr_wanted) && !lists.ocr_read {
                lists.ocr_read = true;
                lists.entries.insert("ocr-languages", (this.ocr)());
            }
        })
    }
}

/// The combo entries of a device list: what is stored (`id`) and what the user sees (`name`).
fn entries_of(devices: &[CatalogDevice]) -> Vec<ListEntry> {
    devices
        .iter()
        .map(|d| ListEntry {
            id: d.id.clone(),
            name: d.name.clone(),
        })
        .collect()
}
