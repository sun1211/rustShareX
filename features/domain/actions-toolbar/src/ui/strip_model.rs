//! What the actions toolbar strip shows and does (S-SHELL-09). Ported from `$TS actions-toolbar-window.tsx`.

use crate::services::{OptionsPatch, ToolbarHub};
use std::sync::Arc;
use sx_kernel::i18n::I18n;
use sx_menu_model::{is_toolbar_separator, job_title};
use sx_ui_kit::icons::Icon;
use sx_ui_kit::widgets::{MenuEntry, MenuItem, MenuKind};

/// One icon per kind of job; an unknown job gets the generic one.
pub fn icon_of_job(job: &str) -> Icon {
    // The jobs with their own glyph; anything else is a generic "run"
    match job {
        "RectangleRegion" => Icon::Scan,
        "PrintScreen" | "ActiveMonitor" => Icon::Monitor,
        "ActiveWindow" | "OpenMainWindow" => Icon::AppWindow,
        "CustomRegion" => Icon::SquareDashed,
        "LastRegion" => Icon::History,
        "ScrollingCapture" => Icon::ScanLine,
        "ScreenRecorder" => Icon::Video,
        "ScreenRecorderGIF" => Icon::Film,
        "FileUpload" => Icon::Upload,
        "FolderUpload" => Icon::FolderUp,
        "ClipboardUpload" | "ClipboardUploadWithContentViewer" => Icon::ClipboardPaste,
        "UploadText" => Icon::FileText,
        "UploadURL" => Icon::Link,
        "ColorPicker" | "ScreenColorPicker" => Icon::Pipette,
        "Ruler" => Icon::Ruler,
        "PinToScreen" => Icon::Pin,
        "ImageEditor" => Icon::Pencil,
        "QRCode" => Icon::QrCode,
        "OCR" => Icon::ScanText,
        _ => Icon::CirclePlay,
    }
}

/// What the user asked for in the strip.
#[derive(Debug, Clone, PartialEq)]
pub enum StripAction {
    /// A button was clicked.
    Run(String),
    /// A flag of the handle's menu was flipped.
    Set(OptionsPatch),
    /// "Edit..." was picked.
    Edit,
    /// "Close" was picked.
    Close,
    /// The handle was dragged.
    Drag,
}

/// What a frame does after applying the actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Followup {
    /// Nothing more.
    Stay,
    /// The window manager moves the strip.
    StartDrag,
}

/// A button of the strip; `icon` is `None` for a separator.
#[derive(Debug, Clone, PartialEq)]
pub struct EntryView {
    /// Stable id.
    pub id: String,
    /// The job (`None` for a separator).
    pub job: String,
    /// Tooltip and accessible name.
    pub title: String,
    /// The glyph, none for a separator.
    pub icon: Option<Icon>,
}

/// What the strip shows.
#[derive(Debug, Clone, PartialEq)]
pub struct StripView {
    /// Tooltip of the handle.
    pub handle_title: String,
    /// The buttons and separators.
    pub entries: Vec<EntryView>,
    /// The drop hint text while something is dragged over.
    pub drop_hint: Option<String>,
    /// Whether dragging the handle moves the window.
    pub movable: bool,
    /// The labels of the menu.
    pub labels: MenuLabels,
    /// The flags.
    pub flags: [bool; 3],
}

/// The translated menu texts.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuLabels {
    /// Close.
    pub close: String,
    /// Lock position.
    pub lock: String,
    /// Stay on top.
    pub top: String,
    /// Open at startup.
    pub startup: String,
    /// Edit.
    pub edit: String,
}

impl StripView {
    /// The handle menu: Close, the three flags, Edit.
    pub fn menu(&self) -> Vec<MenuEntry<'_>> {
        let item = |id, label, kind| {
            MenuEntry::Item(MenuItem {
                id,
                label,
                icon: None,
                shortcut: None,
                kind,
                enabled: true,
            })
        };
        vec![
            item("s-at-close", &self.labels.close, MenuKind::Normal),
            MenuEntry::Separator,
            item("s-at-lock", &self.labels.lock, MenuKind::Check(self.flags[0])),
            item("s-at-topmost", &self.labels.top, MenuKind::Check(self.flags[1])),
            item(
                "s-at-startup",
                &self.labels.startup,
                MenuKind::Check(self.flags[2]),
            ),
            MenuEntry::Separator,
            item("s-at-edit", &self.labels.edit, MenuKind::Normal),
        ]
    }

    /// The action of the menu entry at `index` (as listed by `menu`).
    pub fn menu_action(&self, index: usize) -> Option<StripAction> {
        // Indices follow `menu`; the dividers at 1 and 5 are never picked
        match index {
            0 => Some(StripAction::Close),
            2 => Some(StripAction::Set(OptionsPatch::LockPosition(!self.flags[0]))),
            3 => Some(StripAction::Set(OptionsPatch::StayTopMost(!self.flags[1]))),
            4 => Some(StripAction::Set(OptionsPatch::RunAtStartup(!self.flags[2]))),
            6 => Some(StripAction::Edit),
            _ => None,
        }
    }
}

/// The strip's state: the hub and whether something is dragged over.
pub struct StripState {
    hub: Arc<ToolbarHub>,
    dropping: bool,
}

impl StripState {
    /// A strip over `hub`.
    pub fn new(hub: Arc<ToolbarHub>) -> Self {
        Self { hub, dropping: false }
    }

    /// Something is (or is no longer) dragged over the strip.
    pub fn hover(&mut self, over: bool) {
        self.dropping = over;
    }

    /// Files were dropped: they are uploaded.
    pub fn drop_files(&mut self, files: Vec<String>) {
        self.dropping = false;
        // Nothing to upload without a file path
        if !files.is_empty() {
            self.hub.services.drop_files(files);
        }
    }

    /// What to draw now.
    pub fn view(&self, i18n: &I18n) -> StripView {
        let state = self.hub.strip_state();
        let entries = state
            .list
            .iter()
            .enumerate()
            .map(|(index, job)| entry(index, job))
            .collect();
        StripView {
            handle_title: i18n.tr("toolbar-handle"),
            entries,
            drop_hint: self.dropping.then(|| i18n.tr("toolbar-drop")),
            movable: !state.lock_position,
            labels: MenuLabels {
                close: i18n.tr("toolbar-close"),
                lock: i18n.tr("toolbar-lock"),
                top: i18n.tr("toolbar-top"),
                startup: i18n.tr("toolbar-startup"),
                edit: i18n.tr("toolbar-edit"),
            },
            flags: [state.lock_position, state.stay_top_most, state.run_at_startup],
        }
    }

    /// Applies one action.
    pub fn apply(&mut self, action: StripAction) -> Followup {
        // Each action reaches the host once
        match action {
            StripAction::Run(job) => self.hub.services.run_job(&job),
            StripAction::Set(patch) => {
                self.hub.services.set_options(patch);
                self.hub.forget_pushed();
            }
            StripAction::Edit => self.hub.set_editor(true),
            StripAction::Close => self.hub.close_strip(),
            StripAction::Drag => return Followup::StartDrag, // a drag starts the window move
        }
        Followup::Stay
    }
}

/// The entry for one job of the list.
fn entry(index: usize, job: &str) -> EntryView {
    // None is a separator between groups of buttons
    if is_toolbar_separator(job) {
        return EntryView {
            id: format!("s-at-separator-{index}"),
            job: job.to_owned(),
            title: String::new(),
            icon: None,
        };
    }
    EntryView {
        id: format!("s-at-job-{job}"),
        job: job.to_owned(),
        title: job_title(job),
        icon: Some(icon_of_job(job)),
    }
}
