//! Displays and screen capture of a Wayland session (R5-02, ADR 0008, FS-05-14).
//!
//! Original: none. A Wayland compositor lays its outputs out in logical units and shows no program the pixels of the screen; the desktop
//! portal (`org.freedesktop.portal.Screenshot`) makes one picture of all outputs after asking the user. The traits speak physical
//! pixels of one virtual screen: here that is the logical layout times the largest output scale, the size of the portal's picture.

use super::capture::{check_request, pick};
use super::wallpaper::file_of;
use crate::capture::{CapturedFrame, DisplayCaptureRequest};
use crate::displays::DisplayInfo;
use crate::error::{PlatformError, PlatformResult};
use crate::native::common::png;
use ashpd::desktop::ResponseError;
use ashpd::desktop::screenshot::Screenshot;
use sx_contracts::cancel::Cancel;
use sx_contracts::image::RgbaImage;
use sx_geometry::{Physical, Rect};
use wayland_client::protocol::wl_output::{self, WlOutput};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::{self, ZxdgOutputManagerV1};
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1::{self, ZxdgOutputV1};

/// This program runs in a Wayland session.
pub fn is_session() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|name| !name.is_empty())
}

/// What the compositor says about one output.
#[derive(Clone, Debug, Default, PartialEq)]
struct Output {
    /// Its number in the registry.
    global: u32,
    /// The connector (`HDMI-A-1`).
    name: String,
    /// Place in the layout, in logical units.
    position: (i32, i32),
    /// Size in logical units; the compositor may not tell it.
    logical: Option<(i32, i32)>,
    /// Size of the mode in pixels, before the rotation.
    pixels: (i32, i32),
    /// The next whole number above the real scale.
    scale: i32,
    /// Turned by a quarter: width and height change places.
    turned: bool,
}

impl Output {
    /// Size in pixels as the user sees it.
    fn size(&self) -> (f64, f64) {
        let (width, height) = (f64::from(self.pixels.0), f64::from(self.pixels.1));
        // A quarter turn swaps the sides
        if self.turned {
            (height, width)
        } else {
            (width, height)
        }
    }

    /// Size in logical units.
    fn logical_size(&self) -> (f64, f64) {
        let scale = f64::from(self.scale.max(1));
        let (width, height) = self.size();
        self.logical
            .filter(|(w, h)| *w > 0 && *h > 0)
            .map_or((width / scale, height / scale), |(w, h)| {
                (f64::from(w), f64::from(h))
            })
    }
}

/// The outputs as the displays of one virtual screen in physical pixels.
fn displays_of(outputs: &[Output]) -> Vec<DisplayInfo> {
    // The sharpest output decides: its pixels are kept, the others are enlarged to it, as in the portal's picture
    let scale = outputs
        .iter()
        .map(|o| o.size().0 / o.logical_size().0)
        .fold(1.0, f64::max);
    outputs
        .iter()
        .enumerate()
        .map(|(index, output)| {
            let (width, height) = output.logical_size();
            let bounds = Rect::new(
                (f64::from(output.position.0) * scale).round(),
                (f64::from(output.position.1) * scale).round(),
                (width * scale).round(),
                (height * scale).round(),
            );
            // An old compositor names no connector
            let name = if output.name.is_empty() {
                format!("output-{}", output.global)
            } else {
                output.name.clone()
            };
            DisplayInfo {
                id: name.clone(),
                name,
                bounds,
                // Panels are not told to a program
                work_area: bounds,
                scale_factor: scale,
                // Wayland has no primary output; the first one counts
                is_primary: index == 0,
            }
        })
        .collect()
}

/// The outputs being read, and whether one changed since the last look.
#[derive(Default)]
struct Layout {
    outputs: Vec<Output>,
    proxies: Vec<(u32, WlOutput)>,
    manager: Option<ZxdgOutputManagerV1>,
    changed: bool,
}

