//! The window side of the screen tools: the shared session state the windows read and the kernel feature whose jobs open
//! the colour picker and the screen colour picker (S-COM-06, S-CAP-02).
//!
//! Original: `ColorPickerWindow`, `ScreenColorPickerWindow`. Ported from `$TS apps/desktop/src/main/tool-jobs.ts`.

use crate::color::service::ColorPickerService;
use crate::highlighter::MouseHighlighterService;
use crate::ruler::RulerService;
use crate::screen_picker::{PickMode, PickerEyedropper, ScreenColorPickerService};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_color::{ColorFormat, Rgba, hex_to_color};
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;
use sx_kernel::{Command, CommandError, CommandMeta, Ctx, Feature, FeatureKind, InstallError, Installer};
use sx_tools_data::mouse_highlighter::DrawCommand;

/// One colour picker session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorSession {
    /// The colour a dialog starts from; `None` for the standalone tool.
    pub dialog: Option<Rgba>,
    /// Counts sessions so a window recognises a new one.
    pub id: u64,
}

/// Dialog mode opens with `dialog:AARRGGBB` (the colour to start from); anything else is the standalone tool.
/// Original: `parseDialogRequest`.
pub fn parse_dialog_request(initial: Option<&str>) -> Option<Rgba> {
    // Only the dialog form carries a starting colour
    let hex = initial?.strip_prefix("dialog:")?;
    hex_to_color(hex, ColorFormat::Argb)
}

#[derive(Default)]
struct Inner {
    color: Option<ColorSession>,
    // What the last dialog handed back: the colour, or `None` for Cancel
    color_answer: Option<Option<Rgba>>,
    next_id: u64,
    // The mouse highlighter window is open
    highlighter_window: bool,
    // Why the last start failed
    highlighter_error: Option<String>,
    // The latest frame of the overlay
    highlights: Vec<DrawCommand>,
    // Where the overlay sits: left, top, width, height in screen points
    overlay_area: Option<(f32, f32, f32, f32)>,
}

/// Locks, treating a poisoned lock as still usable (the data is plain state).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What wakes the UI after a change from another thread.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// Shared state of the screen-tool windows.
#[derive(Clone, Default)]
pub struct ScreenToolsHub {
    inner: Arc<Mutex<Inner>>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl ScreenToolsHub {
    /// An empty hub.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the callback that wakes the UI.
    pub fn set_waker(&self, waker: Waker) {
        *lock(&self.waker) = Some(waker);
    }

    /// Wakes the UI when one is attached.
    pub fn wake(&self) {
        let waker = lock(&self.waker).clone();
        // Only an attached UI has something to wake
        if let Some(wake) = waker {
            wake();
        }
    }

    /// Opens a colour picker session.
    pub fn open_color(&self, dialog: Option<Rgba>) {
        // Each open is a new session so an open window restarts
        {
            let mut inner = lock(&self.inner);
            inner.next_id += 1;
            let id = inner.next_id;
            inner.color = Some(ColorSession { dialog, id });
            inner.color_answer = None;
        }
        self.wake();
    }

    /// The open colour picker session.
    pub fn color(&self) -> Option<ColorSession> {
        lock(&self.inner).color.clone()
    }

    /// Closes the colour picker; a dialog's answer is kept for its caller.
    pub fn close_color(&self, answer: Option<Option<Rgba>>) {
        {
            let mut inner = lock(&self.inner);
            inner.color = None;
            // A plain close keeps the answer of an earlier accept
            if answer.is_some() {
                inner.color_answer = answer;
            }
        }
        self.wake();
    }

    /// Opens or closes the mouse highlighter window.
    pub fn set_highlighter_window(&self, open: bool) {
        lock(&self.inner).highlighter_window = open;
        self.wake();
    }

    /// Whether the mouse highlighter window is open.
    pub fn highlighter_window(&self) -> bool {
        lock(&self.inner).highlighter_window
    }

    /// Remembers why the last start failed (`None` clears it).
    pub fn set_highlighter_error(&self, error: Option<String>) {
        lock(&self.inner).highlighter_error = error;
        self.wake();
    }

    /// Why the last start failed.
    pub fn highlighter_error(&self) -> Option<String> {
        lock(&self.inner).highlighter_error.clone()
    }

    /// The overlay's next frame.
    pub fn set_highlights(&self, commands: Vec<DrawCommand>) {
        lock(&self.inner).highlights = commands;
        self.wake();
    }

    /// Tells where the overlay sits (the primary display).
    pub fn set_overlay_area(&self, area: (f32, f32, f32, f32)) {
        lock(&self.inner).overlay_area = Some(area);
    }

    /// Where the overlay sits: left, top, width, height in screen points.
    pub fn overlay_area(&self) -> (f32, f32, f32, f32) {
        lock(&self.inner)
            .overlay_area
            .unwrap_or((0.0, 0.0, 1280.0, 800.0))
    }

    /// The overlay's current frame.
    pub fn highlights(&self) -> Vec<DrawCommand> {
        lock(&self.inner).highlights.clone()
    }

    /// What the last dialog handed back: `Some(Some(colour))` for OK, `Some(None)` for Cancel, `None` while open.
    pub fn color_answer(&self) -> Option<Option<Rgba>> {
        lock(&self.inner).color_answer
    }
}

/// The host the windows and the feature share.
#[derive(Clone)]
pub struct ScreenToolsHost {
    color: ColorPickerService,
    picker: ScreenColorPickerService,
    ruler: RulerService,
    highlighter: Option<MouseHighlighterService>,
    system: Option<crate::system::SystemTools>,
    hub: ScreenToolsHub,
    /// The lease a recording holds the highlighter with (`None` while no recording holds it); clones share it.
    recording_lease: Arc<std::sync::Mutex<Option<u64>>>,
}

impl ScreenToolsHost {
    /// A host over the screen colour picker and the colour picker's clipboard and settings; the colour picker's
    /// eyedropper is the screen colour picker in "return" mode.
    pub fn new(
        settings: Arc<dyn crate::color::service::ColorSettings>,
        clipboard: Arc<dyn sx_platform::clipboard::Clipboard>,
        picker: ScreenColorPickerService,
    ) -> Self {
        let eyedropper = Arc::new(PickerEyedropper(picker.clone()));
        // The ruler freezes through the same capture as the picker
        let ruler = RulerService::new(picker.freezer(), clipboard.clone());
        Self {
            color: ColorPickerService::new(settings, clipboard, eyedropper),
            picker,
            ruler,
            highlighter: None,
            system: None,
            hub: ScreenToolsHub::new(),
            recording_lease: Arc::default(),
        }
    }

