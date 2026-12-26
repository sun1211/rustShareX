//! `Tray`: the state of the icon (tooltip, menu, visibility, sink) lives in [`NativeTray`], which is `Send + Sync` and
//! needs no display. [`TrayHost`] turns that state into the real `tray-icon` object; it must be created and used on
//! the main thread of the shell (a macOS / Windows rule of the OS toolkits). Original: `NotifyIcon`.

use crate::error::{PlatformError, PlatformResult};
use crate::tray::{Tray, TrayEvent, TrayMenuItem, TraySink};
use std::sync::{Arc, Mutex, MutexGuard};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, Submenu};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// The icon pixels: straight RGBA, width, height.
type IconPixels = (Vec<u8>, u32, u32);

#[derive(Default)]
struct Model {
    visible: bool,
    tooltip: String,
    icon: Option<IconPixels>,
    menu: Vec<TrayMenuItem>,
    sink: Option<Arc<dyn Fn(TrayEvent) + Send + Sync>>,
    // The menu was asked for and the host has not popped it up yet
    menu_requested: bool,
}

/// The tray state shared between the app and the host.
#[derive(Clone, Default)]
pub struct NativeTray {
    model: Arc<Mutex<Model>>,
}

fn lock(model: &Mutex<Model>) -> MutexGuard<'_, Model> {
    // Plain data; a poisoned lock is still usable
    model.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Every row id of the menu tree, depth first (rows with children are not clickable and are left out).
pub fn clickable_ids(items: &[TrayMenuItem]) -> Vec<String> {
    let mut ids = Vec::new();
    // Walk the rows in order, descending into submenus
    for item in items {
        // A submenu row only opens its children
        if item.children.is_empty() {
            ids.push(item.id.clone());
        } else {
            ids.extend(clickable_ids(&item.children));
        }
    }
    ids
}

impl NativeTray {
    /// An empty, hidden tray.
    pub fn new() -> Self {
        Self::default()
    }

    /// The tooltip set last.
    pub fn tooltip(&self) -> String {
        lock(&self.model).tooltip.clone()
    }

    /// The menu set last.
    pub fn menu(&self) -> Vec<TrayMenuItem> {
        lock(&self.model).menu.clone()
    }

    /// Whether the icon should show.
    pub fn visible(&self) -> bool {
        lock(&self.model).visible
    }

    /// Replaces the icon pixels (straight RGBA, `width` x `height`); [`TrayHost::sync`] puts them on the real icon.
    pub fn set_icon(&self, rgba: Vec<u8>, width: u32, height: u32) {
        lock(&self.model).icon = Some((rgba, width, height));
    }

    /// The icon pixels set last, when any.
    pub fn icon(&self) -> Option<(Vec<u8>, u32, u32)> {
        lock(&self.model).icon.clone()
    }

    /// Takes the request to pop the menu up (true once per ask, however many asks came before); the host calls it on the
    /// UI thread, which is the only thread that may touch the OS icon.
    pub fn take_menu_request(&self) -> bool {
        std::mem::take(&mut lock(&self.model).menu_requested)
    }

    /// Posts an event to the sink (the host calls this from the OS callbacks).
    pub fn emit(&self, event: TrayEvent) {
        // Outside the lock so the sink may call back into the tray
        let sink = lock(&self.model).sink.clone();
        // With no sink the event is dropped
        if let Some(sink) = sink {
            sink(event);
        }
    }
}

impl Tray for NativeTray {
    fn set_visible(&self, visible: bool) -> PlatformResult<()> {
        lock(&self.model).visible = visible;
        Ok(())
    }

    fn set_tooltip(&self, text: &str) -> PlatformResult<()> {
        lock(&self.model).tooltip = text.to_owned();
        Ok(())
    }

    fn set_menu(&self, items: Vec<TrayMenuItem>) -> PlatformResult<()> {
        // Ids come back in events, so they must be unique and not empty
        let ids = clickable_ids(&items);
        // An empty id cannot name a row in an event
        if ids.iter().any(String::is_empty) {
            // The old menu stays
            return Err(PlatformError::Invalid("empty menu id".to_owned()));
        }
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        // A duplicate id could not be told apart in `MenuItem` events
        if sorted.len() != ids.len() {
            return Err(PlatformError::Invalid("duplicate menu id".to_owned()));
        }
        lock(&self.model).menu = items;
        Ok(())
    }

    fn set_sink(&self, sink: TraySink) -> PlatformResult<()> {
        lock(&self.model).sink = Some(Arc::from(sink));
        Ok(())
    }

    fn show_menu(&self) -> PlatformResult<()> {
        // Only the request is stored: the OS icon lives on the UI thread, whose host pops the menu up
        lock(&self.model).menu_requested = true;
        Ok(())
    }
}

/// The real icon (main thread only).
pub struct TrayHost {
    state: NativeTray,
    icon: TrayIcon,
}

