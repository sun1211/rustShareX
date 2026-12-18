//! The editor window's state and input model, free of egui: canvas events in, core calls and a viewport out.
//!
//! Ported from `$TS packages/ui-dom/src/editor/canvas/editor-canvas.tsx` (pointer, wheel, pan, keys, fit on open).

use crate::annotation_clipboard::AnnotationClipboard;
use crate::canvas::{ClickPress, LastPress, PanelThrottle, next_click_count, view_shortcut};
use crate::composite::{Composite, SyncOutcome};
use crate::keys::{KeyEvent, editor_key_name, editor_modifiers};
use crate::option_bar::Chrome;
use crate::session::DocumentSession;
use crate::viewport::{
    Pt, Size, Viewport, actual_size, centered, clamp_zoom, fit_viewport, pan_by, screen_to_image,
    wheel_factor, zoom_at,
};
use sx_annotations::{RenderContext, TypefaceResolver};
use sx_editor_core::{
    EditorCore, EditorEvent, ImageEditorOptions, PointerButton, PointerInput, create_toolbar_from_options,
};
use sx_hotkeys_model::{HotkeyModifiers, hotkey_matches};
use sx_raster::RgbaImage;

/// Margin kept around a fitted picture, in logical pixels.
const FIT_MARGIN: f64 = 16.0;

/// Modifier keys at the moment of an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    /// Shift.
    pub shift: bool,
    /// Control.
    pub ctrl: bool,
    /// Alt.
    pub alt: bool,
    /// Command (macOS) or Windows key.
    pub meta: bool,
}

/// One input event of the canvas; positions are in logical pixels from the canvas's top-left corner, `time` in ms, and
/// `detail` is the click count the system reported (0 when it does not count).
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)] // the field names (pos, button, mods, ...) say it all
pub enum CanvasEvent {
    /// A button went down.
    Press {
        pos: Pt,
        button: PointerButton,
        time: f64,
        detail: u32,
        mods: Mods,
    },
    /// The pointer moved.
    Move { pos: Pt, mods: Mods },
    /// A button went up.
    Release {
        pos: Pt,
        button: PointerButton,
        mods: Mods,
    },
    /// The wheel turned (or the trackpad pinched).
    Wheel { pos: Pt, delta_y: f64, pinch: bool },
    /// A key went down.
    KeyDown { code: String, mods: Mods },
    /// A key went up.
    KeyUp { code: String },
}

/// A pan in progress: where the pointer and the viewport were when it began.
#[derive(Clone, Copy, Debug)]
struct PanDrag {
    from: Pt,
    start: Viewport,
}

/// An automatic layout of the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AutoLayout {
    /// The whole picture in view, never enlarged.
    Fit,
    /// One pixel per pixel, centred.
    Actual,
}

/// The layout a view shortcut leaves: *Ctrl+Alt+0* fits, *Ctrl+0* and *Ctrl+1* show 100 %, the zoom keys are manual.
fn get_shortcut_layout(code: &str, alt: bool) -> Option<AutoLayout> {
    // The same keys as `view_shortcut`
    match code {
        "Digit0" if alt => Some(AutoLayout::Fit),
        "Digit0" | "Digit1" => Some(AutoLayout::Actual),
        _ => None,
    }
}

/// Everything one editor window holds.
pub struct EditorState {
    /// The editing engine.
    pub core: EditorCore,
    /// Cut, copy and paste of annotations.
    pub clipboard: AnnotationClipboard,
    /// Screen, dirty flag and the exit confirmation.
    pub session: DocumentSession,
    /// The picture with its annotations drawn in.
    pub composite: Composite,
    /// Events the core raised that the host windows (text box, pickers) answer.
    pub host_events: Vec<EditorEvent>,
    /// Colour panels and pickers that are open (not part of the document).
    pub chrome: Chrome,
    /// The toolbars are hidden (Ctrl+H or the context menu).
    pub toolbars_hidden: bool,
    /// A picture opens fitted to the view; off, at 100% centred. The window sets it from `ZoomToFitOnOpen` (`$TS`'s canvas
    /// prop defaults to on).
    pub zoom_to_fit_on_open: bool,
    /// The automatic layout the view follows on a resize; none once the user zoomed or panned by hand.
    auto_layout: Option<AutoLayout>,
    viewport: Viewport,
    view: Size,
    mac: bool,
    pixel_ratio: f64,
    space: bool,
    pan: Option<PanDrag>,
    last_press: Option<LastPress>,
    throttle: PanelThrottle,
    menu: Option<Pt>,
    has_picture: bool,
}