    /// Adds the mouse highlighter.
    pub fn with_highlighter(mut self, highlighter: MouseHighlighterService) -> Self {
        self.highlighter = Some(highlighter);
        self
    }

    /// Adds the system tools (window tools, clipboard viewer, network monitor).
    pub fn with_system(mut self, system: crate::system::SystemTools) -> Self {
        let hub = self.hub.clone();
        let wake = system.hub.clone();
        // The windows redraw on the screen hub's wake as well as on the system hub's
        wake.set_waker(Arc::new(move || hub.wake()));
        self.system = Some(system);
        self
    }

    /// The system tools, when the host has them.
    pub fn system(&self) -> Option<&crate::system::SystemTools> {
        self.system.as_ref()
    }

    /// The ruler service.
    pub fn ruler(&self) -> &RulerService {
        &self.ruler
    }

    /// The mouse highlighter, when the host has one.
    pub fn highlighter(&self) -> Option<&MouseHighlighterService> {
        self.highlighter.as_ref()
    }

    /// The colour picker service.
    pub fn color(&self) -> &ColorPickerService {
        &self.color
    }

    /// The screen colour picker service.
    pub fn picker(&self) -> &ScreenColorPickerService {
        &self.picker
    }

    /// The shared window state.
    pub fn hub(&self) -> &ScreenToolsHub {
        &self.hub
    }
}

/// Holds the host in a slice; never written.
#[derive(Clone)]
pub struct WindowsEnv(pub ScreenToolsHost);

impl Serialize for WindowsEnv {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Handles hold nothing worth showing
        serializer.serialize_unit()
    }
}

/// The host of the context.
pub(crate) fn host(ctx: &Ctx) -> Result<ScreenToolsHost, CommandError> {
    Ok(ctx.read::<WindowsEnv>()?.0.clone())
}

/// Params of `tools_screen.color.open`.
#[derive(Deserialize, Serialize, Default)]
pub struct OpenColorParams {
    /// `dialog:AARRGGBB` for dialog mode.
    #[serde(default)]
    pub initial: Option<String>,
}

/// `ColorPicker`: opens the window, in dialog mode when a starting colour came with it.
pub struct OpenColor;

impl Command for OpenColor {
    const ID: &'static str = "tools_screen.color.open";
    type Params = OpenColorParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_screen.color.open")
    }

    fn run(ctx: &mut Ctx, p: OpenColorParams) -> Result<(), CommandError> {
        host(ctx)?
            .hub()
            .open_color(parse_dialog_request(p.initial.as_deref()));
        Ok(())
    }
}

