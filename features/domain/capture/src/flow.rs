//! The capture flow: the common steps around every kind, then the kind itself.
//!
//! Original: `CaptureBase.Capture` / `CaptureInternalAsync` and the `CaptureHelpers` kinds (flow 05 §1, §3–§5).
//! Ported from: `$TS packages/core/src/services/capture-service.ts`. It is synchronous: it runs on a job thread and
//! blocks on the platform calls, so the kernel never waits for a screen grab (architect §7.1).

use crate::model::{CaptureKind, CaptureOptions, CapturedShot, Metadata, Outcome};
use crate::overlay::layout::OverlaySpec;
use crate::pixels::{crop, stitch};
use crate::ports::{CaptureAdapters, Message, SelectMode, SelectRequest, Selection};
use crate::settings::CaptureSettings;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use sx_capture_math::region_actions::clamp_to_virtual_screen;
use sx_contracts::cancel::Cancel;
use sx_contracts::flags::AfterCaptureTasks;
use sx_contracts::image::RgbaImage;
use sx_geometry::{Physical, Point, Rect};
use sx_platform::bundle::Platform;
use sx_platform::capture::{
    CaptureSupport, CapturedFrame, CursorSource, DisplayCaptureRequest, ScreenCapturer, WindowCaptureRequest,
};
use sx_platform::displays::{DisplayInfo, Displays};
use sx_platform::error::{PlatformError, PlatformResult};
use sx_platform::sound::{Sound, SoundPlayer};
use sx_platform::windows::{WindowInfo, WindowInspector};

/// Wait after hiding windows or icons, or restoring a minimised window (original: 250 ms).
pub const HIDE_SETTLE_MS: u64 = 250;
/// Wait after a live overlay is gone: only a transparent dim window leaves (shorter than for a hidden app window).
pub const LIVE_OVERLAY_SETTLE_MS: u64 = 100;
/// Wait after activating a background window.
pub const ACTIVATE_SETTLE_MS: u64 = 100;

/// Translation key of a failed capture.
pub const ERROR_CAPTURE: &str = "error.capture";
/// Translation key of a capture the OS refused (permission).
pub const ERROR_PERMISSION: &str = "error.capture.permission";

/// A kind's result before the common tail adjusts the flags.
struct Executed {
    image: RgbaImage,
    bounds: Rect<Physical>,
    metadata: Metadata,
    allow_annotation: bool,
}

/// The capture service: platform pieces, shell pieces and the in-memory last region.
pub struct CaptureFlow {
    capturer: Arc<dyn ScreenCapturer>,
    displays: Arc<dyn Displays>,
    windows: Arc<dyn WindowInspector>,
    cursor: Arc<dyn CursorSource>,
    sound: Arc<dyn SoundPlayer>,
    adapters: CaptureAdapters,
    last: Mutex<Option<Rect<Physical>>>,
}

/// Locks, treating a poisoned lock as usable (the data is a plain value).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// True when two rectangles share at least one pixel.
fn intersects(a: &Rect<Physical>, b: &Rect<Physical>) -> bool {
    !a.intersect(b).is_empty()
}

/// True when `inner` lies completely inside `outer`.
fn contains_rect(outer: &Rect<Physical>, inner: &Rect<Physical>) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.right() <= outer.right()
        && inner.bottom() <= outer.bottom()
}

/// The smallest rectangle covering all of `rects`; `None` for none.
fn union_of(rects: impl Iterator<Item = Rect<Physical>>) -> Option<Rect<Physical>> {
    rects.reduce(|a, b| a.union(&b))
}

/// An `Invalid` platform error with a fixed text (never user content).
fn invalid(what: &str) -> PlatformError {
    PlatformError::Invalid(what.to_owned())
}

impl CaptureFlow {
    /// A flow over the platform's capturer, displays, windows, cursor and sound.
    pub fn new(platform: &Platform, adapters: CaptureAdapters) -> Self {
        Self::with_parts(
            Arc::clone(&platform.capturer),
            Arc::clone(&platform.displays),
            Arc::clone(&platform.windows),
            Arc::clone(&platform.cursor),
            Arc::clone(&platform.sound),
            adapters,
        )
    }