impl EditorState {
    /// An editor with no picture yet.
    #[must_use]
    pub fn new(mac: bool, pixel_ratio: f64, task_mode: bool) -> Self {
        Self::with_options(mac, pixel_ratio, task_mode, ImageEditorOptions::default())
    }

    /// An editor with no picture yet that starts from the given saved options.
    #[must_use]
    pub fn with_options(mac: bool, pixel_ratio: f64, task_mode: bool, options: ImageEditorOptions) -> Self {
        // The saved toolbar is applied when the editor opens (nothing saved: the default toolbar)
        let toolbar = create_toolbar_from_options(Some(&options.toolbar_items));
        let mut core = EditorCore::new(options);
        core.set_toolbar(toolbar);
        // The Cursor annotation draws the bundled vector glyphs
        core.set_cursor_image(Some(Box::new(|kind| {
            crate::cursor_glyphs::render_cursor_image(kind, 32)
        })));
        // Toolbar hotkeys are matched with the shared hotkey rules (same key, exactly the same modifiers)
        core.set_hotkey_matcher(Box::new(|hotkey, key, m| {
            let held = HotkeyModifiers {
                ctrl: m.ctrl,
                shift: m.shift,
                alt: m.alt,
                meta: m.meta,
            };
            hotkey_matches(Some(hotkey), key, &held)
        }));
        Self {
            core,
            clipboard: AnnotationClipboard::default(),
            session: DocumentSession::new(task_mode),
            composite: Composite::default(),
            host_events: Vec::new(),
            chrome: Chrome::default(),
            toolbars_hidden: false,
            zoom_to_fit_on_open: true,
            auto_layout: None,
            viewport: Viewport {
                zoom: 1.0,
                offset_x: 0.0,
                offset_y: 0.0,
            },
            view: Size {
                width: 0.0,
                height: 0.0,
            },
            mac,
            pixel_ratio,
            space: false,
            pan: None,
            last_press: None,
            throttle: PanelThrottle::default(),
            menu: None,
            has_picture: false,
        }
    }

    /// The zoom and pan.
    #[must_use]
    pub const fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// The canvas size the viewport was computed for.
    #[must_use]
    pub const fn view_size(&self) -> Size {
        self.view
    }

    /// Where the context menu is open, if it is.
    #[must_use]
    pub const fn menu_at(&self) -> Option<Pt> {
        self.menu
    }

    /// Closes the context menu.
    pub const fn close_menu(&mut self) {
        self.menu = None;
    }

    /// A picture is loaded.
    #[must_use]
    pub const fn has_picture(&self) -> bool {
        self.has_picture
    }