/// Params of the commands without any.
#[derive(Deserialize, Serialize, Default)]
pub struct NoParams {}

/// Closes the colour picker (a dialog answers Cancel).
pub struct CloseColor;

impl Command for CloseColor {
    const ID: &'static str = "tools_screen.color.close";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_screen.color.close")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let host = host(ctx)?;
        // A dialog that is closed answers Cancel; the standalone tool has no answer
        let answer = host.hub().color().and_then(|s| s.dialog).map(|_| None);
        host.hub().close_color(answer);
        Ok(())
    }
}

/// Params of `tools_screen.color.accept`.
#[derive(Deserialize, Serialize)]
pub struct AcceptParams {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha.
    pub a: u8,
}

/// The dialog's OK: the colour is handed back and joins the recent colours.
pub struct AcceptColor;

impl Command for AcceptColor {
    const ID: &'static str = "tools_screen.color.accept";
    type Params = AcceptParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_screen.color.accept")
    }

    fn run(ctx: &mut Ctx, p: AcceptParams) -> Result<(), CommandError> {
        // The accepted colour goes to the recent list and the closing dialog
        let host = host(ctx)?;
        let color = Rgba {
            r: p.r,
            g: p.g,
            b: p.b,
            a: p.a,
        };
        host.color().add_recent(color);
        host.hub().close_color(Some(Some(color)));
        Ok(())
    }
}

/// `ScreenColorPicker`: freezes the screen and starts a pick that copies the colour.
pub struct StartScreenPicker;

impl Command for StartScreenPicker {
    const ID: &'static str = "tools_screen.screen_picker.start";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_screen.screen_picker.start")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let host = host(ctx)?;
        // Without a capture there is nothing to pick from
        if !host.picker().begin(PickMode::Copy) {
            return Err(CommandError::Failed {
                key: "tools-screen-capture".to_owned(),
                detail: String::new(),
            });
        }
        host.hub().wake();
        Ok(())
    }
}

/// Cancels a running screen pick (the OS close of its window).
pub struct CancelScreenPicker;

impl Command for CancelScreenPicker {
    const ID: &'static str = "tools_screen.screen_picker.cancel";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_screen.screen_picker.cancel")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        host(ctx)?.picker().cancel();
        Ok(())
    }
}

/// `Ruler`: freezes the screen and opens the measuring overlay.
pub struct StartRuler;

impl Command for StartRuler {
    const ID: &'static str = "tools_screen.ruler.start";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_screen.ruler.start")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let host = host(ctx)?;
        // Without a capture there is nothing to measure
        if !host.ruler().begin() {
            return Err(CommandError::Failed {
                key: "tools-screen-capture".to_owned(),
                detail: String::new(),
            });
        }
        host.hub().wake();
        Ok(())
    }
}

/// Ends the ruler session (Esc, an empty right click, the OS close).
pub struct CloseRuler;

impl Command for CloseRuler {
    const ID: &'static str = "tools_screen.ruler.close";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_screen.ruler.close")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let host = host(ctx)?;
        host.ruler().close();
        host.hub().wake();
        Ok(())
    }
}

/// `MouseHighlighter`: opens the window with the Start / Stop button.
pub struct OpenHighlighter;

impl Command for OpenHighlighter {
    const ID: &'static str = "tools_screen.highlighter.open";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_screen.highlighter.open")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let host = host(ctx)?;
        // A host without a mouse highlighter cannot open its window
        if host.highlighter().is_none() {
            return Err(CommandError::Failed {
                key: "tools-screen-highlighter".to_owned(),
                detail: String::new(),
            });
        }
        host.hub().set_highlighter_error(None);
        host.hub().set_highlighter_window(true);
        Ok(())
    }
}

/// Closes the mouse highlighter window (the highlighting itself keeps running).
pub struct CloseHighlighter;

impl Command for CloseHighlighter {
    const ID: &'static str = "tools_screen.highlighter.close";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_screen.highlighter.close")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        host(ctx)?.hub().set_highlighter_window(false);
        Ok(())
    }
}

/// Params of `tools_screen.highlighter.toggle`.
#[derive(Deserialize, Serialize)]
pub struct ToggleParams {
    /// Whether highlighting should be on.
    pub on: bool,
}

/// The window's Start / Stop button (Original: `SetManualActive`).
pub struct ToggleHighlighter;