    /// A flow over explicit parts (tests wrap the fakes to record calls).
    pub fn with_parts(
        capturer: Arc<dyn ScreenCapturer>,
        displays: Arc<dyn Displays>,
        windows: Arc<dyn WindowInspector>,
        cursor: Arc<dyn CursorSource>,
        sound: Arc<dyn SoundPlayer>,
        adapters: CaptureAdapters,
    ) -> Self {
        Self {
            capturer,
            displays,
            windows,
            cursor,
            sound,
            adapters,
            last: Mutex::new(None),
        }
    }

    /// The window with `id`, when it is listed (a picked window may have closed meanwhile).
    pub fn find_window(&self, id: &str) -> Option<WindowInfo> {
        self.windows
            .list_windows(true)
            .ok()
            .and_then(|all| all.into_iter().find(|w| w.id == id))
    }

    /// The rectangle of the last region capture (kept in memory only).
    pub fn last_region(&self) -> Option<Rect<Physical>> {
        *lock(&self.last)
    }

    /// Captures `kind`; the whole flow of flow 05 §1: toast, delay, hiding, the kind, restoring, sound, flags.
    pub fn capture(
        &self,
        kind: CaptureKind,
        s: &CaptureSettings,
        options: &CaptureOptions,
        cancel: &dyn Cancel,
    ) -> Outcome {
        let a = &self.adapters;
        // 1. Close a toast that would end up in the picture.
        if s.toast_auto_hide {
            a.shell.close_toast();
        }
        // 2. The screenshot delay in seconds (may be fractional); no delay captures right away.
        if s.screenshot_delay > 0.0 {
            a.settle.sleep((s.screenshot_delay * 1000.0).round() as u64);
        }
        // 3. Hide the desktop icons and the main window when asked; the window being captured is never hidden.
        let icons_hidden = s.auto_hide_desktop_icons && self.hide_desktop_icons();
        let own = options.window.as_ref().is_some_and(|w| a.shell.is_own_window(w));
        // Only a capture started from the main window hides it, and never when the main window is the target.
        let restore = if options.auto_hide_form && !own {
            a.shell.hide_main_window()
        } else {
            None
        };
        // Something was hidden: let the screen redraw before grabbing it (one wait for both, as the original).
        if restore.is_some() || icons_hidden {
            a.settle.sleep(HIDE_SETTLE_MS);
        }
        // 4. Run the kind; a panic is an error too, so the finally steps below always run.
        let result = catch_unwind(AssertUnwindSafe(|| self.execute(kind, s, options, cancel)))
            .unwrap_or_else(|_| Err(invalid("capture panicked")));
        // Icons come back before the main window, whatever happened (original: the finally of CaptureInternalAsync).
        if let (true, Some(icons)) = (icons_hidden, &a.icons) {
            icons.set_visible(true);
        }
        // Bring the main window back whatever the capture did.
        if let Some(restore) = restore {
            restore();
        }
        // 5. Nothing captured (cancel, window not found, failure): no task.
        let executed = match result {
            Ok(Some(executed)) => executed,
            Ok(None) | Err(PlatformError::Cancelled) => return Outcome::default(),
            Err(error) => return self.failed(&error),
        };
        // A stop that arrived during the capture drops the picture.
        if cancel.is_cancelled() {
            return Outcome::default();
        }
        // The sound is optional; a missing sound never loses the capture.
        if s.play_sound {
            let _ = self.sound.play(&Sound::Builtin("capture".to_owned()));
        }
        Outcome {
            shot: Some(CapturedShot {
                kind,
                after_capture: adjusted_flags(s, kind, executed.allow_annotation),
                allow_annotation: executed.allow_annotation,
                image: executed.image,
                bounds: executed.bounds,
                metadata: executed.metadata,
            }),
            error: None,
            // The job that ran the flow attaches the run's settings
            task_settings: None,
        }
    }

