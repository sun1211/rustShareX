//! The eframe app: the shell plus the tray host and the main-window rules of S-SHELL-01/04.
//!
//! Original: `MainWindow` + `TrayIconService`. Ported from: `$TS apps/desktop/src/main/{index,tray}.ts`.

use crate::logging::Logger;
use eframe::egui::{self, Context, ViewportCommand};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use sx_kernel::Dispatcher;
use sx_platform::native::desktop::tray::{NativeTray, TrayHost};
use sx_platform::tray::{Tray, TrayEvent, TrayMenuItem};
use sx_shell::{QuitIntent, Shell};

/// Tray menu id: show the main window.
pub const MENU_SHOW: &str = "show";
/// Tray menu id: quit.
pub const MENU_QUIT: &str = "quit";

/// Requests other threads make of the UI thread besides quitting.
#[derive(Clone, Default)]
pub struct ShowIntent(Arc<AtomicBool>);

impl ShowIntent {
    /// Asks for the main window to be shown and focused.
    pub fn request(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Takes the request (true once per request).
    fn take(&self) -> bool {
        self.0.swap(false, Ordering::SeqCst)
    }
}

/// The tray menu of this step: Show and Quit (the full menu comes with S-SHELL-04).
pub fn tray_menu() -> Vec<TrayMenuItem> {
    // Two flat rows, both enabled
    vec![
        TrayMenuItem {
            id: MENU_SHOW.to_owned(),
            label: "Show ShareX".to_owned(),
            enabled: true,
            children: Vec::new(),
        },
        TrayMenuItem {
            id: MENU_QUIT.to_owned(),
            label: "Quit".to_owned(),
            enabled: true,
            children: Vec::new(),
        },
    ]
}

/// Routes tray events: a click or "Show" shows the window, "Quit" quits.
pub fn route_tray_event(event: &TrayEvent, show: &ShowIntent, quit: &QuitIntent) {
    // One arm per event kind
    match event {
        TrayEvent::Click | TrayEvent::DoubleClick => show.request(),
        TrayEvent::MenuItem(id) => route_menu(id, show, quit),
    }
}

/// Routes one menu row.
fn route_menu(id: &str, show: &ShowIntent, quit: &QuitIntent) {
    // Unknown ids are ignored
    match id {
        MENU_SHOW => show.request(),
        MENU_QUIT => quit.request(),
        _ => {}
    }
}

/// A 32×32 RGBA disc in the accent colour (the real icon asset comes with the app bundle card).
pub fn tray_icon_rgba() -> Vec<u8> {
    const SIZE: u32 = 32;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let centre = (SIZE as f32 - 1.0) / 2.0;
    // Row by row, pixel by pixel
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (dx, dy) = (x as f32 - centre, y as f32 - centre);
            // Inside the disc: accent blue, opaque; outside: transparent
            let inside = dx * dx + dy * dy <= 14.0 * 14.0;
            // The alpha channel decides the shape
            let alpha = if inside { 0xff } else { 0x00 };
            rgba.extend_from_slice(&[0x2b, 0x7c, 0xff, alpha]);
        }
    }
    rgba
}

/// A function run every frame with the dispatcher.
pub type FrameHook = Box<dyn FnMut(&mut Dispatcher)>;

/// What `eframe` runs.
pub struct DesktopApp {
    shell: Shell,
    show: ShowIntent,
    tray: NativeTray,
    // Kept alive: dropping it removes the icon
    host: Option<TrayHost>,
    log: Arc<Logger>,
    // `-silent`: hide once eframe has shown the window after its first frame
    hide_after_first_frame: bool,
    // Run on the UI thread after the shell's pump, every frame (the control channel answers its calls here)
    frame_hooks: Vec<FrameHook>,
}

impl DesktopApp {
    /// The app over a started shell. `host` is the live tray icon, or `None` when the OS gave none.
    pub fn new(
        shell: Shell,
        show: ShowIntent,
        tray: NativeTray,
        host: Option<TrayHost>,
        log: Arc<Logger>,
        silent: bool,
    ) -> Self {
        let has_host = host.is_some();
        Self {
            shell,
            show,
            tray,
            host,
            log,
            // Without a tray the window is the only way in, so a silent start keeps it
            hide_after_first_frame: silent && has_host,
            frame_hooks: Vec::new(),
        }
    }

