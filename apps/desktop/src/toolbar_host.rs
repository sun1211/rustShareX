//! The actions toolbar, the quick task menu editor and the print windows on the desktop (R9-07).
//!
//! Original: `ActionsToolbarWindow`, `QuickTaskMenuEditorWindow`, `PrintForm`. Ported from: `$TS` toolbar and print
//! windows. The settings live in the application settings document through [`ToolbarSettings`]; the jobs the strip
//! runs reach the kernel as `jobs.run` through the shell's inbox, and pages go to the platform printer.

use crate::logging::Logger;
use crate::toolbar_settings::ToolbarSettings;
use std::sync::{Arc, Mutex, PoisonError};
use sx_contracts::origin::Origin;
use sx_feature_actions_toolbar::ui::{
    ActionsToolbarEditorWindow, ActionsToolbarWindow, QuickTaskEditorWindow,
};
use sx_feature_actions_toolbar::{
    OptionsPatch, QuickTaskServices, TOOLBAR_EN, ToolbarHub, ToolbarServices, controller::ToolbarState,
};
use sx_feature_print::PRINT_EN;
use sx_feature_print::hub::{PrintHub, PrintUiHost};
use sx_feature_print::service::{
    PagePrinter, PrintDeps, PrintJob, PrintOptions, PrintOutcome, PrintService, PrintSettingsStore,
};
use sx_feature_print::ui::{PrintOptionsWindow, PrintPreviewWindow};
use sx_kernel::CommandRequest;
use sx_kernel::inbox::{InboxItem, InboxSender};
use sx_menu_model::QuickTask;
use sx_platform::displays::Displays;
use sx_platform::print::{PrintSettings, Printer};
use sx_shell::{Shell, ViewportKind};

/// Sends a command to the kernel once the shell (and so its inbox) exists.
#[derive(Default)]
pub struct LateSender {
    inner: Mutex<Option<InboxSender>>,
}

impl LateSender {
    /// Sets the real sender.
    pub fn set(&self, sender: InboxSender) {
        // The slot is replaced as a whole
        *self.inner.lock().unwrap_or_else(PoisonError::into_inner) = Some(sender);
    }

    /// Posts a command as the UI would; before the shell exists nothing is sent.
    pub fn post(&self, id: &'static str, params: serde_json::Value) {
        let sender = self.inner.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Without a shell there is no inbox to post to
        if let Some(sender) = sender {
            sender.post(InboxItem {
                request: CommandRequest {
                    id: id.into(),
                    params,
                },
                origin: Origin::Ui,
                stamp: None,
            });
        }
    }
}

/// The strip's services over the settings, and the jobs it runs.
pub struct DesktopToolbarServices {
    settings: ToolbarSettings,
    sender: Arc<LateSender>,
    displays: Arc<dyn Displays>,
}

impl DesktopToolbarServices {
    /// Services over `settings`.
    pub fn new(settings: ToolbarSettings, sender: Arc<LateSender>, displays: Arc<dyn Displays>) -> Self {
        Self {
            settings,
            sender,
            displays,
        }
    }
}

impl ToolbarServices for DesktopToolbarServices {
    fn state(&self) -> ToolbarState {
        self.settings.state()
    }

    fn set_options(&self, patch: OptionsPatch) {
        let mut state = self.settings.state();
        // Each patch changes exactly one flag
        match patch {
            OptionsPatch::LockPosition(on) => state.lock_position = on,
            OptionsPatch::StayTopMost(on) => state.stay_top_most = on,
            OptionsPatch::RunAtStartup(on) => state.run_at_startup = on,
        }
        self.settings.set_state(state);
    }

    fn set_list(&self, list: Vec<String>) {
        let mut state = self.settings.state();
        state.list = list;
        self.settings.set_state(state);
    }

    fn run_job(&self, job: &str) {
        self.sender.post("jobs.run", serde_json::json!({ "job": job }));
    }

    fn drop_files(&self, files: Vec<String>) {
        // Every dropped file is uploaded by its own job
        for file in files {
            self.sender.post(
                "jobs.run",
                serde_json::json!({ "job": "FileUpload", "file": file }),
            );
        }
    }

    fn saved_position(&self) -> Option<(f64, f64)> {
        self.settings.position()
    }

    fn save_position(&self, x: f64, y: f64) {
        self.settings.set_position(x, y);
    }

    fn is_on_screen(&self, x: f64, y: f64) -> bool {
        // A display that cannot be listed counts as no display
        let list = self.displays.list().unwrap_or_default();
        list.iter().any(|d| {
            let b = d.bounds;
            x >= b.x && x < b.x + b.width && y >= b.y && y < b.y + b.height
        })
    }
}

/// The quick tasks of the settings.
pub struct DesktopQuickTasks {
    settings: ToolbarSettings,
}

impl DesktopQuickTasks {
    /// Quick tasks over `settings`.
    pub fn new(settings: ToolbarSettings) -> Self {
        Self { settings }
    }
}

impl QuickTaskServices for DesktopQuickTasks {
    fn list(&self) -> Vec<QuickTask> {
        self.settings.quick()
    }

    fn save(&self, list: Vec<QuickTask>) {
        self.settings.set_quick(list);
    }

    fn reset(&self) -> Vec<QuickTask> {
        let defaults = crate::toolbar_settings::default_tasks();
        self.settings.set_quick(defaults.clone());
        defaults
    }
}

/// The print options of the settings.
struct SettingsPrint(ToolbarSettings);

impl PrintSettingsStore for SettingsPrint {
    fn get(&self) -> PrintOptions {
        self.0.print()
    }

    fn set(&self, settings: PrintOptions) {
        self.0.set_print(settings);
    }
}

/// Prints a job's page through the platform printer.
struct PlatformPagePrinter(Arc<dyn Printer>);