impl Layout {
    /// The output with the number `global`, added when it is new.
    fn output(&mut self, global: u32) -> &mut Output {
        let index = self
            .outputs
            .iter()
            .position(|o| o.global == global)
            .unwrap_or_else(|| {
                self.outputs.push(Output {
                    global,
                    ..Output::default()
                });
                self.outputs.len() - 1
            });
        &mut self.outputs[index]
    }
}

impl Dispatch<WlRegistry, ()> for Layout {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        (): &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        // An output was unplugged
        if let wl_registry::Event::GlobalRemove { name } = event {
            state.outputs.retain(|o| o.global != name);
            state.proxies.retain(|(global, _)| *global != name);
            state.changed = true;
            // Nothing else to read in a removal
            return;
        }
        // Protocol additions of the future are not of interest
        let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        else {
            // No new object, nothing to bind
            return;
        };
        // Version 4 tells the name of the output
        if interface == WlOutput::interface().name {
            state.output(name);
            let output = registry.bind(name, version.min(4), queue, name);
            state.proxies.push((name, output));
        }
        // Tells the logical size, also of fractional scales
        if interface == ZxdgOutputManagerV1::interface().name {
            state.manager = Some(registry.bind(name, version.min(3), queue, ()));
        }
    }
}

impl Dispatch<WlOutput, u32> for Layout {
    fn event(
        state: &mut Self,
        _: &WlOutput,
        event: wl_output::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let output = state.output(*global);
        // Only what places and names an output is kept
        match event {
            wl_output::Event::Geometry { x, y, transform, .. } => {
                output.position = (x, y);
                output.turned = matches!(
                    transform,
                    WEnum::Value(
                        wl_output::Transform::_90
                            | wl_output::Transform::_270
                            | wl_output::Transform::Flipped90
                            | wl_output::Transform::Flipped270
                    )
                );
            }
            // Other modes than the current one may be listed too
            wl_output::Event::Mode {
                flags: WEnum::Value(flags),
                width,
                height,
                ..
            } if flags.contains(wl_output::Mode::Current) => output.pixels = (width, height),
            wl_output::Event::Scale { factor } => output.scale = factor,
            wl_output::Event::Name { name } => output.name = name,
            wl_output::Event::Done => state.changed = true,
            // Nothing else describes the layout
            wl_output::Event::Mode { .. } | wl_output::Event::Description { .. } | _ => {}
        }
    }
}

impl Dispatch<ZxdgOutputManagerV1, ()> for Layout {
    fn event(
        _: &mut Self,
        _: &ZxdgOutputManagerV1,
        _: zxdg_output_manager_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The manager sends nothing
    }
}

impl Dispatch<ZxdgOutputV1, u32> for Layout {
    fn event(
        state: &mut Self,
        _: &ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let output = state.output(*global);
        // The logical place replaces the one of the output, which old compositors give in pixels
        if let zxdg_output_v1::Event::LogicalPosition { x, y } = event {
            output.position = (x, y);
        }
        // The only source of the logical size
        if let zxdg_output_v1::Event::LogicalSize { width, height } = event {
            output.logical = Some((width, height));
        }
    }
}

/// The error of a compositor that does not answer.
fn lost(e: impl std::fmt::Display) -> PlatformError {
    PlatformError::Io(format!("Wayland: {e}"))
}

/// A connection of its own with the outputs read once.
fn read_layout() -> PlatformResult<(EventQueue<Layout>, Layout)> {
    let connection = Connection::connect_to_env().map_err(lost)?;
    let mut queue = connection.new_event_queue();
    let handle = queue.handle();
    let _registry = connection.display().get_registry(&handle, ());
    let mut layout = Layout::default();
    // First the list of globals, then what the bound ones say
    queue.roundtrip(&mut layout).map_err(lost)?;
    // The logical size is asked for per output
    if let Some(manager) = layout.manager.clone() {
        // Every output found so far
        for (global, output) in &layout.proxies {
            manager.get_xdg_output(output, &handle, *global);
        }
    }
    queue.roundtrip(&mut layout).map_err(lost)?;
    Ok((queue, layout))
}

