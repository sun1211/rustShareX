//! Variants V1 (own loop), V3 (device kept) and V0 (leak control): winit + egui-winit + egui-wgpu without eframe, so the UI
//! stack can be built at Up and dropped at Down while the event loop, the tray and the hotkey stay.

use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};

use egui::ViewportId;
use egui_wgpu::winit::Painter;
use egui_wgpu::{RendererOptions, WgpuConfiguration, WgpuSetup, WgpuSetupExisting};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
use winit::window::{Window, WindowId};

use crate::content::Content;
use crate::probe::Probe;
use crate::scenario::Host;
use crate::shell::{self, Shell};

/// What Down does with the GPU stack.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// V1: drop everything: window, surface, device, queue, adapter, instance, `egui::Context`.
    Full,
    /// V3: drop the window, surface and egui, keep the wgpu instance, adapter, device and queue.
    DeviceKept,
    /// V0: V1 with the `Painter` deliberately never dropped; the footprint must stay up, proving the measurement sees leaks.
    Leak,
}

/// Messages from other threads (the driver, the tray, the hotkey) to the event loop.
#[derive(Debug, Clone, Copy)]
enum UserEvent {
    Up,
    Down,
}

/// The handle other threads use to reach the event loop.
struct OwnHost {
    proxy: Mutex<EventLoopProxy<UserEvent>>,
}

impl OwnHost {
    /// Sends `event` to the loop; a loop that is gone is not an error for the driver.
    fn send(&self, event: UserEvent) {
        if let Ok(proxy) = self.proxy.lock() {
            let _ = proxy.send_event(event);
        }
    }
}

impl Host for OwnHost {
    fn up(&self) {
        self.send(UserEvent::Up);
    }

    fn down(&self) {
        self.send(UserEvent::Down);
    }
}

/// The UI stack that exists only while the UI is Up.
struct UiStack {
    window: Arc<Window>,
    state: egui_winit::State,
    ctx: egui::Context,
    painter: Painter,
    content: Content,
    /// Whether the first frame was reported to the driver.
    reported: bool,
}

/// The application of the event loop.
struct App {
    mode: Mode,
    probe: Arc<Probe>,
    host: Arc<OwnHost>,
    shell: Option<Shell>,
    ui: Option<UiStack>,
    /// V3: the wgpu objects kept from the first Up.
    kept: Option<WgpuSetupExisting>,
}

impl App {
    /// Builds the UI stack and its window.
    fn up(&mut self, event_loop: &ActiveEventLoop) {
        // A second Up while the window is up changes nothing
        if self.ui.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("G0 spike")
            .with_inner_size(LogicalSize::new(800.0, 640.0))
            .with_active(false);
        // The OS may refuse a window
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            // No window, no frame: the driver records the timeout
            Err(error) => {
                self.probe.note(format!("create_window failed: {error}"));
                // Nothing was built, so there is nothing to keep
                return;
            }
        };
        let ctx = egui::Context::default();
        let content = Content::new(&ctx);
        let state = egui_winit::State::new(
            ctx.clone(),
            ViewportId::ROOT,
            &*window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        // V3 reuses the kept device from the second Up on; every other case asks the OS for a new one
        let wgpu_setup = match &self.kept {
            Some(kept) => WgpuSetup::Existing(kept.clone()),
            None => WgpuConfiguration::default().wgpu_setup,
        };
        let config = WgpuConfiguration {
            wgpu_setup,
            ..Default::default()
        };
        let mut painter = pollster::block_on(Painter::new(
            ctx.clone(),
            config,
            false,
            RendererOptions::default(),
        ));
        // The surface (and, the first time, the adapter and device) are made here
        if let Err(error) = pollster::block_on(painter.set_window(ViewportId::ROOT, Some(window.clone()))) {
            self.probe.note(format!("set_window failed: {error}"));
            return;
        }
        // V3 keeps what the first painter created
        if self.mode == Mode::DeviceKept && self.kept.is_none() {
            // The render state exists once a window was set
            if let Some(render) = painter.render_state() {
                self.kept = Some(WgpuSetupExisting {
                    instance: render.instance.clone(),
                    adapter: render.adapter.clone(),
                    device: render.device.clone(),
                    queue: render.queue.clone(),
                });
            }
        }
        window.request_redraw();
        self.ui = Some(UiStack {
            window,
            state,
            ctx,
            painter,
            content,
            reported: false,
        });
    }

