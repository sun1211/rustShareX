//! RS3 spike (R0-12): tray icon, menu bar / app menu / Dock menu, global hotkeys, single instance with argv
//! forwarding and macOS "open document" events, all inside an eframe event loop. Every OS callback only appends to
//! the event log and asks egui for a repaint; the UI-side effects run in `App::logic` on the main thread.

use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager};
use interprocess::local_socket::traits::{ListenerExt, Stream as _};
use interprocess::local_socket::{GenericFilePath, ListenerOptions, Stream, ToFsName};
use muda::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// What an OS callback asks the UI thread to do (callbacks never touch egui windows directly).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Action {
    ToggleWindow,
    ShowWindow,
    ToggleDock,
    Quit,
}

/// State shared with every OS callback and the single-instance thread.
struct Shared {
    start: Instant,
    ctx: OnceLock<egui::Context>,
    log: Mutex<Vec<String>>,
    actions: Mutex<Vec<Action>>,
    hotkey_names: Mutex<HashMap<u32, String>>,
    menu_actions: Mutex<HashMap<MenuId, (String, Option<Action>)>>,
}

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();

fn shared() -> &'static Arc<Shared> {
    SHARED.get().expect("shared state is created in main")
}

fn state_dir() -> PathBuf {
    PathBuf::from(std::env::var("RS3_DIR").unwrap_or_else(|_| ".".into()))
}

/// Appends one event to memory and to `rs3-events.log` (`<ms since start> pid kind detail`), then wakes the UI.
fn log(kind: &str, detail: impl std::fmt::Display) {
    let s = shared();
    let line = format!("{:>7} {} {kind} {detail}", s.start.elapsed().as_millis(), std::process::id());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(state_dir().join("rs3-events.log")) {
        let _ = writeln!(f, "{line}");
    }
    println!("{line}");
    s.log.lock().unwrap().push(line);
    if let Some(ctx) = s.ctx.get() {
        ctx.request_repaint();
    }
}

fn push_action(a: Action) {
    shared().actions.lock().unwrap().push(a);
    if let Some(ctx) = shared().ctx.get() {
        ctx.request_repaint();
    }
}

// ---------------------------------------------------------------- single instance

fn socket_name() -> std::io::Result<interprocess::local_socket::Name<'static>> {
    state_dir().join("rs3.sock").to_fs_name::<GenericFilePath>()
}

/// Tries to hand argv to a running instance; `true` means one answered and this process should exit.
fn forward_to_running() -> bool {
    let Ok(name) = socket_name() else { return false };
    // A refused or missing socket means no live instance (a stale file is replaced when we become primary).
    let Ok(stream) = Stream::connect(name) else { return false };
    let msg = serde_json::json!({
        "argv": std::env::args().skip(1).collect::<Vec<_>>(),
        "cwd": std::env::current_dir().ok(),
    });
    let mut reader = BufReader::new(stream);
    if writeln!(reader.get_mut(), "{msg}").is_err() {
        return false;
    }
    let mut ack = String::new();
    // The primary acknowledges after it logged the message, so a missing ack counts as "not handled".
    reader.read_line(&mut ack).is_ok() && ack.trim() == "ok"
}

/// Listens for forwarded argv; each message is logged and shows the window.
fn spawn_listener() -> std::io::Result<()> {
    let path = state_dir().join("rs3.sock");
    // Remove a stale socket file left by a crashed instance (nobody answered in `forward_to_running`).
    let _ = std::fs::remove_file(&path);
    let listener = ListenerOptions::new().name(socket_name()?).create_sync()?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            if reader.read_line(&mut line).is_ok() {
                log("single-instance forwarded", line.trim());
                push_action(Action::ShowWindow);
                let _ = writeln!(reader.get_mut(), "ok");
            }
        }
    });
    Ok(())
}

// ---------------------------------------------------------------- macOS specifics