    /// A region picked in the overlay as pixels, without an image task (pin to screen).
    pub fn region_shot(
        &self,
        s: &CaptureSettings,
        cancel: &dyn Cancel,
    ) -> Option<(RgbaImage, Rect<Physical>)> {
        let a = &self.adapters;
        // 1. The main window is hidden while the overlay freezes the screen, as for a normal region capture.
        let restore = a.shell.hide_main_window();
        // Something was hidden: let the screen redraw before grabbing it.
        if restore.is_some() {
            a.settle.sleep(HIDE_SETTLE_MS);
        }
        // 2. The same selection flow as the region kind; the window always comes back.
        let result = catch_unwind(AssertUnwindSafe(|| {
            self.displays
                .list()
                .and_then(|displays| self.execute_region(s, &displays, cancel))
        }));
        // Bring the main window back whatever the pick did.
        if let Some(restore) = restore {
            restore();
        }
        // A cancel or an error ends the pick without a pin.
        match result {
            Ok(Ok(Some(e))) => Some((e.image, e.bounds)),
            Ok(Ok(None) | Err(_)) | Err(_) => None,
        }
    }

    /// Turns a failure into an outcome; a missing permission also tells the user.
    fn failed(&self, error: &PlatformError) -> Outcome {
        // The message names what is missing and points at the Checklist, where the permission is granted.
        if let PlatformError::Permission(what) = error {
            self.adapters
                .shell
                .show_message(Message::PermissionNeeded(what.clone()));
            // The permission failure has its own translation key.
            return Outcome {
                shot: None,
                error: Some(ERROR_PERMISSION),
                // The job that ran the flow attaches the run's settings
                task_settings: None,
            };
        }
        self.tell(Message::CaptureFailed);
        Outcome {
            shot: None,
            error: Some(ERROR_CAPTURE),
            // The job that ran the flow attaches the run's settings
            task_settings: None,
        }
    }

    /// Tells the user something about the capture.
    pub fn tell(&self, message: Message) {
        self.adapters.shell.show_message(message);
    }

    /// Ends a capture that has nothing to capture, and says why.
    fn nothing(&self, why: Message) -> PlatformResult<Option<Executed>> {
        self.tell(why);
        Ok(None)
    }

    /// Hides the desktop icons; true when they were hidden here and must be shown again.
    fn hide_desktop_icons(&self) -> bool {
        // No desktop icon control on this OS: the option does nothing.
        let Some(icons) = &self.adapters.icons else {
            return false;
        };
        // A fullscreen app in front, or icons the user already hid: nothing to hide and nothing to restore.
        if self.windows.is_fullscreen_active().unwrap_or(false) || !icons.are_visible() {
            return false;
        }
        icons.set_visible(false);
        true
    }

    /// The cursor in physical virtual-screen pixels, when there is one.
    fn cursor_point(&self) -> Option<Point<Physical>> {
        self.cursor.snapshot().ok().flatten().map(|c| c.position)
    }

    /// Frames of the requested displays joined into one picture and the area it covers.
    fn grab(
        &self,
        ids: Option<Vec<String>>,
        cursor: bool,
        cancel: &dyn Cancel,
    ) -> PlatformResult<(RgbaImage, Rect<Physical>)> {
        let frames = self.capturer.capture_displays(
            &DisplayCaptureRequest {
                display_ids: ids,
                include_cursor: cursor,
                max_pixels: None,
            },
            cancel,
        )?;
        stitch(&frames).ok_or_else(|| invalid("nothing to stitch"))
    }

    /// `rect` cut out of a picture that starts at `bounds`; the kept area is the part on the picture.
    fn crop_shot(
        image: &RgbaImage,
        bounds: &Rect<Physical>,
        rect: Rect<Physical>,
    ) -> PlatformResult<(RgbaImage, Rect<Physical>)> {
        let cropped = crop(image, (bounds.x, bounds.y), rect)
            .ok_or_else(|| invalid("the selection is outside the captured image"))?;
        // The kept area lies on the picture.
        Ok((cropped, rect.intersect(bounds)))
    }

    /// `rect` cut from a fresh grab of just the displays it covers (a region on one screen never stitches the others).
    fn grab_rect(
        &self,
        displays: &[DisplayInfo],
        rect: Rect<Physical>,
        cursor: bool,
        cancel: &dyn Cancel,
    ) -> PlatformResult<(RgbaImage, Rect<Physical>)> {
        let ids: Vec<String> = displays
            .iter()
            .filter(|d| intersects(&d.bounds, &rect))
            .map(|d| d.id.clone())
            .collect();
        // No display under the rectangle: grab them all and let the crop report the miss.
        let (image, bounds) = self.grab((!ids.is_empty()).then_some(ids), cursor, cancel)?;
        Self::crop_shot(&image, &bounds, rect)
    }