/// The displays now, in the order of the compositor.
pub(super) fn displays() -> PlatformResult<Vec<DisplayInfo>> {
    let (_, mut layout) = read_layout()?;
    // An output without a mode shows nothing
    layout.outputs.retain(|o| o.pixels.0 > 0 && o.pixels.1 > 0);
    // A compositor may run without any output
    if layout.outputs.is_empty() {
        return Err(PlatformError::NotFound("no display".into()));
    }
    Ok(displays_of(&layout.outputs))
}

/// Starts the thread that calls `changed` after each change of the layout, until the compositor goes away.
pub(super) fn watch(changed: impl Fn() + Send + 'static) -> PlatformResult<()> {
    let (mut queue, mut layout) = read_layout()?;
    std::thread::Builder::new()
        .name("sx-displays".into())
        .spawn(move || {
            layout.changed = false;
            // Blocks while nothing changes; an error is the end of the connection
            while queue.blocking_dispatch(&mut layout).is_ok() {
                // Several events describe one change; the last one tells that it is complete
                if std::mem::take(&mut layout.changed) {
                    changed();
                }
            }
        })
        .map(|_| ())
        .map_err(|e| PlatformError::Io(format!("display listener: {e}")))
}

/// The platform error of a portal that gave no picture.
fn portal_error(error: ashpd::Error) -> PlatformError {
    // The user said no, or the desktop did for them
    if matches!(
        error,
        ashpd::Error::Response(ResponseError::Cancelled | ResponseError::Other)
    ) {
        // The app tells the user to allow it
        return PlatformError::Permission("the desktop portal did not allow a screenshot".into());
    }
    PlatformError::Io(format!("desktop portal: {error}"))
}

/// One picture of all outputs from the desktop portal.
fn screenshot() -> PlatformResult<RgbaImage> {
    let uri = ashpd::zbus::block_on(async {
        // Without a dialog where the desktop allows it: it asks once and remembers
        let answer = Screenshot::request().interactive(false).send().await?;
        answer.response().map(|shot| shot.uri().to_string())
    })
    .map_err(portal_error)?;
    let path =
        file_of(&uri).ok_or_else(|| PlatformError::Io("desktop portal: the picture is not a file".into()))?;
    let bytes = std::fs::read(&path).map_err(|e| PlatformError::Io(format!("desktop portal: {e}")));
    // The portal made this file for this call; left there it would pile up in the user's folder
    let _ = std::fs::remove_file(&path);
    png::decode(&bytes?)
}

/// The part `area` of `image`, both in pixels of the image, clipped to it.
fn crop(image: &RgbaImage, area: Rect<Physical>) -> Option<RgbaImage> {
    let side = |at: f64, limit: u32| at.round().clamp(0.0, f64::from(limit)) as usize;
    let (left, right) = (side(area.x, image.width), side(area.x + area.width, image.width));
    let (top, bottom) = (
        side(area.y, image.height),
        side(area.y + area.height, image.height),
    );
    // Nothing of the area is in the picture
    if left >= right || top >= bottom {
        return None;
    }
    let row_bytes = image.width as usize * 4;
    // The screen has no transparency
    let data: Vec<u8> = image
        .data
        .chunks_exact(row_bytes)
        .take(bottom)
        .skip(top)
        .flat_map(|row| row[left * 4..right * 4].as_chunks::<4>().0)
        .flat_map(|[r, g, b, _]| [*r, *g, *b, 255])
        .collect();
    Some(RgbaImage {
        width: (right - left) as u32,
        height: (bottom - top) as u32,
        data: data.into(),
    })
}