/// One menu row (and its children) as `muda` items.
fn build_items(menu: &dyn BuildTarget, items: &[TrayMenuItem]) -> PlatformResult<()> {
    // One muda item per row, submenus recursively
    for item in items {
        // Rows with children are submenus
        if item.children.is_empty() {
            let row = MenuItem::with_id(item.id.as_str(), &item.label, item.enabled, None);
            menu.add(&row)?;
        } else {
            let sub = Submenu::new(&item.label, item.enabled);
            build_items(&sub, &item.children)?;
            menu.add(&sub)?;
        }
    }
    Ok(())
}

/// Where rows are appended (a menu or a submenu).
trait BuildTarget {
    fn add(&self, item: &dyn tray_icon::menu::IsMenuItem) -> PlatformResult<()>;
}

impl BuildTarget for Menu {
    fn add(&self, item: &dyn tray_icon::menu::IsMenuItem) -> PlatformResult<()> {
        self.append(item)
            .map_err(|e| PlatformError::Io(format!("tray menu: {e}")))
    }
}

impl BuildTarget for Submenu {
    fn add(&self, item: &dyn tray_icon::menu::IsMenuItem) -> PlatformResult<()> {
        self.append(item)
            .map_err(|e| PlatformError::Io(format!("tray menu: {e}")))
    }
}

/// Sends every chosen menu row of the process, in the tray menu, the menu bar or the Dock menu, to the sink of `state` as
/// `TrayEvent::MenuItem(id)`. The OS has one menu-event handler per process, so this is the only place that sets it;
/// [`TrayHost::new`] calls it, and the app calls it too when it has no icon but has the menu bar.
pub fn route_menu_events(state: &NativeTray) {
    let rows = state.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        rows.emit(TrayEvent::MenuItem(event.id.0));
    })));
}

impl TrayHost {
    /// Creates the icon from the state and an RGBA image, and routes OS events to the state's sink.
    pub fn new(state: &NativeTray, rgba: Vec<u8>, width: u32, height: u32) -> PlatformResult<Self> {
        let icon = tray_icon::Icon::from_rgba(rgba, width, height)
            .map_err(|e| PlatformError::Invalid(format!("tray icon: {e}")))?;
        let menu = Menu::new();
        build_items(&menu, &state.menu())?;
        let builder = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip(state.tooltip())
            .with_menu(Box::new(menu));
        // Windows: the left button runs the app's click action, so the menu stays on the right button
        #[cfg(windows)]
        let builder = builder.with_menu_on_left_click(false);
        let tray = builder
            .build()
            .map_err(|e| PlatformError::Io(format!("tray icon: {e}")))?;
        tray.set_visible(state.visible())
            .map_err(|e| PlatformError::Io(format!("tray icon: {e}")))?;
        let clicks = state.clone();
        #[allow(clippy::wildcard_enum_match_arm)]
        // Only clicks are part of the trait; hover and move events are dropped
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| match event {
            // A click is reported once, when the button is released: left and middle are the two actions the app binds
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } => clicks.emit(TrayEvent::Click),
            TrayIconEvent::Click {
                button: MouseButton::Middle,
                button_state: MouseButtonState::Up,
                ..
            } => clicks.emit(TrayEvent::MiddleClick),
            TrayIconEvent::DoubleClick { .. } => clicks.emit(TrayEvent::DoubleClick),
            _ => {}
        }));
        route_menu_events(state);
        Ok(Self {
            state: state.clone(),
            icon: tray,
        })
    }

    /// Pops the menu up at the cursor when the app asked for it since the last call; true when it did. On macOS this runs
    /// the menu's own event loop until the menu closes, as a click on the icon does.
    pub fn show_requested_menu(&self) -> bool {
        // Nothing asked: nothing to show
        if !self.state.take_menu_request() {
            return false;
        }
        self.icon.show_menu();
        true
    }

    /// Pushes the current state (icon, tooltip, menu, visibility) to the real icon.
    pub fn sync(&self) -> PlatformResult<()> {
        let io = |e: &dyn std::fmt::Display| PlatformError::Io(format!("tray icon: {e}"));
        // The icon pixels, when the app set new ones (the white variant, the progress ring)
        if let Some((rgba, width, height)) = self.state.icon() {
            let icon = tray_icon::Icon::from_rgba(rgba, width, height)
                .map_err(|e| PlatformError::Invalid(format!("tray icon: {e}")))?;
            self.icon.set_icon(Some(icon)).map_err(|e| io(&e))?;
        }
        // The tooltip first, then the menu is rebuilt from the model (muda menus are not edited in place)
        self.icon
            .set_tooltip(Some(self.state.tooltip()))
            .map_err(|e| io(&e))?;
        let menu = Menu::new();
        build_items(&menu, &self.state.menu())?;
        self.icon.set_menu(Some(Box::new(menu)));
        self.icon.set_visible(self.state.visible()).map_err(|e| io(&e))
    }
}