#[cfg(target_os = "macos")]
mod mac {
    use super::{log, shared};
    use objc2::ffi;
    use objc2::runtime::{AnyObject, Sel};
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use objc2_foundation::{MainThreadMarker, NSArray, NSURL};
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicPtr, Ordering};

    static DOCK_MENU: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

    /// Switches between a Dock-visible app and a menu-bar-only (accessory) app; returns the policy now in force.
    pub fn set_dock_icon(visible: bool) -> &'static str {
        let Some(mtm) = MainThreadMarker::new() else { return "not-main-thread" };
        let app = NSApplication::sharedApplication(mtm);
        let policy = if visible {
            NSApplicationActivationPolicy::Regular
        } else {
            NSApplicationActivationPolicy::Accessory
        };
        let _ = app.setActivationPolicy(policy);
        policy_name()
    }

    pub fn policy_name() -> &'static str {
        let Some(mtm) = MainThreadMarker::new() else { return "not-main-thread" };
        match NSApplication::sharedApplication(mtm).activationPolicy() {
            NSApplicationActivationPolicy::Regular => "regular",
            NSApplicationActivationPolicy::Accessory => "accessory",
            _ => "prohibited",
        }
    }

    extern "C" fn dock_menu(_this: *mut AnyObject, _sel: Sel, _app: *mut AnyObject) -> *mut c_void {
        DOCK_MENU.load(Ordering::SeqCst)
    }

    /// `application:openURLs:` (what `open -a app file` and URL schemes deliver once the app runs).
    extern "C" fn open_urls(_this: *mut AnyObject, _sel: Sel, _app: *mut AnyObject, urls: *mut AnyObject) {
        // SAFETY: Cocoa passes a live NSArray<NSURL> for the duration of the call.
        let urls = unsafe { &*(urls as *const NSArray<NSURL>) };
        for url in urls.iter() {
            log("open-document", url.absoluteString().map(|s| s.to_string()).unwrap_or_default());
        }
        super::push_action(super::Action::ShowWindow);
    }

    /// Adds the two delegate methods winit 0.30 does not implement to its `WinitApplicationDelegate` class.
    pub fn patch_delegate(dock_menu_ptr: *mut c_void) {
        DOCK_MENU.store(dock_menu_ptr, Ordering::SeqCst);
        // SAFETY: plain Objective-C runtime calls with matching type encodings (`@@:@` and `v@:@@`).
        unsafe {
            let cls = ffi::objc_getClass(c"WinitApplicationDelegate".as_ptr());
            if cls.is_null() {
                log("delegate-patch", "WinitApplicationDelegate class not found");
                return;
            }
            let add = |name: &std::ffi::CStr, imp: unsafe extern "C-unwind" fn(), types: &std::ffi::CStr| {
                let sel = ffi::sel_registerName(name.as_ptr()).expect("selector");
                ffi::class_addMethod(cls as *mut _, sel, imp, types.as_ptr())
            };
            let a = add(
                c"applicationDockMenu:",
                std::mem::transmute::<extern "C" fn(*mut AnyObject, Sel, *mut AnyObject) -> *mut c_void, unsafe extern "C-unwind" fn()>(dock_menu),
                c"@@:@",
            );
            let b = add(
                c"application:openURLs:",
                std::mem::transmute::<extern "C" fn(*mut AnyObject, Sel, *mut AnyObject, *mut AnyObject), unsafe extern "C-unwind" fn()>(open_urls),
                c"v@:@@",
            );
            log("delegate-patch", format!("dockMenu added={a:?} openURLs added={b:?}"));
        }
        let _ = shared();
    }
}

// ---------------------------------------------------------------- app

struct App {
    // The tray icon, menus and hotkey manager only live as long as these fields do.
    _tray: Option<TrayIcon>,
    _menu: Menu,
    _dock_menu: Menu,
    _hotkeys: GlobalHotKeyManager,
    visible: bool,
    dock_visible: bool,
}