/// One frame per wanted display, cut out of the portal's picture; the portal never shows the pointer.
pub(super) fn capture_displays(
    request: &DisplayCaptureRequest,
    cancel: &dyn Cancel,
) -> PlatformResult<Vec<CapturedFrame>> {
    check_request(request, cancel)?;
    let all = displays()?;
    let wanted = pick(all.clone(), request.display_ids.as_deref())?;
    let picture = screenshot()?;
    // Cancelled while the desktop asked the user
    if cancel.is_cancelled() {
        return Err(PlatformError::Cancelled);
    }
    let whole = all
        .iter()
        .map(|d| d.bounds)
        .reduce(|sum, bounds| sum.union(&bounds))
        .ok_or_else(|| PlatformError::NotFound("no display".into()))?;
    // 1 where the desktop draws the picture at the largest scale; another size is still cut at the right places
    let ratio = f64::from(picture.width) / whole.width;
    wanted
        .into_iter()
        .map(|display| {
            let bounds = display.bounds;
            let limit = request.max_pixels.map_or(f64::INFINITY, f64::from);
            // A limited request takes the top-left corner only
            let area = Rect::new(
                (bounds.x - whole.x) * ratio,
                (bounds.y - whole.y) * ratio,
                (bounds.width * ratio).min(limit),
                (bounds.height * ratio).min(limit),
            );
            let image = crop(&picture, area)
                .ok_or_else(|| PlatformError::Io(format!("the picture misses display {}", display.id)))?;
            Ok(CapturedFrame {
                image,
                bounds,
                scale_factor: display.scale_factor,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [FS-05-14] the logical layout becomes one screen in pixels of the sharpest output; a turned output changes its sides,
    /// and without the logical size the whole scale is used.
    #[test]
    fn the_layout_is_in_pixels_of_the_sharpest_output() {
        // A laptop screen at twice the scale beside a plain monitor
        let sharp = Output {
            global: 1,
            name: "eDP-1".into(),
            pixels: (2880, 1800),
            logical: Some((1920, 1200)),
            scale: 2,
            ..Output::default()
        };
        let turned = Output {
            global: 2,
            position: (1920, 0),
            pixels: (1920, 1080),
            scale: 1,
            turned: true,
            ..Output::default()
        };
        let displays = displays_of(&[sharp, turned]);
        assert_eq!(displays[0].bounds, Rect::new(0.0, 0.0, 2880.0, 1800.0));
        assert_eq!(displays[1].bounds, Rect::new(2880.0, 0.0, 1620.0, 2880.0));
        assert_eq!([displays[0].scale_factor, displays[1].scale_factor], [1.5, 1.5]);
        assert_eq!([displays[0].is_primary, displays[1].is_primary], [true, false]);
        assert_eq!(displays[1].id, "output-2");
    }

    /// Covers: [FS-05-14] a display is cut out of the picture, opaque; an area outside gives nothing.
    #[test]
    fn a_display_is_cut_out_of_the_picture() {
        // Six pixels that differ, so a wrong row or column shows
        let image = RgbaImage {
            width: 3,
            height: 2,
            data: (0..24).collect::<Vec<u8>>().into(),
        };
        let part = crop(&image, Rect::new(1.0, 1.0, 5.0, 5.0)).unwrap();
        assert_eq!((part.width, part.height), (2, 1));
        assert_eq!(&*part.data, [16, 17, 18, 255, 20, 21, 22, 255]);
        assert!(crop(&image, Rect::new(3.0, 0.0, 1.0, 1.0)).is_none());
    }

    /// Plan case "the denied path gives `Permission`": both answers a portal gives for a refusal; a portal that is not there is not one.
    /// Covers: [FS-05-14]
    #[test]
    fn a_refused_screenshot_is_a_permission_error() {
        // Closed by the user, or refused by the stored answer
        for answer in [ResponseError::Cancelled, ResponseError::Other] {
            let error = portal_error(ashpd::Error::Response(answer));
            assert!(matches!(error, PlatformError::Permission(_)), "{error:?}");
        }
        assert!(matches!(
            portal_error(ashpd::Error::NoResponse),
            PlatformError::Io(_)
        ));
    }
}