impl PagePrinter for PlatformPagePrinter {
    fn print(&self, job: &PrintJob) -> PrintOutcome {
        // The job carries a PNG; the platform printer takes pixels
        let decoded = match sx_codecs::decode_image_raw(&job.png) {
            Ok(image) => image,
            // An undecodable picture cannot be printed
            Err(error) => return PrintOutcome::Failed(Some(error.to_string())),
        };
        let picture = sx_contracts::image::RgbaImage {
            width: decoded.width(),
            height: decoded.height(),
            data: decoded.data().into(),
        };
        // A blank printer name is the default printer; the page layout decides the orientation
        let settings = PrintSettings {
            printer: (!job.printer.is_empty()).then(|| job.printer.clone()),
            copies: 1,
            landscape: job.layout.page_w > job.layout.page_h,
            fit_to_page: true,
        };
        // The OS message tells the user why the job was refused
        match self.0.print(&picture, &settings) {
            Ok(()) => PrintOutcome::Printed,
            Err(error) => PrintOutcome::Failed(Some(error.to_string())),
        }
    }
}

/// What the desktop composes for the toolbar and print windows.
pub struct ToolbarParts {
    /// The toolbar windows' hub.
    pub hub: Arc<ToolbarHub>,
    /// The print service shared by its windows and the feature.
    pub print: Arc<PrintService>,
    /// What the print windows draw.
    pub print_host: PrintUiHost,
    /// Set once the shell exists: the strip's jobs reach the kernel through it.
    pub sender: Arc<LateSender>,
    /// The toolbar, quick task and print settings; its frame hook syncs them with the settings document.
    pub settings: ToolbarSettings,
}

/// Builds the hub and the print service over the platform; `sender` is the app's one late-bound inbox sender, which the
/// strip's jobs wait on until the shell exists.
pub fn build(
    displays: Arc<dyn Displays>,
    printer: Arc<dyn Printer>,
    sender: Arc<LateSender>,
) -> ToolbarParts {
    // The strip's settings, shared by its services and the print settings
    let settings = ToolbarSettings::default();
    let hub = ToolbarHub::new(
        Arc::new(DesktopToolbarServices::new(
            settings.clone(),
            Arc::clone(&sender),
            displays,
        )),
        Arc::new(DesktopQuickTasks::new(settings.clone())),
    );
    let windows = PrintHub::new();
    let skip = settings.clone();
    let print = Arc::new(PrintService::new(PrintDeps {
        settings: Arc::new(SettingsPrint(settings.clone())),
        dont_show_settings_dialog: Box::new(move || skip.dont_show_print_dialog()),
        printer: Arc::new(PlatformPagePrinter(printer)),
        windows: windows.clone(),
    }));
    ToolbarParts {
        hub,
        print_host: PrintUiHost {
            service: Arc::clone(&print),
            hub: windows,
        },
        print,
        sender,
        settings,
    }
}

/// Adds the catalogs and the contents of the toolbar, quick task editor and print viewports.
pub fn install_toolbar_windows(shell: &mut Shell, log: &Logger, parts: &ToolbarParts) {
    parts.sender.set(shell.sender());
    // A rejected catalog leaves the keys showing as themselves; say so
    for (name, text) in [("actions-toolbar", TOOLBAR_EN), ("print", PRINT_EN)] {
        // A catalog that fails to load only costs its texts, not the window
        if let Err(error) = shell.i18n_mut().add_resource("en", name, text) {
            log.info(&format!("i18n {name}: {error}"));
        }
    }
    let contents: Vec<(ViewportKind, Box<dyn sx_shell::windows::WindowContent>)> = vec![
        (
            ViewportKind::ActionsToolbar,
            Box::new(ActionsToolbarWindow::new(Arc::clone(&parts.hub))),
        ),
        (
            ViewportKind::ActionsToolbarEditor,
            Box::new(ActionsToolbarEditorWindow::new(Arc::clone(&parts.hub))),
        ),
        (
            ViewportKind::QuickTaskEditor,
            Box::new(QuickTaskEditorWindow::new(Arc::clone(&parts.hub))),
        ),
        (
            ViewportKind::PrintOptions,
            Box::new(PrintOptionsWindow::new(parts.print_host.clone())),
        ),
        (
            ViewportKind::PrintPreview,
            Box::new(PrintPreviewWindow::new(parts.print_host.clone())),
        ),
    ];
    // One content per viewport
    for (kind, content) in contents {
        // A window that cannot register is logged and the rest still install
        if let Err(error) = shell.windows_mut().register(kind, content) {
            log.info(&format!("toolbar window content: {error}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // The two flag sets the nine original quick tasks are compared against
    use sx_contracts::flags::{AfterCaptureTasks, AfterUploadTasks};

    /// Covers: [FS-19-05] the quick task editor starts with the nine original tasks, read from the defaults
    #[test]
    fn the_defaults_are_the_nine_original_quick_tasks() {
        let list = DesktopQuickTasks::new(ToolbarSettings::default()).list();
        // Nine presets
        assert_eq!(list.len(), 9);
        // The first saves and uploads, the fifth is the separator, the last only annotates
        assert_eq!(list[0].name.as_deref(), Some("Save, Upload, Copy URL"));
        assert_eq!(
            list[0].after_capture,
            AfterCaptureTasks::SAVE_IMAGE_TO_FILE | AfterCaptureTasks::UPLOAD_IMAGE_TO_HOST
        );
        assert_eq!(list[0].after_upload, AfterUploadTasks::COPY_URL_TO_CLIPBOARD);
        assert!(list[4].after_capture.is_empty());
        assert_eq!(list[8].after_capture, AfterCaptureTasks::ANNOTATE_IMAGE);
    }
}