/// A 32x32 filled disc used as the tray icon.
fn icon_rgba() -> Vec<u8> {
    let mut px = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32 {
        for x in 0..32 {
            // Inside the circle of radius 14 around the centre: opaque orange; outside: transparent.
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            if dx * dx + dy * dy <= 14.0 * 14.0 {
                px.extend_from_slice(&[255, 140, 0, 255]);
            } else {
                px.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    px
}

/// Registers every binding and reports each result separately (hotkey failures are per binding).
fn register_hotkeys(mgr: &GlobalHotKeyManager) {
    let s = shared();
    let ctrl_alt_shift = Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT;
    let bindings = [
        ("capture-region", HotKey::new(Some(ctrl_alt_shift), Code::F8)),
        ("capture-full", HotKey::new(Some(ctrl_alt_shift), Code::F9)),
        // Same combination as capture-region: the manager must refuse it.
        ("duplicate-of-region", HotKey::new(Some(ctrl_alt_shift), Code::F8)),
        // A key the system already owns (Spotlight).
        ("cmd-space", HotKey::new(Some(Modifiers::META), Code::Space)),
        // No modifier at all.
        ("bare-f12", HotKey::new(None, Code::F12)),
    ];
    for (name, hk) in bindings {
        // Remember the name by id so the event handler can say which binding fired.
        s.hotkey_names.lock().unwrap().entry(hk.id()).or_insert_with(|| name.to_owned());
        match mgr.register(hk) {
            Ok(()) => log("hotkey register", format!("{name} id={} OK", hk.id())),
            Err(e) => log("hotkey register", format!("{name} id={} ERR {e}", hk.id())),
        }
    }
}

fn build_menus() -> (Menu, Menu) {
    let s = shared();
    let register = |text: &str, action: Option<Action>| {
        let item = MenuItem::new(text, true, None);
        s.menu_actions.lock().unwrap().insert(item.id().clone(), (text.to_owned(), action));
        item
    };
    // Menu bar (macOS app menu): app submenu with a quit entry, plus a File submenu.
    let menu = Menu::new();
    let app_menu = Submenu::with_items(
        "rs3",
        true,
        &[&register("About rs3", None), &PredefinedMenuItem::separator(), &PredefinedMenuItem::quit(None)],
    )
    .expect("app submenu");
    let file_menu =
        Submenu::with_items(
            "File",
            true,
            &[&register("Show window", Some(Action::ShowWindow)), &register("Toggle Dock icon", Some(Action::ToggleDock))],
        )
        .expect("file submenu");
    menu.append_items(&[&app_menu, &file_menu]).expect("menu bar items");
    // Dock menu: its items are the ones shown when the Dock icon is right-clicked.
    let dock = Menu::new();
    dock.append_items(&[&register("Dock: Show window", Some(Action::ShowWindow)), &register("Dock: Quit", Some(Action::Quit))])
        .expect("dock items");
    (menu, dock)
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let s = shared();
        let _ = s.ctx.set(cc.egui_ctx.clone());
        log("startup", format!("policy={}", policy_name()));

        // Route every OS callback into the log and the action queue.
        TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| {
            match &e {
                // Only the button-up edge of a left click toggles the window; the rest is logged for the matrix.
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => {
                    log("tray", format!("{e:?}"));
                    push_action(Action::ToggleWindow);
                }
                TrayIconEvent::Move { .. } | TrayIconEvent::Enter { .. } | TrayIconEvent::Leave { .. } => {}
                _ => log("tray", format!("{e:?}")),
            }
        }));
        MenuEvent::set_event_handler(Some(Arc::new(|e: MenuEvent| {
            let entry = shared().menu_actions.lock().unwrap().get(e.id()).cloned();
            log("menu", format!("{:?}", entry.as_ref().map(|(t, _)| t)));
            if let Some((_, Some(a))) = entry {
                push_action(a);
            }
        })));
        GlobalHotKeyEvent::set_event_handler(Some(|e: GlobalHotKeyEvent| {
            let name = shared().hotkey_names.lock().unwrap().get(&e.id).cloned().unwrap_or_default();
            log("hotkey", format!("{name} {:?}", e.state));
        }));

        let (menu, dock_menu) = build_menus();
        #[cfg(target_os = "macos")]
        {
            use muda::ContextMenu;
            menu.init_for_nsapp();
            mac::patch_delegate(dock_menu.ns_menu());
        }

        let tray = TrayIconBuilder::new()
            .with_tooltip("rs3 spike")
            .with_icon(tray_icon::Icon::from_rgba(icon_rgba(), 32, 32).expect("icon"))
            .with_icon_as_template(false)
            // The left click is ours (toggle window); the context menu opens on right click.
            .with_menu_on_left_click(false)
            .with_menu(Box::new(build_menus().0))
            .build();
        match &tray {
            Ok(t) => log("tray", format!("created rect={:?}", t.rect().map(|r| (r.position, r.size)))),
            Err(e) => log("tray", format!("ERR {e}")),
        }

        let hotkeys = GlobalHotKeyManager::new().expect("hotkey manager");
        register_hotkeys(&hotkeys);

        if std::env::var("RS3_ACCESSORY").is_ok() {
            log("dock", format!("policy now {}", set_dock_icon(false)));
        }
        Self { _tray: tray.ok(), _menu: menu, _dock_menu: dock_menu, _hotkeys: hotkeys, visible: true, dock_visible: true }
    }
}

