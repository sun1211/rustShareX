//! The OS shell of the real app, reduced to what the spike needs: a tray icon with "Open window" and "Quit", and one
//! global hotkey that opens the window. Must be created on the main thread, inside a running macOS event loop.

use std::sync::Arc;

use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::scenario::Host;

/// Everything that must stay alive for the tray and the hotkey to keep working.
pub struct Shell {
    _tray: TrayIcon,
    _menu: Menu,
    _items: [MenuItem; 2],
    _hotkeys: GlobalHotKeyManager,
    /// Whether the hotkey was accepted by the OS (a note for the report).
    pub hotkey_registered: bool,
}

/// A 32×32 icon: a filled disc, so the status bar shows something.
fn icon() -> Result<Icon, String> {
    let mut rgba = Vec::with_capacity(32 * 32 * 4);
    // Row by row over the 32×32 square
    for y in 0..32i32 {
        // One pixel per column
        for x in 0..32i32 {
            let inside = (x - 16) * (x - 16) + (y - 16) * (y - 16) <= 14 * 14;
            // Opaque blue inside the disc, transparent outside
            rgba.extend_from_slice(if inside {
                &[30, 120, 230, 255]
            } else {
                &[0, 0, 0, 0]
            });
        }
    }
    Icon::from_rgba(rgba, 32, 32).map_err(|error| error.to_string())
}

/// Installs the tray icon and the hotkey; their events call `host.up()` or exit the process.
pub fn install(host: Arc<dyn Host>) -> Result<Shell, String> {
    let menu = Menu::new();
    let open = MenuItem::new("Open window", true, None);
    let quit = MenuItem::new("Quit", true, None);
    menu.append(&open).map_err(|error| error.to_string())?;
    menu.append(&quit).map_err(|error| error.to_string())?;
    let (open_id, quit_id) = (open.id().clone(), quit.id().clone());
    let for_menu = Arc::clone(&host);
    // muda wants the handler as an `Arc`, as the app's own tray code passes it
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        // "Open window" brings the UI up, "Quit" ends the process
        if event.id == open_id {
            for_menu.up();
        } else if event.id == quit_id {
            std::process::exit(0);
        }
    })));
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu.clone()))
        .with_tooltip("G0 spike")
        .with_icon(icon()?)
        .build()
        .map_err(|error| error.to_string())?;

    // Control+Option+Shift+Command+F13: nothing else uses it
    let manager = GlobalHotKeyManager::new().map_err(|error| error.to_string())?;
    let hotkey = HotKey::new(
        Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT | Modifiers::META),
        Code::F13,
    );
    let hotkey_registered = manager.register(hotkey).is_ok();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        // Only the press opens the window, not the release
        if event.state == HotKeyState::Pressed {
            host.up();
        }
    }));
    Ok(Shell {
        _tray: tray,
        _menu: menu,
        _items: [open, quit],
        _hotkeys: manager,
        hotkey_registered,
    })
}