    /// The foreground window counts as metadata when it lies inside `area`, ignoring explorer.
    fn foreground_in(&self, area: Rect<Physical>) -> Metadata {
        // A platform without window detection just has no metadata: the screenshot itself is never lost.
        let Ok(Some(window)) = self.windows.active_window() else {
            return Metadata::default();
        };
        // The shell itself, or a window sticking out of the captured area, is not what was captured.
        if window.process_name.to_lowercase().starts_with("explorer") || !contains_rect(&area, &window.bounds)
        {
            return Metadata::default();
        }
        metadata_of(&window)
    }

    /// The first top-level window (front to back) under the centre of `rect`.
    fn top_level_at(&self, rect: &Rect<Physical>) -> Option<WindowInfo> {
        let centre = Point::<Physical>::new(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
        // A platform without window detection lists none: the region is captured as drawn, without snapping.
        self.windows
            .list_windows(false)
            .unwrap_or_default()
            .into_iter()
            .find(|w| w.bounds.contains(centre))
    }

    /// The window under a selection: the one the user clicked, else the top-level window under its centre.
    fn lookup_window(&self, selection: &Selection) -> PlatformResult<Option<WindowInfo>> {
        match &selection.window_id {
            // A named window must be found; a failing list ends the capture.
            Some(id) => Ok(self.windows.list_windows(true)?.into_iter().find(|w| &w.id == id)),
            None => Ok(self.top_level_at(&selection.rect)),
        }
    }

    /// One window: restore or activate it first, then grab it.
    fn window_shot(
        &self,
        window: &WindowInfo,
        s: &CaptureSettings,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Executed> {
        // 1. Bring a minimised window back and activate a background one, with the original's settle times.
        if let Some(activator) = &self.adapters.activator {
            if window.is_minimized {
                activator.activate(window);
                self.adapters.settle.sleep(HIDE_SETTLE_MS);
            } else if !activator.is_foreground(window) {
                activator.activate(window);
                self.adapters.settle.sleep(ACTIVATE_SETTLE_MS);
            }
        }
        // 2. Transparent capture only when asked for, not for the client area, and when the platform can.
        let transparent = s.capture_transparent
            && !s.capture_client_area
            && self
                .capturer
                .supports()
                .iter()
                .any(|c| matches!(c, CaptureSupport::TransparentWindow));
        let frame = self.capturer.capture_window(
            &WindowCaptureRequest {
                window_id: window.id.clone(),
                include_cursor: s.show_cursor,
                transparent,
                client_area_only: s.capture_client_area,
            },
            cancel,
        )?;
        Ok(Executed {
            image: frame.image,
            bounds: frame.bounds,
            metadata: metadata_of(window),
            allow_annotation: true,
        })
    }

    /// One branch per kind; `None` means "nothing to do".
    fn execute(
        &self,
        kind: CaptureKind,
        s: &CaptureSettings,
        options: &CaptureOptions,
        cancel: &dyn Cancel,
    ) -> PlatformResult<Option<Executed>> {
        let displays = self.displays.list()?;
        // A finished display grab with the foreground window of `area` as its metadata.
        let whole = |(image, bounds): (RgbaImage, Rect<Physical>), area: Rect<Physical>| Executed {
            image,
            bounds,
            metadata: self.foreground_in(area),
            allow_annotation: true,
        };
        // Each kind chooses its pixels differently.
        match kind {
            CaptureKind::Fullscreen => {
                let shot = self.grab(None, s.show_cursor, cancel)?;
                let area = union_of(displays.iter().map(|d| d.work_area)).unwrap_or(shot.1);
                Ok(Some(whole(shot, area)))
            }
            CaptureKind::Monitor => {
                // The menu lists the monitors it just read; a stale index finds nothing.
                let Some(display) = options.monitor_index.and_then(|i| displays.get(i)) else {
                    return self.nothing(Message::TargetGone);
                };
                let shot = self.grab(Some(vec![display.id.clone()]), s.show_cursor, cancel)?;
                Ok(Some(whole(shot, display.bounds)))
            }
            CaptureKind::ActiveMonitor => {
                let point = self.cursor_point();
                // The display under the cursor, else the primary one (the cursor may sit in a gap).
                let display = displays
                    .iter()
                    .find(|d| point.is_some_and(|p| d.bounds.contains(p)))
                    .or_else(|| displays.iter().find(|d| d.is_primary))
                    .or(displays.first());
                // No such monitor: nothing to capture.
                let Some(display) = display else {
                    return self.nothing(Message::TargetGone);
                };
                let shot = self.grab(Some(vec![display.id.clone()]), s.show_cursor, cancel)?;
                Ok(Some(whole(shot, display.bounds)))
            }
            // A window the user picked is captured as given.
            CaptureKind::Window => match &options.window {
                // The window was picked from the menu list.
                Some(window) => self.window_shot(window, s, cancel).map(Some),
                None => self.nothing(Message::TargetGone),
            },
            // The foreground window, if there is one.
            CaptureKind::ActiveWindow => match self.windows.active_window()? {
                Some(window) => self.window_shot(&window, s, cancel).map(Some),
                // Nothing in front.
                None => self.nothing(Message::TargetGone),
            },
            CaptureKind::CustomWindow => {
                // An empty title never matches a window.
                let found = if s.custom_window.is_empty() {
                    None
                } else {
                    self.windows
                        .list_windows(false)?
                        .into_iter()
                        .find(|w| w.title == s.custom_window)
                };
                // The original message; no task is created.
                let Some(window) = found else {
                    self.adapters.shell.show_message(Message::WindowNotFound);
                    return Ok(None);
                };
                self.window_shot(&window, s, cancel).map(Some)
            }
            CaptureKind::CustomRegion => {
                // No configured region, or one entirely outside the screen.
                let Some(region) = s.custom_region else {
                    return self.nothing(Message::RegionNotSet);
                };
                // Without displays there is no virtual screen to clip to.
                let Some(virtual_screen) = union_of(displays.iter().map(|d| d.bounds)) else {
                    // No displays: nothing to capture.
                    return self.nothing(Message::RegionNotSet);
                };
                // The rectangle must touch the virtual screen.
                let Some(clipped) = clamp_to_virtual_screen(region, virtual_screen) else {
                    // Off screen: nothing to capture.
                    return self.nothing(Message::RegionNotSet);
                };
                let shot = self.grab_rect(&displays, clipped, s.show_cursor, cancel)?;
                Ok(Some(whole(shot, clipped)))
            }
            CaptureKind::LastRegion => {
                // No last region yet: behave like Region (flow 05 §5).
                let Some(last) = self.last_region() else {
                    return self.execute_region(s, &displays, cancel);
                };
                // The remembered rectangle may no longer be on any display (monitors changed).
                let clipped = union_of(displays.iter().map(|d| d.bounds))
                    .and_then(|v| clamp_to_virtual_screen(last, v));
                // The last region lies off screen now: nothing to capture.
                let Some(clipped) = clipped else {
                    return self.nothing(Message::TargetGone);
                };
                let (image, bounds) = self.grab_rect(&displays, clipped, false, cancel)?;
                Ok(Some(Executed {
                    image,
                    bounds,
                    metadata: Metadata::default(),
                    allow_annotation: true,
                }))
            }
            CaptureKind::Region => self.execute_region(s, &displays, cancel),
        }
    }

    /// The region flow: freeze, ask the user, crop (or use the annotated picture), find the window under it.
    fn execute_region(
        &self,
        s: &CaptureSettings,
        displays: &[DisplayInfo],
        cancel: &dyn Cancel,
    ) -> PlatformResult<Option<Executed>> {
        let a = &self.adapters;
        // 1. Freeze the screen; ActiveMonitorMode freezes only the display under the cursor.
        let ids = if s.active_monitor_mode {
            let point = self.cursor_point();
            displays
                .iter()
                .find(|d| point.is_some_and(|p| d.bounds.contains(p)))
                .or(displays.first())
                .map(|d| vec![d.id.clone()])
        } else {
            None
        };
        // The overlay creates its windows (empty and hidden) while the screen is grabbed, one per display that is grabbed
        let grabbed: Vec<OverlaySpec> = displays
            .iter()
            .filter(|d| ids.as_ref().is_none_or(|ids| ids.contains(&d.id)))
            .enumerate()
            .map(|(i, d)| OverlaySpec::numbered(i, d.bounds, d.scale_factor))
            .collect();
        a.selector.open(&grabbed);
        // The overlay fetches its window rectangles while the screen is grabbed. ShowCursor draws the cursor into
        // the frozen frames, so the overlay shows it and the crop keeps it (labelled deviation, parity audit DR-15).
        a.selector.prepare();
        // The grab itself; a failure here must not leave the windows that were asked for
        let frames = match self.capturer.capture_displays(
            &DisplayCaptureRequest {
                display_ids: ids,
                include_cursor: s.show_cursor,
                max_pixels: None,
            },
            cancel,
        ) {
            Ok(frames) => frames,
            // A failed grab (no permission, cancelled) ends the capture as before; the windows asked for are not needed
            Err(error) => {
                a.selector.close();
                // The error is the capture's result, unchanged
                return Err(error);
            }
        };
        // 2. Ask the user; a cancel ends the capture. A live overlay has no frozen picture to annotate on.
        let live = a.selector.is_live();
        // The user may cancel the overlay.
        let Some(selection) = a.selector.select(&SelectRequest {
            frames: &frames,
            mode: SelectMode::Rectangle,
            allow_annotation: !s.disable_annotation && !live,
            live,
            options: &s.region,
            last_region: self.last_region(),
        }) else {
            // Cancelled: no capture and the last region stays as it was.
            return Ok(None);
        };
        // The window lookup of a live selection starts before the settle wait, so it overlaps the redraw; a failure
        // is kept and raised at the old place, so it still ends the capture the same way.
        let early = live.then(|| self.lookup_window(&selection));
        // 3. A live overlay is gone now: grab the screen afresh so the crop shows what the user saw.
        let regrab = if live {
            a.settle.sleep(LIVE_OVERLAY_SETTLE_MS);
            let ids: Vec<String> = displays
                .iter()
                .filter(|d| intersects(&d.bounds, &selection.rect))
                .map(|d| d.id.clone())
                .collect();
            Some(self.capturer.capture_displays(
                &DisplayCaptureRequest {
                    display_ids: (!ids.is_empty()).then_some(ids),
                    include_cursor: s.show_cursor,
                    max_pixels: None,
                },
                cancel,
            )?)
        } else {
            None
        };
        let source: &[CapturedFrame] = regrab.as_deref().unwrap_or(&frames);
        // 4. The pixels: the annotated image when the overlay produced one, else a crop of the frames it touches.
        let (image, bounds) = match &selection.annotated {
            Some(annotated) => (annotated.clone(), selection.rect),
            None => {
                let touched: Vec<CapturedFrame> = source
                    .iter()
                    .filter(|f| intersects(&f.bounds, &selection.rect))
                    .cloned()
                    .collect();
                // Nothing under the rectangle: keep everything and let the crop fail with the miss.
                let touched = if touched.is_empty() {
                    source.to_vec()
                } else {
                    touched
                };
                let (joined, joined_bounds) = stitch(&touched).ok_or_else(|| invalid("nothing to stitch"))?;
                Self::crop_shot(&joined, &joined_bounds, selection.rect)?
            }
        };
        *lock(&self.last) = Some(selection.rect);
        // 5. The window the user clicked, else the top-level window under the selection's centre.
        let window = match early {
            Some(answer) => answer?,
            None => self.lookup_window(&selection)?,
        };
        Ok(Some(Executed {
            image,
            bounds,
            metadata: window.as_ref().map(metadata_of).unwrap_or_default(),
            allow_annotation: selection.annotated.is_none(),
        }))
    }
}

/// The title and process of a window.
fn metadata_of(window: &WindowInfo) -> Metadata {
    Metadata {
        window_title: Some(window.title.clone()),
        process_name: Some(window.process_name.clone()),
    }
}

/// Original: `AfterCapture` — the flags of this run are adjusted before the image task starts.
fn adjusted_flags(s: &CaptureSettings, kind: CaptureKind, allow_annotation: bool) -> AfterCaptureTasks {
    let mut flags = s.after_capture;
    // Already annotated in the overlay: do not offer the editor again.
    if !allow_annotation {
        flags.remove(AfterCaptureTasks::ANNOTATE_IMAGE);
    }
    // ImageEffectOnlyRegionCapture keeps effects for region captures only.
    if s.image_effect_only_region && !kind.is_region() {
        flags.remove(AfterCaptureTasks::ADD_IMAGE_EFFECTS);
    }
    flags
}