    /// Draws one frame of the window.
    fn redraw(&mut self) {
        // A redraw that arrives after the Down has nothing to draw into
        let Some(ui) = self.ui.as_mut() else { return };
        let window = ui.window.clone();
        let raw = ui.state.take_egui_input(&window);
        let content = &mut ui.content;
        let full = ui.ctx.run_ui(raw, |ui| content.ui(ui));
        ui.state.handle_platform_output(&window, full.platform_output);
        let primitives = ui.ctx.tessellate(full.shapes, full.pixels_per_point);
        let mut textures = full.textures_delta;
        ui.painter.paint_and_update_textures(
            ViewportId::ROOT,
            full.pixels_per_point,
            [0.1, 0.1, 0.12, 1.0],
            &primitives,
            &mut textures,
            Vec::new(),
            &window,
        );
        // egui asks for another frame at once while it settles (fonts, layout, the texture upload)
        let again = full
            .viewport_output
            .get(&ViewportId::ROOT)
            .is_some_and(|output| output.repaint_delay.is_zero());
        // A zero delay means "draw again now"; any other delay is not honoured by the spike (no idle timers)
        if again {
            window.request_redraw();
        }
        // The first painted frame ends the Up
        if !ui.reported {
            ui.reported = true;
            self.probe.first_frame();
        }
    }

    /// Takes the UI stack down the way the mode says.
    fn down(&mut self) {
        // Nothing is up: tell the driver anyway so it does not wait
        let Some(ui) = self.ui.take() else {
            self.probe.down_done();
            return;
        };
        let UiStack {
            window,
            state,
            ctx,
            mut painter,
            content,
            ..
        } = ui;
        painter.destroy();
        // The leak control keeps the painter (and with it the device, the surface and the context) alive
        if self.mode == Mode::Leak {
            // The window the leaked surface holds must not stay on the screen for 50 cycles
            window.set_visible(false);
            std::mem::forget(painter);
        } else {
            drop(painter);
        }
        drop(content);
        drop(state);
        drop(ctx);
        drop(window);
        self.probe.down_done();
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {
        // The tray is made once, the first time the loop runs
        if self.shell.is_none() {
            self.probe.loop_running();
            // A tray that cannot be installed is a finding, so it goes into the notes
            match shell::install(self.host.clone()) {
                Ok(shell) => {
                    self.probe
                        .note(format!("hotkey registered: {}", shell.hotkey_registered));
                    self.shell = Some(shell);
                    self.probe.tray_ready();
                }
                Err(error) => self.probe.note(format!("tray install failed: {error}")),
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        // The driver, the tray menu and the hotkey all use these two
        match event {
            UserEvent::Up => self.up(event_loop),
            UserEvent::Down => self.down(),
        }
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        // Only the spike window is of interest, and only while it exists
        if !self.ui.as_ref().is_some_and(|ui| ui.window.id() == id) {
            return;
        }
        // Redraw, close and resize are ours; everything else belongs to egui
        match event {
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::CloseRequested => self.down(),
            WindowEvent::Resized(size) => {
                // A zero-sized window (minimised) has no surface to resize
                if let (Some(ui), Some(width), Some(height)) = (
                    self.ui.as_mut(),
                    NonZeroU32::new(size.width),
                    NonZeroU32::new(size.height),
                ) {
                    ui.painter.on_window_resized(ViewportId::ROOT, width, height);
                    ui.window.request_redraw();
                }
            }
            other => {
                // Every other window event goes to egui, which says whether it needs a frame
                if let Some(ui) = self.ui.as_mut() {
                    let response = ui.state.on_window_event(&ui.window, &other);
                    // egui wants a frame for this event (hover, key, scroll)
                    if response.repaint {
                        ui.window.request_redraw();
                    }
                }
            }
        }
    }
}

/// Runs the event loop of `mode` on this (the main) thread; `drive` is started on its own thread with the host.
pub fn run(
    mode: Mode,
    probe: Arc<Probe>,
    drive: impl FnOnce(Arc<dyn Host>) + Send + 'static,
) -> Result<(), String> {
    // A tray app: no Dock icon and no activation, so the windows do not take the keyboard from the owner
    let mut builder = EventLoop::<UserEvent>::with_user_event();
    builder.with_activation_policy(ActivationPolicy::Accessory);
    let event_loop = builder.build().map_err(|error| error.to_string())?;
    // The loop sleeps until an event arrives: no timers, so a Down state has no wake-ups of its own
    event_loop.set_control_flow(ControlFlow::Wait);
    let host = Arc::new(OwnHost {
        proxy: Mutex::new(event_loop.create_proxy()),
    });
    // The driver gets the same handle the tray and the hotkey use
    let for_driver: Arc<dyn Host> = host.clone();
    std::thread::spawn(move || drive(for_driver));
    let mut app = App {
        mode,
        probe,
        host,
        shell: None,
        ui: None,
        kept: None,
    };
    event_loop.run_app(&mut app).map_err(|error| error.to_string())
}