fn policy_name() -> &'static str {
    #[cfg(target_os = "macos")]
    return mac::policy_name();
    #[cfg(not(target_os = "macos"))]
    "n/a"
}

fn set_dock_icon(visible: bool) -> &'static str {
    #[cfg(target_os = "macos")]
    return mac::set_dock_icon(visible);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = visible;
        "n/a"
    }
}

impl eframe::App for App {
    // `logic` still runs while the window is hidden, so tray and hotkeys keep working without a visible window.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let actions: Vec<Action> = std::mem::take(&mut *shared().actions.lock().unwrap());
        for a in actions {
            match a {
                Action::ToggleWindow => self.visible = !self.visible,
                Action::ShowWindow => self.visible = true,
                Action::ToggleDock => {
                    self.dock_visible = !self.dock_visible;
                    log("dock", format!("policy now {}", set_dock_icon(self.dock_visible)));
                }
                Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
            if a == Action::ShowWindow || a == Action::ToggleWindow {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(self.visible));
                if self.visible {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                log("window", format!("visible={}", self.visible));
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("RS3 shell/OS spike");
            if ui.button("Toggle Dock icon").clicked() {
                push_action(Action::ToggleDock);
            }
            if ui.button("Hide window").clicked() {
                self.visible = false;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                for line in shared().log.lock().unwrap().iter() {
                    ui.monospace(line);
                }
            });
        });
    }
}

fn main() -> eframe::Result {
    let shared = Arc::new(Shared {
        start: Instant::now(),
        ctx: OnceLock::new(),
        log: Mutex::new(Vec::new()),
        actions: Mutex::new(Vec::new()),
        hotkey_names: Mutex::new(HashMap::new()),
        menu_actions: Mutex::new(HashMap::new()),
    });
    let _ = SHARED.set(shared);

    // Single instance: a running instance receives argv and this process exits; RS3_NO_SINGLE skips it for tests.
    if std::env::var("RS3_NO_SINGLE").is_err() {
        if forward_to_running() {
            println!("forwarded argv to the running instance, exiting");
            return Ok(());
        }
        if let Err(e) = spawn_listener() {
            log("single-instance", format!("ERR cannot listen: {e}"));
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([620.0, 360.0]).with_position([80.0, 80.0]),
        ..Default::default()
    };
    eframe::run_native("rs3-shell-os", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