    /// Adds a function that runs every frame with the dispatcher.
    pub fn add_frame_hook(&mut self, hook: FrameHook) {
        self.frame_hooks.push(hook);
    }

    /// The shell.
    pub fn shell(&mut self) -> &mut Shell {
        &mut self.shell
    }

    /// Hides the window on the second frame; asks for that frame first.
    fn hide_silent_start(&mut self, ctx: &Context) {
        // The first frame has run: eframe shows the window after it, so hide on the next one
        if self.shell.frames() < 2 {
            ctx.request_repaint();
            return;
        }
        self.hide_after_first_frame = false;
        self.log.info("main window: silent start, hidden");
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    }
}

/// Shows and focuses the main window.
fn show_window(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
}

/// Hides the main window instead of closing it.
fn hide_window(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
}

impl eframe::App for DesktopApp {
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.shell.logic(ctx);
        // Hooks see the state after this frame's pump
        for hook in &mut self.frame_hooks {
            hook(self.shell.dispatcher());
        }
        // eframe shows the window after its first painted frame, so a silent start hides it right after that
        if self.hide_after_first_frame {
            self.hide_silent_start(ctx);
        }
        // A second launch, a tray click or "Show ShareX"
        if self.show.take() {
            self.log.info("main window: show");
            show_window(ctx);
        }
        // Close hides to the tray (S-SHELL-01) unless the app is quitting or has no tray
        let closing = ctx.input(|i| i.viewport().close_requested());
        let can_hide = self.host.is_some() && self.tray.visible();
        // Hide only when a quit is not under way
        if closing && can_hide && !self.shell.quit_intent().is_requested() {
            self.log.info("main window: hidden to tray");
            hide_window(ctx);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.shell.ui(ui);
    }
}

/// Makes the tray state: visible, tooltip and menu, routed to the intents.
pub fn prepare_tray(tray: &NativeTray, ctx: &Context, show: &ShowIntent, quit: &QuitIntent) {
    // Setters on `NativeTray` only fail on an invalid menu; ours is fixed and valid
    let _ = tray.set_visible(true);
    let _ = tray.set_tooltip("ShareX");
    let _ = tray.set_menu(tray_menu());
    let (show, quit, ctx) = (show.clone(), quit.clone(), ctx.clone());
    let _ = tray.set_sink(Box::new(move |event| {
        route_tray_event(&event, &show, &quit);
        // The window may be hidden: the repaint makes the next frame act on the intent
        ctx.request_repaint();
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_ids_route_to_the_right_intent() {
        let (show, quit) = (ShowIntent::default(), QuitIntent::default());
        // Quit does not show
        route_tray_event(&TrayEvent::MenuItem(MENU_QUIT.to_owned()), &show, &quit);
        assert!(quit.is_requested());
        assert!(!show.take());
        // Show does not quit
        let quit = QuitIntent::default();
        route_tray_event(&TrayEvent::MenuItem(MENU_SHOW.to_owned()), &show, &quit);
        assert!(show.take());
        assert!(!quit.is_requested());
    }

    #[test]
    fn click_shows_and_unknown_rows_do_nothing() {
        let (show, quit) = (ShowIntent::default(), QuitIntent::default());
        route_tray_event(&TrayEvent::MenuItem("nope".to_owned()), &show, &quit);
        assert!(!show.take() && !quit.is_requested());
        // A click shows, once
        route_tray_event(&TrayEvent::Click, &show, &quit);
        assert!(show.take());
        assert!(!show.take());
    }

    #[test]
    fn menu_is_valid_for_the_tray() {
        // The tray rejects empty or duplicate ids
        assert!(NativeTray::new().set_menu(tray_menu()).is_ok());
    }

    #[test]
    fn icon_has_the_right_size_and_a_visible_centre() {
        let rgba = tray_icon_rgba();
        assert_eq!(rgba.len(), 32 * 32 * 4);
        // Alpha of the centre pixel is opaque, the corner transparent
        assert_eq!(rgba[(16 * 32 + 16) * 4 + 3], 0xff);
        assert_eq!(rgba[3], 0x00);
    }
}