impl Command for ToggleHighlighter {
    const ID: &'static str = "tools_screen.highlighter.toggle";
    type Params = ToggleParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_screen.highlighter.toggle")
    }

    fn run(ctx: &mut Ctx, p: ToggleParams) -> Result<(), CommandError> {
        let host = host(ctx)?;
        // Without a highlighter feature the toggle cannot work
        let Some(highlighter) = host.highlighter() else {
            // Report the missing feature as a failed command
            return Err(CommandError::Failed {
                key: "tools-screen-highlighter".to_owned(),
                detail: String::new(),
            });
        };
        // A refused start is shown in the window and the state stays as it was
        host.hub().set_highlighter_error(highlighter.set_active(p.on));
        Ok(())
    }
}

/// Turns the highlighter on when the app starts and the options ask for it (Original: `ActivateOnStartup`).
pub struct StartHighlighterAtStartup;

impl Command for StartHighlighterAtStartup {
    const ID: &'static str = "tools_screen.highlighter.startup";
    type Params = NoParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_screen.highlighter.startup")
    }

    fn run(ctx: &mut Ctx, _p: NoParams) -> Result<(), CommandError> {
        let host = host(ctx)?;
        // A host without a highlighter has nothing to start
        let Some(highlighter) = host.highlighter() else {
            return Ok(());
        };
        // A refused start leaves it off; the service tells the window's error line itself
        highlighter.activate_on_startup();
        Ok(())
    }
}

/// Params of `tools_screen.highlighter.recording`.
#[derive(Deserialize, Serialize)]
pub struct HoldParams {
    /// Whether a recording that asked for the highlighter is running.
    pub on: bool,
}

/// A recording that asked for the highlighter holds it on until it ends (Original: `BeginRecordingAsync`); the hold is one
/// lease, so asking twice holds once and releasing without a hold changes nothing.
pub struct HoldHighlighterForRecording;

impl Command for HoldHighlighterForRecording {
    const ID: &'static str = "tools_screen.highlighter.recording";
    type Params = HoldParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.tools_screen.highlighter.recording")
    }

    fn run(ctx: &mut Ctx, p: HoldParams) -> Result<(), CommandError> {
        let host = host(ctx)?;
        // A host without a highlighter has nothing to hold
        let Some(highlighter) = host.highlighter() else {
            return Ok(());
        };
        let mut lease = host
            .recording_lease
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Hold once, release what is held
        match (p.on, lease.is_some()) {
            // A new hold
            (true, false) => *lease = Some(highlighter.begin_recording()),
            // The release of the hold that was taken
            (false, true) => {
                // The lease is gone from the host before the service lets go of it
                if let Some(id) = lease.take() {
                    highlighter.end_recording(id);
                }
            }
            // Already held, or nothing to release
            (true, true) | (false, false) => {}
        }
        Ok(())
    }
}

/// The feature that opens the windows.
pub struct ToolsScreenWindows {
    host: ScreenToolsHost,
}

impl ToolsScreenWindows {
    /// The feature over `host`.
    pub fn new(host: ScreenToolsHost) -> Self {
        Self { host }
    }
}

impl Feature for ToolsScreenWindows {
    fn id(&self) -> &'static str {
        "tools-screen-windows"
    }

    fn kind(&self) -> FeatureKind {
        FeatureKind::Domain
    }

    fn requires(&self) -> &'static [&'static str] {
        &[]
    }

    fn install(&self, ins: &mut Installer) -> Result<(), InstallError> {
        // The host first, then the commands and the job handlers
        // Each tool opens through a command, so register them all
        ins.slice(false, WindowsEnv(self.host.clone()))?;
        ins.command::<OpenColor>()?;
        ins.command::<CloseColor>()?;
        ins.command::<AcceptColor>()?;
        ins.command::<StartScreenPicker>()?;
        ins.command::<CancelScreenPicker>()?;
        ins.command::<StartRuler>()?;
        ins.command::<CloseRuler>()?;
        ins.command::<OpenHighlighter>()?;
        ins.command::<CloseHighlighter>()?;
        ins.command::<ToggleHighlighter>()?;
        ins.command::<StartHighlighterAtStartup>()?;
        ins.command::<HoldHighlighterForRecording>()?;
        // The system tool commands answer with a failure on a host built without the tools
        crate::system::commands::install(ins)?;
        ins.job_handler(JobHandler {
            job: JobKind::ColorPicker,
            command: "tools_screen.color.open",
        })?;
        ins.job_handler(JobHandler {
            job: JobKind::ScreenColorPicker,
            command: "tools_screen.screen_picker.start",
        })?;
        ins.job_handler(JobHandler {
            job: JobKind::Ruler,
            command: "tools_screen.ruler.start",
        })?;
        ins.job_handler(JobHandler {
            job: JobKind::MouseHighlighter,
            command: "tools_screen.highlighter.open",
        })
    }
}