    /// There are unsaved changes.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.session.is_dirty(&self.core)
    }

    /// The size of the picture in image pixels.
    fn image_size(&self) -> Size {
        let (width, height) = self.core.canvas_size();
        Size {
            width: f64::from(width),
            height: f64::from(height),
        }
    }

    /// Loads a picture: a clean document, fitted to the view.
    pub fn load_picture(&mut self, image: RgbaImage) {
        self.core.load_image(image);
        // The composite keys its cache on the picture, so a new one starts fresh
        self.composite.reset();
        self.core.take_events();
        self.session.picture_loaded();
        self.has_picture = true;
        self.menu = None;
        self.show_opened();
    }

    /// The canvas got a new size; a view that had none yet fits the picture, any other is laid out again.
    pub fn resize(&mut self, view: Size) {
        let first = self.view.width <= 0.0 || self.view.height <= 0.0;
        let changed = view != self.view;
        let previous = self.view;
        self.view = view;
        // The first real size fits the picture; later resizes lay the view out again
        if first && self.has_picture {
            self.show_opened();
        } else if changed && self.has_picture {
            self.relayout(previous);
        }
    }

    /// The view is laid out again for the new size, so the picture stays in the middle (`$TS` `autoLayout`).
    fn relayout(&mut self, previous: Size) {
        match self.auto_layout {
            Some(AutoLayout::Fit) => self.fit(),
            Some(AutoLayout::Actual) => self.actual(),
            // A view the user zoomed or panned keeps its zoom and its distance from the middle of the canvas, so a picture
            // that was in the middle stays there when the window is maximized or restored (flow X18; `$TS` leaves the offset)
            None => {
                self.viewport = pan_by(
                    self.viewport,
                    (self.view.width - previous.width) / 2.0,
                    (self.view.height - previous.height) / 2.0,
                );
            }
        }
    }

    /// How a picture shows when it opens: fitted, or at 100% centred, as `ZoomToFitOnOpen` says (`$TS` `editor-canvas.tsx`).
    fn show_opened(&mut self) {
        // On: the whole picture is in view; off: one pixel per pixel
        if self.zoom_to_fit_on_open {
            self.fit();
        } else {
            self.actual();
        }
    }

    /// Zoom to fit, never enlarging past 100%.
    pub fn fit(&mut self) {
        self.auto_layout = Some(AutoLayout::Fit);
        self.viewport = fit_viewport(self.view, self.image_size(), FIT_MARGIN, false, self.pixel_ratio);
    }

    /// 100%, centered.
    pub fn actual(&mut self) {
        self.auto_layout = Some(AutoLayout::Actual);
        self.viewport = actual_size(self.view, self.image_size(), self.pixel_ratio);
    }

    /// Zooms to `zoom` with the picture in the middle of the canvas: a percent chosen in the zoom list (flow X18; `$TS`
    /// zooms around the middle of the canvas, which leaves a panned picture aside).
    pub fn zoom_to(&mut self, zoom: f64) {
        self.auto_layout = None;
        self.viewport = centered(self.view, self.image_size(), clamp_zoom(zoom));
    }

    /// Zooms around the center of the canvas.
    pub fn zoom_by(&mut self, factor: f64) {
        let center = Pt {
            x: self.view.width / 2.0,
            y: self.view.height / 2.0,
        };
        self.auto_layout = None;
        self.viewport = zoom_at(self.viewport, center, factor);
    }

    /// Brings the composite up to date with the core; says what changed on screen.
    pub fn sync(&mut self) -> SyncOutcome {
        self.composite.sync(
            &self.core,
            &RenderContext {
                typefaces: Some(&SystemFaces),
                ..RenderContext::default()
            },
        )
    }

    /// Handles one input event at `now` ms; returns whether the editor used it.
    pub fn handle(&mut self, event: &CanvasEvent, now: f64) -> bool {
        // Without a picture there is nothing to draw on or zoom
        if !self.has_picture {
            return false;
        }
        // One handler per kind of event
        let used = match event {
            CanvasEvent::Press {
                pos,
                button,
                time,
                detail,
                mods,
            } => self.press(*pos, *button, *time, *detail, *mods),
            CanvasEvent::Move { pos, mods } => self.moved(*pos, *mods),
            CanvasEvent::Release { pos, button, mods } => self.released(*pos, *button, *mods),
            CanvasEvent::Wheel { pos, delta_y, pinch } => self.wheel(*pos, *delta_y, *pinch),
            CanvasEvent::KeyDown { code, mods } => self.key_down(code, *mods),
            CanvasEvent::KeyUp { code } => self.key_up(code),
        };
        self.drain_core_events(now);
        used
    }

    /// The pointer input in image coordinates.
    fn input(&self, pos: Pt, button: PointerButton, mods: Mods, click_count: u32) -> PointerInput {
        let image = screen_to_image(self.viewport, pos);
        PointerInput {
            point: sx_annotations::pt(image.x, image.y),
            button,
            shift: mods.shift,
            ctrl: mods.ctrl || mods.meta && self.mac,
            alt: mods.alt,
            click_count,
        }
    }

    /// A press: pans (Space or the middle button) or goes to the core with its click count.
    fn press(&mut self, pos: Pt, button: PointerButton, time: f64, detail: u32, mods: Mods) -> bool {
        self.menu = None;
        // Space-drag and the middle button move the picture instead of drawing
        if self.space || button == PointerButton::Middle {
            self.auto_layout = None;
            self.pan = Some(PanDrag {
                from: pos,
                start: self.viewport,
            });
            // The press started a pan
            return true;
        }
        let count = next_click_count(
            self.last_press,
            ClickPress {
                time,
                x: pos.x,
                y: pos.y,
                detail,
            },
        );
        self.last_press = Some(LastPress {
            time,
            x: pos.x,
            y: pos.y,
            count,
        });
        let input = self.input(pos, button, mods, count);
        self.core.pointer_down(&input);
        true
    }

    /// A move: continues a pan or goes to the core.
    fn moved(&mut self, pos: Pt, mods: Mods) -> bool {
        // A pan shifts the viewport by how far the pointer travelled since it began
        if let Some(drag) = self.pan {
            self.viewport = pan_by(drag.start, pos.x - drag.from.x, pos.y - drag.from.y);
            return true;
        }
        let input = self.input(pos, PointerButton::Left, mods, 1);
        self.core.pointer_move(&input);
        true
    }

    /// A release: ends a pan or goes to the core.
    fn released(&mut self, pos: Pt, button: PointerButton, mods: Mods) -> bool {
        // Ending a pan draws nothing
        if self.pan.take().is_some() {
            return true;
        }
        let input = self.input(pos, button, mods, 1);
        self.core.pointer_up(&input);
        true
    }

    /// The wheel: zooms around the pointer.
    fn wheel(&mut self, pos: Pt, delta_y: f64, pinch: bool) -> bool {
        self.auto_layout = None;
        self.viewport = zoom_at(self.viewport, pos, wheel_factor(delta_y, pinch));
        true
    }

    /// A key: Space arms panning, Ctrl+digit/plus/minus are view commands, the rest goes to the core.
    fn key_down(&mut self, code: &str, mods: Mods) -> bool {
        // Space arms panning
        if code == "Space" {
            self.space = true;
            return true;
        }
        let command = mods.ctrl || (self.mac && mods.meta);
        let center = Pt {
            x: self.view.width / 2.0,
            y: self.view.height / 2.0,
        };
        // View commands first; they never reach the editor
        let shortcut = command
            .then(|| {
                view_shortcut(
                    code,
                    mods.alt,
                    self.viewport,
                    self.view,
                    self.image_size(),
                    center,
                    self.pixel_ratio,
                )
            })
            .flatten();
        // A view shortcut handled it
        if let Some(next) = shortcut {
            self.auto_layout = get_shortcut_layout(code, mods.alt);
            self.viewport = next;
            // Never reaches the editor
            return true;
        }
        let event = KeyEvent {
            code,
            ctrl: mods.ctrl,
            shift: mods.shift,
            alt: mods.alt,
            meta: mods.meta,
        };
        // Keys the editor never handles are left to the host
        editor_key_name(code, self.mac)
            .is_some_and(|name| self.core.key_down(&name, editor_modifiers(&event, self.mac)))
    }

    /// A key up: releases the pan key.
    fn key_up(&mut self, code: &str) -> bool {
        // Releasing Space ends panning
        if code == "Space" {
            self.space = false;
            return true;
        }
        false
    }

    /// Takes what the core raised: the context menu and dirty state are ours, the rest is for the host windows.
    #[allow(clippy::wildcard_enum_match_arm)] // every other event is the host's
    pub(crate) fn drain_core_events(&mut self, now: f64) {
        let _ = now;
        // Each core event is ours or the host windows'
        for event in self.core.take_events() {
            // The context menu and dirty state are ours, the rest is for the host
            match event {
                EditorEvent::ContextMenuRequested { point, .. } => {
                    self.menu = Some(self.last_screen_point(point.x, point.y))
                }
                EditorEvent::HistoryChanged => self.session.on_changed(),
                EditorEvent::Invalidate | EditorEvent::SelectionChanged(_) => {}
                other => self.host_events.push(other),
            }
        }
    }

    /// The screen position of an image point.
    fn last_screen_point(&self, x: f64, y: f64) -> Pt {
        crate::viewport::image_to_screen(self.viewport, Pt { x, y })
    }

    /// Whether the side panels follow the drag now (at most once per delay; a release always).
    pub fn panels_due(&mut self, now: f64, released: bool) -> bool {
        self.throttle.should_update(now, released)
    }
}

/// Finds the installed face of a text annotation's family (text is skipped by the renderer without one).
struct SystemFaces;

impl TypefaceResolver for SystemFaces {
    fn resolve(&self, family: &str, bold: bool, italic: bool) -> Option<sx_raster::Typeface> {
        sx_raster::Typeface::from_system(family, bold, italic)
    }
}
