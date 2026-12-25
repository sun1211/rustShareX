//! Note that this file contains code very similar to [`super::glow_integration`].
//! When making changes to one you often also want to apply it to the other.
//!
//! This is also very complex code, and not very pretty.
//! There is a bunch of improvements we could do,
//! like removing a bunch of `unwraps`.

use core::{cell::RefCell, num::NonZeroU32};
use std::{rc::Rc, sync::Arc, time::Instant};

use egui_winit::ActionRequested;
use parking_lot::Mutex;
use raw_window_handle::{HandleError, HasDisplayHandle as _, HasWindowHandle as _};
use winit::{
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    window::{Window, WindowId},
};

use ahash::HashMap;
use egui::{
    DeferredViewportUiCallback, FullOutput, ImmediateViewport, OrderedViewportIdMap, TexturesDelta,
    ViewportBuilder, ViewportClass, ViewportId, ViewportIdPair, ViewportIdSet, ViewportInfo, ViewportOutput,
};
#[cfg(feature = "accesskit")]
use egui_winit::accesskit_winit;
use log::warn;
use winit_integration::UserEvent;

use crate::{
    App, AppCreator, CreationContext, NativeOptions, Result, Storage, lifecycle,
    native::{
        epi_integration::EpiIntegration,
        winit_integration::{EventResult, PassMode, sleep_if_invisible_or_minimized},
    },
};

use super::{epi_integration, event_loop_context, winit_integration, winit_integration::WinitApp};

// ----------------------------------------------------------------------------
// Types:

pub struct WgpuWinitApp<'app> {
    repaint_proxy: Arc<Mutex<EventLoopProxy<UserEvent>>>,
    app_name: String,
    native_options: NativeOptions,

    /// Set at initialization, then taken and set to `None` in `init_run_state`.
    app_creator: Option<AppCreator<'app>>,

    /// Set when we are actually up and running.
    running: Option<WgpuWinitRunning<'app>>,

    /// An optional pre-existing egui context. If `Some`, it is used instead of
    /// creating a new one via [`winit_integration::create_egui_context`]. Taken during initialization.
    egui_ctx: Option<egui::Context>,

    /// ShareX K7-09: the app and a bare context while the UI stack is Down (`running` is `None` then).
    down: Option<Down<'app>>,

    /// ShareX K7-09: where the UI stack is.
    lifecycle: lifecycle::State,

    /// ShareX K7-09: the start of the app; the lifecycle reads its clock as the age of the app.
    started: Instant,

    /// ShareX K7-09: a window was wanted at least once. Until then the stack that start-up built lingers for no time.
    ever_wanted: bool,

    /// ShareX K7-09: where the root window was when the stack went down, for the next one.
    root_builder: Option<ViewportBuilder>,

    /// ShareX K7-09: the GPU device of the stack that is up was announced to [`crate::UiLifecycle::gpu_created`].
    gpu_noted: bool,
}

/// ShareX K7-09: stands in the dropped stack for the app that was taken out of it.
struct DroppedApp;

impl App for DroppedApp {
    fn ui(&mut self, _ui: &mut egui::Ui, _frame: &mut crate::Frame) {}
}

/// ShareX K7-09: what is left of the app while the UI stack is Down: the app itself and a context with no window, no GPU and
/// no fonts built, which is only there so that `App::logic` has one to read.
struct Down<'app> {
    app: Box<dyn 'app + App>,
    integration: EpiIntegration,
}

/// State that is initialized when the application is first starts running via
/// a Resumed event. On Android this ensures that any graphics state is only
/// initialized once the application has an associated `SurfaceView`.
struct WgpuWinitRunning<'app> {
    integration: EpiIntegration,

    /// The users application.
    app: Box<dyn 'app + App>,

    /// Wrapped in an `Rc<RefCell<…>>` so it can be re-entrantly shared via a weak-pointer.
    shared: Rc<RefCell<SharedState>>,

    pending_deltas: TexturesDelta,

    /// ShareX K7-09: the lifecycle is on, so a root window nobody wants on screen is not shown after its first frame.
    lifecycle_on: bool,
}

impl Drop for WgpuWinitRunning<'_> {
    fn drop(&mut self) {
        // Avoid debug panic when dropping unapplied deltas on teardown
        self.pending_deltas.clear();
    }
}

/// Everything needed by the immediate viewport renderer.\
///
/// This is shared by all viewports.
///
/// Wrapped in an `Rc<RefCell<…>>` so it can be re-entrantly shared via a weak-pointer.
pub struct SharedState {
    egui_ctx: egui::Context,
    viewports: Viewports,
    painter: egui_wgpu::winit::Painter,
    viewport_from_window: HashMap<WindowId, ViewportId>,
    focused_viewport: Option<ViewportId>,
    resized_viewport: Option<ViewportId>,

    /// Passed on to each [`egui_winit::State`]. See [`NativeOptions::clipboard_shortcuts`].
    clipboard_shortcuts: bool,
}

pub type Viewports = egui::OrderedViewportIdMap<Viewport>;

pub struct Viewport {
    ids: ViewportIdPair,
    class: ViewportClass,
    builder: ViewportBuilder,
    deferred_commands: Vec<egui::viewport::ViewportCommand>,

    /// ShareX: what X11 forgets while the window is hidden.
    #[cfg(target_os = "linux")]
    held: crate::plan::HeldState,
    info: ViewportInfo,
    actions_requested: Vec<ActionRequested>,

    /// Any not yet applied deltas for this viewport.
    pending_delta: TexturesDelta,

    /// `None` for sync viewports.
    viewport_ui_cb: Option<Arc<DeferredViewportUiCallback>>,

    /// Window surface state that's initialized when the app starts running via a Resumed event
    /// and on Android will also be destroyed if the application is paused.
    window: Option<Arc<Window>>,

    /// `window` and `egui_winit` are initialized together.
    egui_winit: Option<egui_winit::State>,
}

impl Drop for Viewport {
    fn drop(&mut self) {
        // Avoid debug panic when dropping unapplied deltas on teardown
        self.pending_delta.clear();
    }
}

// ----------------------------------------------------------------------------

impl<'app> WgpuWinitApp<'app> {
    pub fn new(
        event_loop: &EventLoop<UserEvent>,
        app_name: &str,
        native_options: NativeOptions,
        egui_ctx: Option<egui::Context>,
        app_creator: AppCreator<'app>,
    ) -> Self {
        profiling::function_scope!();

        #[cfg(feature = "__screenshot")]
        assert!(
            std::env::var("EFRAME_SCREENSHOT_TO").is_err(),
            "EFRAME_SCREENSHOT_TO not yet implemented for wgpu backend"
        );

        Self {
            repaint_proxy: Arc::new(Mutex::new(event_loop.create_proxy())),
            app_name: app_name.to_owned(),
            native_options,
            running: None,
            app_creator: Some(app_creator),
            egui_ctx,
            down: None,
            lifecycle: lifecycle::State::Warming,
            started: Instant::now(),
            ever_wanted: false,
            root_builder: None,
            gpu_noted: false,
        }
    }

    /// Create a window for all viewports lacking one.
    fn initialized_all_windows(&mut self, event_loop: &ActiveEventLoop) {
        let Some(running) = &mut self.running else {
            return;
        };
        let mut shared = running.shared.borrow_mut();
        let SharedState {
            viewports,
            painter,
            viewport_from_window,
            clipboard_shortcuts,
            ..
        } = &mut *shared;

        for viewport in viewports.values_mut() {
            viewport.initialize_window(
                event_loop,
                &running.integration.egui_ctx,
                viewport_from_window,
                painter,
                *clipboard_shortcuts,
            );
        }
    }

    #[cfg(target_os = "android")]
    fn recreate_window(&self, event_loop: &ActiveEventLoop, running: &WgpuWinitRunning<'app>) {
        let SharedState {
            egui_ctx,
            viewports,
            viewport_from_window,
            painter,
            clipboard_shortcuts,
            ..
        } = &mut *running.shared.borrow_mut();

        initialize_or_update_viewport(
            viewports,
            ViewportIdPair::ROOT,
            ViewportClass::Root,
            self.native_options.viewport.clone(),
            None,
            painter,
        )
        .initialize_window(
            event_loop,
            egui_ctx,
            viewport_from_window,
            painter,
            *clipboard_shortcuts,
        );
    }

    #[cfg(target_os = "android")]
    fn drop_window(&mut self) -> Result<(), egui_wgpu::WgpuError> {
        if let Some(running) = &mut self.running {
            let mut shared = running.shared.borrow_mut();
            shared.viewports.remove(&ViewportId::ROOT);
            pollster::block_on(shared.painter.set_window(ViewportId::ROOT, None))?;
        }
        Ok(())
    }

    /// Installs the callback that turns a repaint request of `egui_ctx` into an event of the loop.
    fn install_repaint_callback(&self, egui_ctx: &egui::Context) {
        let event_loop_proxy = Arc::clone(&self.repaint_proxy);

        egui_ctx.set_request_repaint_callback(move |info| {
            log::trace!("request_repaint_callback: {info:?}");
            let when = Instant::now() + info.delay;
            let cumulative_pass_nr = info.current_cumulative_pass_nr;

            event_loop_proxy
                .lock()
                .send_event(UserEvent::RequestRepaint {
                    when,
                    cumulative_pass_nr,
                    viewport_id: info.viewport_id,
                })
                .ok();
        });
    }

    /// ShareX K7-09: how a thread asks the loop for a pass of the app's logic without holding a context.
    fn loop_waker(&self) -> crate::LoopWaker {
        let proxy = Arc::clone(&self.repaint_proxy);
        Arc::new(move |delay| {
            // A wake without a delay is for now
            let when = Instant::now() + delay.unwrap_or_default();
            proxy.lock().send_event(UserEvent::Wake { when }).ok();
        })
    }

    /// Builds the UI stack around `egui_ctx`: the painter (the GPU instance), the integration and, when `root` is given, the
    /// root window with its surface and egui state. Without `root` (ShareX K7-09: a stack built ahead of its first window) the
    /// stack has no window and no GPU device yet; the device is created with the first surface.
    fn build_ui(
        &mut self,
        egui_ctx: egui::Context,
        event_loop: &ActiveEventLoop,
        storage: Option<Box<dyn Storage>>,
        root: Option<(Window, ViewportBuilder)>,
    ) -> crate::Result<(EpiIntegration, Rc<RefCell<SharedState>>)> {
        profiling::function_scope!();
        // Inject the display handle into the wgpu setup so that wgpu can create
        // surfaces on platforms that require it (e.g. GLES on Wayland).
        let mut wgpu_options = self.native_options.wgpu_options.clone();
        if let egui_wgpu::WgpuSetup::CreateNew(ref mut create_new) = wgpu_options.wgpu_setup
            && create_new.display_handle.is_none()
        {
            create_new.display_handle = Some(Box::new(event_loop.owned_display_handle()));
        }
        let mut painter = pollster::block_on(egui_wgpu::winit::Painter::new(
            egui_ctx.clone(),
            wgpu_options,
            // One switch for all windows, but only some are see-through: `clear_color_of` keeps the others opaque
            true,
            egui_wgpu::RendererOptions {
                msaa_samples: self.native_options.multisampling as _,
                depth_stencil_format: egui_wgpu::depth_format_from_bits(
                    self.native_options.depth_buffer,
                    self.native_options.stencil_buffer,
                ),
                dithering: self.native_options.dithering,
                ..Default::default()
            },
        ));

        // The root window, when there is one: its info, scale and surface
        let root = match root {
            Some((window, builder)) => {
                let mut viewport_info = ViewportInfo::default();
                egui_winit::update_viewport_info(&mut viewport_info, &egui_ctx, &window, true);

                {
                    // Tell egui right away about native_pixels_per_point etc,
                    // so that the app knows about it during app creation:
                    let pixels_per_point = egui_winit::pixels_per_point(&egui_ctx, &window);

                    egui_ctx.input_mut(|i| {
                        i.raw.viewports.insert(ViewportId::ROOT, viewport_info.clone());
                        i.pixels_per_point = pixels_per_point;
                    });
                }

                let window = Arc::new(window);

                {
                    profiling::scope!("set_window");
                    pollster::block_on(painter.set_window(ViewportId::ROOT, Some(Arc::clone(&window))))?;
                }
                Some((window, builder, viewport_info))
            }
            None => None,
        };

        let wgpu_render_state = painter.render_state();

        let integration = EpiIntegration::new(
            egui_ctx.clone(),
            root.as_ref().map(|(window, ..)| window),
            &self.app_name,
            &self.native_options,
            storage,
            #[cfg(feature = "glow")]
            None,
            #[cfg(feature = "glow")]
            None,
            wgpu_render_state,
        );

        self.install_repaint_callback(&egui_ctx);

        let mut viewport_from_window = HashMap::default();
        let mut viewports = Viewports::default();

        if let Some((window, builder, viewport_info)) = root {
            let mut egui_winit = egui_winit::State::new(
                egui_ctx.clone(),
                ViewportId::ROOT,
                event_loop,
                Some(window.scale_factor() as f32),
                event_loop.system_theme(),
                painter.max_texture_side(),
            );
            egui_winit.set_clipboard_shortcuts(self.native_options.clipboard_shortcuts);

            #[cfg(feature = "accesskit")]
            {
                let event_loop_proxy = self.repaint_proxy.lock().clone();
                egui_winit.init_accesskit(event_loop, &window, event_loop_proxy);
            }

            viewport_from_window.insert(window.id(), ViewportId::ROOT);
            viewports.insert(
                ViewportId::ROOT,
                Viewport {
                    ids: ViewportIdPair::ROOT,
                    class: ViewportClass::Root,
                    #[cfg(target_os = "linux")]
                    held: crate::plan::HeldState::with_level(builder.window_level),
                    builder,
                    deferred_commands: vec![],
                    info: viewport_info,
                    actions_requested: Default::default(),
                    viewport_ui_cb: None,
                    window: Some(window),
                    egui_winit: Some(egui_winit),
                    pending_delta: Default::default(),
                },
            );
        }

        crate::maybe_attach_inspection_plugin(&egui_ctx, Some(self.app_name.clone()));

        let has_root = !viewports.is_empty();
        let shared = Rc::new(RefCell::new(SharedState {
            egui_ctx,
            viewport_from_window,
            viewports,
            painter,
            focused_viewport: has_root.then_some(ViewportId::ROOT),
            resized_viewport: None,
            clipboard_shortcuts: self.native_options.clipboard_shortcuts,
        }));

        {
            // Create a weak pointer so that we don't keep state alive for too long.
            let shared = Rc::downgrade(&shared);
            let beginning = integration.beginning;

            egui::Context::set_immediate_viewport_renderer(move |_egui_ctx, immediate_viewport| {
                if let Some(shared) = shared.upgrade() {
                    render_immediate_viewport(beginning, &shared, immediate_viewport);
                } else {
                    log::warn!("render_sync_callback called after window closed");
                }
            });
        }

        Ok((integration, shared))
    }

    fn init_run_state(
        &mut self,
        egui_ctx: egui::Context,
        event_loop: &ActiveEventLoop,
        storage: Option<Box<dyn Storage>>,
        window: Window,
        builder: ViewportBuilder,
    ) -> crate::Result<&mut WgpuWinitRunning<'app>> {
        profiling::function_scope!();
        // The stack, with the root window
        let (integration, shared) =
            self.build_ui(egui_ctx.clone(), event_loop, storage, Some((window, builder)))?;

        let app_creator = core::mem::take(&mut self.app_creator)
            .expect("Single-use AppCreator has unexpectedly already been taken");

        let (wgpu_render_state, window) = {
            let shared = shared.borrow();
            (
                shared.painter.render_state(),
                shared.viewports[&ViewportId::ROOT].window.clone(),
            )
        };

        let cc = CreationContext {
            egui_ctx,
            integration_info: integration.frame.info().clone(),
            storage: integration.frame.storage(),
            #[cfg(feature = "glow")]
            gl: None,
            #[cfg(feature = "glow")]
            get_proc_address: None,
            wgpu_render_state,
            raw_display_handle: window.as_ref().map_or(Err(HandleError::Unavailable), |window| {
                window.display_handle().map(|h| h.as_raw())
            }),
            raw_window_handle: window.as_ref().map_or(Err(HandleError::Unavailable), |window| {
                window.window_handle().map(|h| h.as_raw())
            }),
            window,
        };
        let app = {
            profiling::scope!("user_app_creator");
            app_creator(&cc).map_err(crate::Error::AppCreation)?
        };

        // Start-up created the device with the first window
        self.note_gpu_created();
        // The root window of the first frames is the one start-up built: remember how it was made, for the next one
        self.root_builder = shared
            .borrow()
            .viewports
            .get(&ViewportId::ROOT)
            .map(|root| root.builder.clone());

        Ok(self.running.insert(WgpuWinitRunning {
            integration,
            app,
            shared,
            pending_deltas: Default::default(),
            lifecycle_on: self.native_options.ui_lifecycle.is_some(),
        }))
    }

    // ------------------------------------------------------------------------
    // ShareX K7-09: the lifecycle of the UI stack

    /// Announces the GPU device once per stack: the first surface creates it.
    fn note_gpu_created(&mut self) {
        let created = self
            .running
            .as_ref()
            .is_some_and(|running| running.shared.borrow().painter.render_state().is_some());
        // Once per stack
        if created && !self.gpu_noted {
            self.gpu_noted = true;
            if let Some(notify) = self
                .native_options
                .ui_lifecycle
                .as_ref()
                .and_then(|cfg| cfg.gpu_created.as_ref())
            {
                notify();
            }
        }
    }

    /// Tells the observer of the options the state, when it changed.
    fn publish_state(&self) {
        // Only a loop with a lifecycle has an observer
        if let Some(observer) = self
            .native_options
            .ui_lifecycle
            .as_ref()
            .and_then(|cfg| cfg.observer.as_ref())
        {
            observer(self.lifecycle.name());
        }
    }

    /// Opens the root window of a stack that has none (built ahead of its window, or after a Down): the window, its surface
    /// (the GPU device is created with the first surface) and egui state, and tells the integration about them.
    fn open_root_window(&mut self, event_loop: &ActiveEventLoop) {
        let builder = self
            .root_builder
            .clone()
            .unwrap_or_else(|| self.native_options.viewport.clone().with_visible(false));
        let Some(running) = &mut self.running else {
            return;
        };
        // A root that is there stays
        if running.shared.borrow().viewports.contains_key(&ViewportId::ROOT) {
            return;
        }
        {
            let mut shared = running.shared.borrow_mut();
            shared.viewports.insert(
                ViewportId::ROOT,
                Viewport {
                    ids: ViewportIdPair::ROOT,
                    class: ViewportClass::Root,
                    #[cfg(target_os = "linux")]
                    held: crate::plan::HeldState::with_level(builder.window_level),
                    builder,
                    deferred_commands: vec![],
                    info: ViewportInfo::default(),
                    actions_requested: Default::default(),
                    viewport_ui_cb: None,
                    window: None,
                    egui_winit: None,
                    pending_delta: Default::default(),
                },
            );
            shared.focused_viewport = Some(ViewportId::ROOT);
        }
        // Creates the window for every viewport that lacks one; its surface creates the device when there is none
        self.initialized_all_windows(event_loop);
        self.note_gpu_created();
        let Some(running) = &mut self.running else {
            return;
        };
        let shared = running.shared.borrow();
        // The integration hands the window and the GPU state to the app (`Frame`), as it did at start-up
        if let Some(window) = shared
            .viewports
            .get(&ViewportId::ROOT)
            .and_then(|root| root.window.clone())
        {
            let frame = &mut running.integration.frame;
            frame.raw_display_handle = window.display_handle().map(|h| h.as_raw());
            frame.raw_window_handle = window.window_handle().map(|h| h.as_raw());
            frame.window = Some(window);
            frame.wgpu_render_state = shared.painter.render_state();
            frame.wgpu_surface_config = frame
                .wgpu_render_state
                .is_some()
                .then_some(self.native_options.wgpu_options.surface);
        }
    }

    /// Builds the stack again from Down (the actions `CreateGpu`, `BuildContext` and `LoadFonts`, in this order): the GPU
    /// instance in the painter, a new egui context, and the app's hook that installs fonts and theme on it.
    fn bring_up(&mut self, event_loop: &ActiveEventLoop) -> crate::Result<()> {
        let Some(Down {
            mut app,
            mut integration,
        }) = self.down.take()
        else {
            return Ok(());
        };
        // The storage goes from the bare integration to the new one; the bare context is dropped with the old integration
        let storage = integration.frame.storage.take();
        drop(integration);
        let egui_ctx = winit_integration::create_egui_context(storage.as_deref());
        let (integration, shared) = self.build_ui(egui_ctx.clone(), event_loop, storage, None)?;
        // Fonts, theme, icons and wakers go onto the new context
        app.ui_built(&egui_ctx);
        self.running = Some(WgpuWinitRunning {
            integration,
            app,
            shared,
            pending_deltas: Default::default(),
            lifecycle_on: true,
        });
        Ok(())
    }

    /// Drops the UI stack and keeps the app (the action `Teardown`). The order matters and each step has its reason:
    /// 1. the windows go first, so no surface is drawn on while the GPU is dropped;
    /// 2. the painter is told to destroy, then dropped with its surfaces, device, queue, adapter and instance;
    /// 3. the app lets go of what holds the context (window contents, thumbnails, wakers, the mapped font);
    /// 4. the context is dropped with the integration, taking fonts, textures and loaders with it;
    /// 5. a bare context takes its place, so `App::logic` still has one to read.
    fn tear_down(&mut self) {
        let Some(running) = self.running.take() else {
            return;
        };
        let wake = self.loop_waker();
        let mut running = running;
        // The app is taken out of the stack that drops (it implements `Drop`, so it cannot be taken apart): a placeholder stays
        let mut app: Box<dyn 'app + App> = core::mem::replace(&mut running.app, Box::new(DroppedApp));
        {
            let mut shared = running.shared.borrow_mut();
            // Where the root window was and how big, for the next one
            if let Some(root) = shared.viewports.get(&ViewportId::ROOT) {
                let mut builder = root.builder.clone();
                if let Some(inner) = root.info.inner_rect {
                    builder = builder.with_inner_size(inner.size());
                }
                if let Some(outer) = root.info.outer_rect {
                    builder = builder.with_position(outer.min);
                }
                self.root_builder = Some(builder.with_visible(false));
            }
            // 1. The windows: each viewport drops its window and its egui state
            shared.viewports.clear();
            shared.viewport_from_window.clear();
            // 2. The painter (a no-op of egui-wgpu today, and the step that its API names)
            shared.painter.destroy();
        }
        // 3. The app lets go of the context
        app.ui_released(&running.integration.egui_ctx, &wake);
        // The storage of the integration is kept for the next one
        let storage = running.integration.frame.storage.take();
        // 2. (continued) The painter is dropped with the shared state: surfaces, device, queue, adapter and instance
        // 4. The context goes with the integration; the placeholder app goes with them
        drop(running);
        // The next stack has a device of its own
        self.gpu_noted = false;
        // 5. The bare context of the state Down
        let bare = winit_integration::create_egui_context(storage.as_deref());
        self.install_repaint_callback(&bare);
        let integration = EpiIntegration::new(
            bare,
            None,
            &self.app_name,
            &self.native_options,
            storage,
            #[cfg(feature = "glow")]
            None,
            #[cfg(feature = "glow")]
            None,
            None,
        );
        self.down = Some(Down { app, integration });
    }

    /// Runs one action of the lifecycle.
    fn run_action(&mut self, action: lifecycle::Action, event_loop: &ActiveEventLoop) -> crate::Result<()> {
        // One arm per action
        match action {
            // The three build steps run together, in the order of the list
            lifecycle::Action::CreateGpu => self.bring_up(event_loop)?,
            lifecycle::Action::BuildContext | lifecycle::Action::LoadFonts => {}
            lifecycle::Action::OpenWindows => self.open_root_window(event_loop),
            // The loop sleeps until the end of the linger by itself (`lifecycle_wake`)
            lifecycle::Action::StartLinger(_) => {}
            lifecycle::Action::Teardown => self.tear_down(),
        }
        Ok(())
    }
}

impl WinitApp for WgpuWinitApp<'_> {
    fn is_down(&self) -> bool {
        self.down.is_some()
    }

    fn lifecycle_wake(&self) -> Option<Instant> {
        // Only a linger has an end to wake for
        lifecycle::wake_at(self.lifecycle).map(|at| self.started + at)
    }

    /// ShareX K7-09: runs `App::logic` with no window: a thread woke the loop, or a timer of the app ran out.
    fn run_down_logic(&mut self, _event_loop: &ActiveEventLoop) -> crate::Result<EventResult> {
        let Some(down) = self.down.as_mut() else {
            return Ok(EventResult::Wait);
        };
        let logic = down
            .integration
            .update_logic_only(down.app.as_mut(), egui::RawInput::default());
        // A quit of the app closes the root window of the commands; there is none, so the app ends here
        let quit = logic
            .viewport_commands
            .get(&ViewportId::ROOT)
            .is_some_and(|commands| commands.contains(&egui::ViewportCommand::Close));
        if quit || down.integration.should_close() {
            self.save_and_destroy();
            return Ok(EventResult::Exit);
        }
        Ok(EventResult::Wait)
    }

    /// ShareX K7-09: reads what the app wants and moves the UI stack: `lifecycle::step` decides, the actions run here.
    fn lifecycle(&mut self, event_loop: &ActiveEventLoop) -> crate::Result<EventResult> {
        let Some(cfg) = self.native_options.ui_lifecycle.clone() else {
            return Ok(EventResult::Wait);
        };
        let mut result = EventResult::Wait;
        // A look can move the state more than once (built, then ready, then lingering): repeat until it settles
        for _ in 0..4 {
            // What the app says now, from whichever side holds it
            let (wanted, held, first_frame, root_open) = match (&self.running, &self.down) {
                (Some(running), _) => (
                    running.app.ui_wanted(),
                    running.app.ui_held(),
                    running.integration.first_frame_done(),
                    running.shared.borrow().viewports.contains_key(&ViewportId::ROOT),
                ),
                (None, Some(down)) => (down.app.ui_wanted(), down.app.ui_held(), false, false),
                (None, None) => return Ok(result),
            };
            self.ever_wanted |= wanted;
            // A window that is wanted needs a root window under it, whatever state the stack is in
            if wanted && self.running.is_some() && !root_open {
                self.open_root_window(event_loop);
                if let Some(window_id) = self.window_id_from_viewport_id(ViewportId::ROOT) {
                    result = EventResult::RepaintNext(window_id);
                }
            }
            // The age of the app at this look; a window that was never wanted has no linger to wait for
            let now = self.started.elapsed();
            // The event of this state, if the app's wishes call for one
            let event = match self.lifecycle {
                lifecycle::State::Down if wanted => Some(lifecycle::Event::WindowWanted),
                lifecycle::State::Down => None,
                lifecycle::State::Warming if first_frame || !wanted => Some(lifecycle::Event::WarmReady),
                lifecycle::State::Warming => None,
                lifecycle::State::Up if !wanted => Some(lifecycle::Event::LastWindowClosed),
                lifecycle::State::Up => None,
                lifecycle::State::Linger { .. } if wanted => Some(lifecycle::Event::WindowWanted),
                lifecycle::State::Linger { until } => {
                    // The stack that start-up built for a window nobody ever wanted goes at once
                    let tick_at = if self.ever_wanted { now } else { until };
                    Some(lifecycle::Event::Tick { held }).filter(|_| tick_at >= until)
                }
            };
            let Some(event) = event else { break };
            let before = self.lifecycle;
            let tick_now = if matches!(event, lifecycle::Event::Tick { .. }) && !self.ever_wanted {
                // The linger of a window never wanted counts as over
                lifecycle::wake_at(before).unwrap_or(now).max(now)
            } else {
                now
            };
            let (state, actions) = lifecycle::step_with(before, event, tick_now, cfg.linger);
            self.lifecycle = state;
            let unchanged = state == before && actions.is_empty();
            for action in actions {
                self.run_action(action, event_loop)?;
                // A window opened by the action is drawn next
                if let Some(window_id) = self.window_id_from_viewport_id(ViewportId::ROOT) {
                    result = EventResult::RepaintNext(window_id);
                }
            }
            if state != before {
                self.publish_state();
            }
            if unchanged {
                break;
            }
        }
        Ok(result)
    }

    fn egui_ctx(&self) -> Option<&egui::Context> {
        self.running.as_ref().map(|r| &r.integration.egui_ctx)
    }

    fn window(&self, window_id: WindowId) -> Option<Arc<Window>> {
        self.running
            .as_ref()
            .and_then(|r| {
                let shared = r.shared.borrow();
                let id = shared.viewport_from_window.get(&window_id)?;
                shared.viewports.get(id).map(|v| v.window.clone())
            })
            .flatten()
    }

    fn window_id_from_viewport_id(&self, id: ViewportId) -> Option<WindowId> {
        Some(
            self.running
                .as_ref()?
                .shared
                .borrow()
                .viewports
                .get(&id)?
                .window
                .as_ref()?
                .id(),
        )
    }

    fn save(&mut self) {
        log::debug!("WinitApp::save called");
        if let Some(running) = self.running.as_mut() {
            running.save();
        }
    }

    fn save_and_destroy(&mut self) {
        if let Some(mut running) = self.running.take() {
            running.save_and_destroy();
        // ShareX K7-09: an app that is Down ends too, with the same calls
        } else if let Some(mut down) = self.down.take() {
            down.integration.egui_ctx.on_exit();
            down.integration.save(down.app.as_mut(), None);
            #[cfg(feature = "glow")]
            down.app.on_exit(None);
            #[cfg(not(feature = "glow"))]
            down.app.on_exit();
        }
    }

    fn run_ui_and_paint(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        mode: PassMode,
    ) -> Result<EventResult> {
        self.initialized_all_windows(event_loop);

        if let Some(running) = &mut self.running {
            running.run_ui_and_paint(window_id, event_loop, mode)
        } else {
            Ok(EventResult::Wait)
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) -> crate::Result<EventResult> {
        log::debug!("Event::Resumed");

        let running = if let Some(running) = &self.running {
            #[cfg(target_os = "android")]
            self.recreate_window(event_loop, running);
            running
        } else {
            let storage = if let Some(file) = &self.native_options.persistence_path {
                epi_integration::create_storage_with_file(file)
            } else {
                epi_integration::create_storage(
                    self.native_options
                        .viewport
                        .app_id
                        .as_ref()
                        .unwrap_or(&self.app_name),
                )
            };
            let egui_ctx = self
                .egui_ctx
                .take()
                .unwrap_or_else(|| winit_integration::create_egui_context(storage.as_deref()));
            let (window, builder) = create_window(
                &egui_ctx,
                event_loop,
                storage.as_deref(),
                &mut self.native_options,
            )?;
            self.init_run_state(egui_ctx, event_loop, storage, window, builder)?
        };

        let viewport = &running.shared.borrow().viewports[&ViewportId::ROOT];
        if let Some(window) = &viewport.window {
            Ok(EventResult::RepaintNow(window.id()))
        } else {
            Ok(EventResult::Wait)
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) -> crate::Result<EventResult> {
        #[cfg(target_os = "android")]
        self.drop_window()?;
        Ok(EventResult::Save)
    }

    fn device_event(
        &mut self,
        _: &ActiveEventLoop,
        _: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) -> crate::Result<EventResult> {
        if let winit::event::DeviceEvent::MouseMotion { delta } = event
            && let Some(running) = &mut self.running
        {
            // `MouseMotion` is not associated with any window, so we deliver it to
            // the viewport that has the pointer (or an ongoing drag), preferring the focused one.
            // We don't require that viewport to have focus, since another viewport may have stolen it
            // (e.g. on Wayland, where focus-stealing prevention can refuse `ViewportCommand::Focus`).
            let mut shared = running.shared.borrow_mut();
            let focused_viewport = shared.focused_viewport;
            let viewports = &mut shared.viewports;
            if let Some(window_id) = focused_viewport
                .and_then(|id| viewports.get_mut(&id))
                .and_then(|viewport| viewport.on_mouse_motion(delta))
                .or_else(|| {
                    viewports
                        .values_mut()
                        .find_map(|viewport| viewport.on_mouse_motion(delta))
                })
            {
                return Ok(EventResult::RepaintNext(window_id));
            }
        }

        Ok(EventResult::Wait)
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: winit::event::WindowEvent,
    ) -> crate::Result<EventResult> {
        self.initialized_all_windows(event_loop);

        if let Some(running) = &mut self.running {
            Ok(running.on_window_event(window_id, &event))
        // ShareX K7-09: a window of the dropped stack may still report (`Destroyed`, a focus change): nothing ends
        } else if self.down.is_some() {
            Ok(EventResult::Wait)
        } else {
            // running is removed to get ready for exiting
            Ok(EventResult::Exit)
        }
    }

    #[cfg(feature = "accesskit")]
    fn on_accesskit_event(&mut self, event: accesskit_winit::Event) -> crate::Result<EventResult> {
        if let Some(running) = &mut self.running {
            let mut shared_lock = running.shared.borrow_mut();
            let SharedState {
                viewport_from_window,
                viewports,
                ..
            } = &mut *shared_lock;
            if let Some(viewport) = viewport_from_window
                .get(&event.window_id)
                .and_then(|id| viewports.get_mut(id))
                && let Some(egui_winit) = &mut viewport.egui_winit
            {
                return Ok(winit_integration::on_accesskit_window_event(
                    egui_winit,
                    event.window_id,
                    &event.window_event,
                ));
            }
        }

        Ok(EventResult::Wait)
    }
}

impl WgpuWinitRunning<'_> {
    /// Saves the application state
    fn save(&mut self) {
        let shared = self.shared.borrow();
        // This is done because of the "save on suspend" logic on Android. Once the application is suspended, there is no window associated to it.
        let window = if let Some(Viewport { window, .. }) = shared.viewports.get(&ViewportId::ROOT) {
            window.as_deref()
        } else {
            None
        };
        self.integration.save(self.app.as_mut(), window);
    }

    fn save_and_destroy(&mut self) {
        profiling::function_scope!();

        self.integration.egui_ctx.on_exit();
        self.save();

        #[cfg(feature = "glow")]
        self.app.on_exit(None);

        #[cfg(not(feature = "glow"))]
        self.app.on_exit();

        let mut shared = self.shared.borrow_mut();
        shared.painter.destroy();
    }

    /// This is called both for the root viewport, and all deferred viewports.
    fn run_ui_and_paint(
        &mut self,
        window_id: WindowId,
        event_loop: &ActiveEventLoop,
        mode: PassMode,
    ) -> Result<EventResult> {
        profiling::function_scope!();

        let Some(viewport_id) = self.shared.borrow().viewport_from_window.get(&window_id).copied() else {
            return Ok(EventResult::Wait);
        };

        profiling::finish_frame!();

        let Self {
            app,
            integration,
            shared,
            pending_deltas,
            lifecycle_on,
        } = self;
        let lifecycle_on = *lifecycle_on;

        let mut frame_timer = crate::stopwatch::Stopwatch::new();
        frame_timer.start();

        let (viewport_ui_cb, raw_input, is_visible, show_ui) = {
            profiling::scope!("Prepare");
            let mut shared_lock = shared.borrow_mut();

            let SharedState {
                viewports, painter, ..
            } = &mut *shared_lock;

            if viewport_id != ViewportId::ROOT {
                let Some(viewport) = viewports.get(&viewport_id) else {
                    return Ok(EventResult::Wait);
                };

                if viewport.viewport_ui_cb.is_none() {
                    // This will only happen if this is an immediate viewport.
                    // That means that the viewport cannot be rendered by itself and needs his parent to be rendered.
                    if let Some(viewport) = viewports.get(&viewport.ids.parent)
                        && let Some(window) = viewport.window.as_ref()
                    {
                        return Ok(EventResult::RepaintNext(window.id()));
                    }
                    return Ok(EventResult::Wait);
                }
            }

            let Some(viewport) = viewports.get_mut(&viewport_id) else {
                return Ok(EventResult::Wait);
            };

            let Viewport {
                viewport_ui_cb,
                window,
                egui_winit,
                info,
                #[cfg(target_os = "linux")]
                held,
                ..
            } = viewport;

            let viewport_ui_cb = viewport_ui_cb.clone();

            let Some(window) = window else {
                return Ok(EventResult::Wait);
            };
            egui_winit::update_viewport_info(info, &integration.egui_ctx, window, false);
            // ShareX: the system tells no title
            #[cfg(target_os = "linux")]
            {
                info.title = held.title(info.title.take());
            }

            // A hidden window is not painted, since nothing would be shown — unless someone
            // wants the pixels anyway, e.g. to screenshot an app that is in the background:
            let is_visible = viewport.info.visible().unwrap_or(true)
                || viewport
                    .actions_requested
                    .iter()
                    .any(egui_winit::ActionRequested::wants_paint);

            {
                profiling::scope!("set_window");
                pollster::block_on(painter.set_window(viewport_id, Some(Arc::clone(window))))?;
            }

            let Some(egui_winit) = egui_winit.as_mut() else {
                return Ok(EventResult::Wait);
            };
            let mut raw_input = egui_winit.take_egui_input(window);

            let show_ui = mode == PassMode::Full
                && (is_visible || is_viewport_or_descendant_visible(viewports, viewport_id));

            integration.pre_update();

            raw_input.time = Some(integration.beginning.elapsed().as_secs_f64());
            raw_input.viewports = viewports
                .iter()
                .map(|(id, viewport)| (*id, viewport.info.clone()))
                .collect();

            (viewport_ui_cb, raw_input, is_visible, show_ui)
        };

        if !show_ui {
            // Nothing will be shown, so we run no egui pass at all.
            // That way all ui state is left untouched, and is still there
            // when this viewport becomes visible again.
            let is_root_viewport = viewport_ui_cb.is_none();
            if is_root_viewport {
                // The app logic keeps ticking, so it can e.g. ask to be shown again:
                let egui::LogicOutput {
                    platform_output,
                    viewport_commands,
                } = integration.update_logic_only(app.as_mut(), raw_input);

                let mut shared_mut = shared.borrow_mut();
                let SharedState { viewports, .. } = &mut *shared_mut;

                if let Some(viewport) = viewports.get_mut(&viewport_id) {
                    viewport.info.events.clear(); // they should have been processed
                    if let Viewport {
                        window: Some(window),
                        egui_winit: Some(egui_winit),
                        ..
                    } = viewport
                    {
                        egui_winit.handle_platform_output_with_event_loop(
                            window,
                            event_loop,
                            platform_output,
                        );
                    }
                }

                for (id, commands) in viewport_commands {
                    if let Some(viewport) = viewports.get_mut(&id) {
                        viewport.process_commands(&integration.egui_ctx, commands);
                    }
                }
            }

            sleep_if_invisible_or_minimized(
                shared
                    .borrow()
                    .viewports
                    .get(&viewport_id)
                    .and_then(|viewport| viewport.window.as_deref()),
            );

            return Ok(if integration.should_close() {
                EventResult::CloseRequested
            } else {
                EventResult::Wait
            });
        }

        // ------------------------------------------------------------

        // Runs the update, which could call immediate viewports,
        // so make sure we hold no locks here!
        let full_output = integration.update(app.as_mut(), viewport_ui_cb.as_deref(), raw_input);

        // ------------------------------------------------------------

        let mut shared_mut = shared.borrow_mut();

        let SharedState {
            egui_ctx,
            viewports,
            painter,
            viewport_from_window,
            ..
        } = &mut *shared_mut;

        let FullOutput {
            platform_output,
            textures_delta,
            shapes,
            pixels_per_point,
            viewport_output,
        } = full_output;

        pending_deltas.append(textures_delta);

        remove_viewports_not_in(viewports, painter, viewport_from_window, &viewport_output);

        // Synchronization between the integration layer and the painter layer
        if let Some(surface_config) = integration.frame.wgpu_surface_config {
            painter.set_surface_config(surface_config);
        }

        let Some(viewport) = viewports.get_mut(&viewport_id) else {
            return Ok(EventResult::Wait);
        };

        viewport.info.events.clear(); // they should have been processed

        let Viewport {
            builder,
            window: Some(window),
            egui_winit: Some(egui_winit),
            ..
        } = viewport
        else {
            return Ok(EventResult::Wait);
        };

        egui_winit.handle_platform_output_with_event_loop(window, event_loop, platform_output);

        let vsync_secs = if is_visible {
            let clipped_primitives = egui_ctx.tessellate(shapes, pixels_per_point);

            let mut screenshot_commands = vec![];
            viewport.actions_requested.retain(|cmd| {
                if let ActionRequested::Screenshot(callback) = cmd {
                    screenshot_commands.push(callback.clone());
                    false
                } else {
                    true
                }
            });
            let vsync_secs = painter.paint_and_update_textures(
                viewport_id,
                pixels_per_point,
                clear_color_of(
                    builder.transparent == Some(true),
                    app.clear_color(&egui_ctx.global_style().visuals),
                ),
                &clipped_primitives,
                pending_deltas,
                screenshot_commands,
                window,
            );

            for action in viewport.actions_requested.drain(..) {
                match action {
                    ActionRequested::Screenshot { .. } | ActionRequested::PaintWhileHidden => {
                        // Screenshots were handled above, and painting this frame is all that
                        // `PaintWhileHidden` asked for.
                    }
                    ActionRequested::Cut => {
                        egui_winit.egui_input_mut().events.push(egui::Event::Cut);
                    }
                    ActionRequested::Copy => {
                        egui_winit.egui_input_mut().events.push(egui::Event::Copy);
                    }
                    ActionRequested::Paste => {
                        if let Some(contents) = egui_winit.clipboard_text() {
                            let contents = contents.replace("\r\n", "\n");
                            if !contents.is_empty() {
                                egui_winit
                                    .egui_input_mut()
                                    .events
                                    .push(egui::Event::Paste(contents));
                            }
                        } else if let Some(image) = egui_winit.clipboard_image() {
                            egui_winit
                                .egui_input_mut()
                                .events
                                .push(egui::Event::PasteImage(std::sync::Arc::new(image)));
                        }
                    }
                }
            }

            // ShareX K7-09: with the lifecycle on, a root window nobody wants on screen (the parent of a toast) stays hidden
            if lifecycle_on && !app.ui_shows_root() {
                integration.keep_hidden_after_first_frame();
            } else {
                integration.post_rendering(window);
            }

            vsync_secs
        } else {
            0.0
        };

        let active_viewports_ids: ViewportIdSet = viewport_output.keys().copied().collect();

        handle_viewport_output(
            &integration.egui_ctx,
            &viewport_output,
            viewports,
            painter,
            viewport_from_window,
        );

        // Prune dead viewports:
        viewports.retain(|id, _| active_viewports_ids.contains(id));
        viewport_from_window.retain(|_, id| active_viewports_ids.contains(id));
        painter.gc_viewports(&active_viewports_ids);

        let window = viewport_from_window
            .get(&window_id)
            .and_then(|id| viewports.get(id))
            .and_then(|vp| vp.window.as_ref());

        integration.report_frame_time(frame_timer.total_time_sec() - vsync_secs); // don't count auto-save time as part of regular frame time

        let window_for_autosave = if viewport_id == ViewportId::ROOT {
            window.map(|window| window.as_ref())
        } else {
            None
        };
        integration.maybe_autosave(app.as_mut(), window_for_autosave);

        sleep_if_invisible_or_minimized(window.map(|window| window.as_ref()));

        if integration.should_close() {
            Ok(EventResult::CloseRequested)
        } else {
            Ok(EventResult::Wait)
        }
    }

    fn on_window_event(&mut self, window_id: WindowId, event: &winit::event::WindowEvent) -> EventResult {
        let Self {
            integration, shared, ..
        } = self;
        let mut shared = shared.borrow_mut();

        let viewport_id = shared.viewport_from_window.get(&window_id).copied();

        // On Windows, if a window is resized by the user, it should repaint synchronously, inside the
        // event handler. If this is not done, the compositor will assume that the window does not want
        // to redraw and continue ahead.
        //
        // In eframe's case, that causes the window to rapidly flicker, as it struggles to deliver
        // new frames to the compositor in time. The flickering is technically glutin or glow's fault, but we should be responding properly
        // to resizes anyway, as doing so avoids dropping frames.
        //
        // See: https://github.com/emilk/egui/issues/903
        let mut repaint_asap = false;

        // On MacOS the asap repaint is not enough. The drawn frames must be synchronized with
        // the CoreAnimation transactions driving the window resize process.
        //
        // Thus, Painter, responsible for wgpu surfaces and their resize, has to be notified of the
        // resize lifecycle, yet winit does not provide any events for that. To work around,
        // the last resized viewport is tracked until a later event outside the live resize stream
        // is received.
        //
        // AppKit can emit `Moved` events during top/left live resize because the window origin
        // changes along with the content size. Treat those as part of live resize on macOS.
        //
        // See: https://github.com/emilk/egui/issues/903
        let event_keeps_resize_active = matches!(event, winit::event::WindowEvent::Resized(_))
            || (cfg!(target_os = "macos") && matches!(event, winit::event::WindowEvent::Moved(_)));

        if !event_keeps_resize_active
            && let Some(id) = viewport_id
            && shared.resized_viewport == viewport_id
        {
            shared.painter.on_window_resize_state_change(id, false);
            shared.resized_viewport = None;
        }

        match event {
            winit::event::WindowEvent::Focused(focused) => {
                let focused = if cfg!(target_os = "macos")
                    && let Some(viewport_id) = viewport_id
                    && let Some(viewport) = shared.viewports.get(&viewport_id)
                    && let Some(window) = &viewport.window
                {
                    // TODO(emilk): remove this work-around once we update winit
                    // https://github.com/rust-windowing/winit/issues/4371
                    // https://github.com/emilk/egui/issues/7588
                    window.has_focus()
                } else {
                    *focused
                };

                shared.focused_viewport = focused.then_some(viewport_id).flatten();
            }

            // The reply to `Frame::request_activation_token`. Hold it for the app
            // to take, and repaint: a token is short-lived and single-use, so an
            // idle app must not have to wait for an unrelated event to notice it.
            winit::event::WindowEvent::ActivationTokenDone { token, .. } => {
                integration.frame.activation_token = Some(token.clone().into_raw());
                if let Some(viewport_id) = viewport_id {
                    integration.egui_ctx.request_repaint_of(viewport_id);
                } else {
                    integration.egui_ctx.request_repaint();
                }
            }

            winit::event::WindowEvent::Resized(physical_size) => {
                // The event can be stale: winit buffers events emitted while we create and set up
                // the window (e.g. maximize it), so it can arrive after the window has changed size again.
                let physical_size = viewport_id
                    .and_then(|id| shared.viewports.get(&id))
                    .and_then(|viewport| viewport.window.as_ref())
                    .map_or(*physical_size, |window| window.inner_size());

                // Resize with 0 width and height is used by winit to signal a minimize event on Windows.
                // See: https://github.com/rust-windowing/winit/issues/208
                // This solves an issue where the app would panic when minimizing on Windows.
                if let Some(id) = viewport_id
                    && let (Some(width), Some(height)) = (
                        NonZeroU32::new(physical_size.width),
                        NonZeroU32::new(physical_size.height),
                    )
                {
                    if shared.resized_viewport != viewport_id {
                        shared.resized_viewport = viewport_id;
                        shared.painter.on_window_resize_state_change(id, true);
                    }
                    shared.painter.on_window_resized(id, width, height);
                    repaint_asap = true;
                }
            }

            winit::event::WindowEvent::Occluded(is_occluded) => {
                if let Some(viewport_id) = viewport_id
                    && let Some(viewport) = shared.viewports.get_mut(&viewport_id)
                {
                    viewport.info.occluded = Some(*is_occluded);
                }
            }

            winit::event::WindowEvent::CloseRequested => {
                if viewport_id == Some(ViewportId::ROOT) && integration.should_close() {
                    log::debug!("Received WindowEvent::CloseRequested for main viewport - shutting down.");
                    return EventResult::CloseRequested;
                }

                log::debug!("Received WindowEvent::CloseRequested for viewport {viewport_id:?}");

                if let Some(viewport_id) = viewport_id
                    && let Some(viewport) = shared.viewports.get_mut(&viewport_id)
                {
                    // Tell viewport it should close:
                    viewport.info.events.push(egui::ViewportEvent::Close);

                    // We may need to repaint both us and our parent to close the window,
                    // and perhaps twice (once to notice the close-event, once again to enforce it).
                    // `request_repaint_of` does a double-repaint though:
                    integration.egui_ctx.request_repaint_of(viewport_id);
                    integration.egui_ctx.request_repaint_of(viewport.ids.parent);
                }
            }

            _ => {}
        }

        let event_response = viewport_id
            .and_then(|viewport_id| {
                let viewport = shared.viewports.get_mut(&viewport_id)?;
                Some(integration.on_window_event(
                    viewport.window.as_deref()?,
                    viewport.egui_winit.as_mut()?,
                    event,
                ))
            })
            .unwrap_or_default();

        if integration.should_close() {
            EventResult::CloseRequested
        } else if event_response.repaint {
            if repaint_asap {
                EventResult::RepaintNow(window_id)
            } else {
                EventResult::RepaintNext(window_id)
            }
        } else {
            EventResult::Wait
        }
    }
}

impl Viewport {
    /// Forward raw mouse motion to egui.
    ///
    /// Returns the window to repaint if the event was used.
    fn on_mouse_motion(&mut self, delta: (f64, f64)) -> Option<winit::window::WindowId> {
        let window = self.window.as_ref()?;
        let egui_winit = self.egui_winit.as_mut()?;
        egui_winit.on_mouse_motion(delta).then(|| window.id())
    }

    /// Apply the commands, or defer them until we have a window.
    fn process_commands(&mut self, egui_ctx: &egui::Context, mut commands: Vec<egui::ViewportCommand>) {
        self.deferred_commands.append(&mut commands);

        if let Some(window) = self.window.as_ref() {
            let commands = core::mem::take(&mut self.deferred_commands);
            // ShareX: X11 forgets the place and the level of a hidden window (Wayland has neither)
            #[cfg(target_os = "linux")]
            let commands = self
                .held
                .repeat_when_shown(window.is_visible() == Some(false), commands);
            egui_winit::process_viewport_commands(
                egui_ctx,
                &mut self.info,
                commands,
                window,
                &mut self.actions_requested,
            );
        }
    }

    /// Create winit window, if needed.
    fn initialize_window(
        &mut self,
        event_loop: &ActiveEventLoop,
        egui_ctx: &egui::Context,
        windows_id: &mut HashMap<WindowId, ViewportId>,
        painter: &mut egui_wgpu::winit::Painter,
        clipboard_shortcuts: bool,
    ) {
        if self.window.is_some() {
            return; // we already have one
        }

        profiling::function_scope!();

        let viewport_id = self.ids.this;

        match egui_winit::create_window(egui_ctx, event_loop, &self.builder) {
            Ok(window) => {
                windows_id.insert(window.id(), viewport_id);

                let window = Arc::new(window);

                if let Err(err) =
                    pollster::block_on(painter.set_window(viewport_id, Some(Arc::clone(&window))))
                {
                    log::error!("on set_window: viewport_id {viewport_id:?} {err}");
                }

                let mut egui_winit = egui_winit::State::new(
                    egui_ctx.clone(),
                    viewport_id,
                    event_loop,
                    Some(window.scale_factor() as f32),
                    event_loop.system_theme(),
                    painter.max_texture_side(),
                );
                egui_winit.set_clipboard_shortcuts(clipboard_shortcuts);
                self.egui_winit = Some(egui_winit);

                egui_winit::update_viewport_info(&mut self.info, egui_ctx, &window, true);
                // ShareX: a new window has the title of its builder
                #[cfg(target_os = "linux")]
                {
                    self.held.set_title(self.builder.title.clone());
                    self.info.title = self.held.title(self.info.title.take());
                }
                self.window = Some(window);
            }
            Err(err) => {
                log::error!("Failed to create window: {err}");
            }
        }
    }
}

fn create_window(
    egui_ctx: &egui::Context,
    event_loop: &ActiveEventLoop,
    storage: Option<&dyn Storage>,
    native_options: &mut NativeOptions,
) -> Result<(Window, ViewportBuilder), winit::error::OsError> {
    profiling::function_scope!();

    let mut window_settings = epi_integration::load_window_settings(storage);
    let viewport_builder = epi_integration::viewport_builder(
        egui_ctx.zoom_factor(),
        event_loop,
        native_options,
        &mut window_settings,
    )
    .with_visible(false); // Start hidden until we render the first frame to fix white flash on startup (https://github.com/emilk/egui/pull/3631)

    let window = egui_winit::create_window(egui_ctx, event_loop, &viewport_builder)?;
    epi_integration::apply_window_settings(&window, window_settings);
    Ok((window, viewport_builder))
}

/// Is this viewport, or any of its (transitive) descendant viewports, visible?
///
/// Immediate viewports are rendered inline while their parent's UI runs, so even
/// if this viewport's window is occluded or minimized we must still run its UI to
/// give any visible descendant a chance to be painted.
fn is_viewport_or_descendant_visible(viewports: &Viewports, viewport_id: ViewportId) -> bool {
    let Some(viewport) = viewports.get(&viewport_id) else {
        return false;
    };
    if viewport.info.visible().unwrap_or(true) {
        return true;
    }
    viewports.values().any(|child| {
        child.ids.parent == viewport_id
            && child.ids.this != viewport_id
            && is_viewport_or_descendant_visible(viewports, child.ids.this)
    })
}

fn render_immediate_viewport(
    beginning: Instant,
    shared: &RefCell<SharedState>,
    immediate_viewport: ImmediateViewport<'_>,
) {
    profiling::function_scope!();

    let ImmediateViewport {
        ids,
        builder,
        mut viewport_ui_cb,
    } = immediate_viewport;

    let input = {
        let SharedState {
            egui_ctx,
            viewports,
            painter,
            viewport_from_window,
            clipboard_shortcuts,
            ..
        } = &mut *shared.borrow_mut();

        let viewport =
            initialize_or_update_viewport(viewports, ids, ViewportClass::Immediate, builder, None, painter);
        if viewport.window.is_none() {
            event_loop_context::with_current_event_loop(|event_loop| {
                viewport.initialize_window(
                    event_loop,
                    egui_ctx,
                    viewport_from_window,
                    painter,
                    *clipboard_shortcuts,
                );
            });
        }

        let (Some(window), Some(egui_winit)) = (&viewport.window, &mut viewport.egui_winit) else {
            return;
        };
        egui_winit::update_viewport_info(&mut viewport.info, egui_ctx, window, false);
        // ShareX: the system tells no title
        #[cfg(target_os = "linux")]
        {
            viewport.info.title = viewport.held.title(viewport.info.title.take());
        }

        let mut input = egui_winit.take_egui_input(window);
        input.viewports = viewports
            .iter()
            .map(|(id, viewport)| (*id, viewport.info.clone()))
            .collect();
        input.time = Some(beginning.elapsed().as_secs_f64());
        input
    };

    let egui_ctx = shared.borrow().egui_ctx.clone();

    // ------------------------------------------

    // Run the user code, which could re-entrantly call this function again (!).
    // Make sure no locks are held during this call.
    let egui::FullOutput {
        platform_output,
        textures_delta,
        shapes,
        pixels_per_point,
        viewport_output,
    } = egui_ctx.run_ui(input, |ui| {
        viewport_ui_cb(ui);
    });

    // ------------------------------------------

    let mut shared_mut = shared.borrow_mut();
    let SharedState {
        viewports,
        painter,
        viewport_from_window,
        ..
    } = &mut *shared_mut;

    let Some(viewport) = viewports.get_mut(&ids.this) else {
        warn!("Viewport disappeared unexpectedly!");
        return;
    };
    viewport.pending_delta.append(textures_delta);

    viewport.info.events.clear(); // they should have been processed
    let (Some(egui_winit), Some(window)) = (&mut viewport.egui_winit, &viewport.window) else {
        return;
    };

    {
        profiling::scope!("set_window");
        if let Err(err) = pollster::block_on(painter.set_window(ids.this, Some(Arc::clone(window)))) {
            log::error!(
                "when rendering viewport_id={:?}, set_window Error {err}",
                ids.this
            );
        }
    }

    let clipped_primitives = egui_ctx.tessellate(shapes, pixels_per_point);
    painter.paint_and_update_textures(
        ids.this,
        pixels_per_point,
        [0.0, 0.0, 0.0, 0.0],
        &clipped_primitives,
        &mut viewport.pending_delta,
        vec![],
        window,
    );

    egui_winit.handle_platform_output(window, platform_output);

    handle_viewport_output(
        &egui_ctx,
        &viewport_output,
        viewports,
        painter,
        viewport_from_window,
    );
}

pub(crate) fn remove_viewports_not_in(
    viewports: &mut Viewports,
    painter: &mut egui_wgpu::winit::Painter,
    viewport_from_window: &mut HashMap<WindowId, ViewportId>,
    viewport_output: &OrderedViewportIdMap<ViewportOutput>,
) {
    let active_viewports_ids: ViewportIdSet = viewport_output.keys().copied().collect();

    // Prune dead viewports:
    viewports.retain(|id, _| active_viewports_ids.contains(id));
    viewport_from_window.retain(|_, id| active_viewports_ids.contains(id));
    painter.gc_viewports(&active_viewports_ids);
}

/// Add new viewports, and update existing ones:
fn handle_viewport_output(
    egui_ctx: &egui::Context,
    viewport_output: &OrderedViewportIdMap<ViewportOutput>,
    viewports: &mut Viewports,
    painter: &mut egui_wgpu::winit::Painter,
    viewport_from_window: &mut HashMap<WindowId, ViewportId>,
) {
    for (
        viewport_id,
        ViewportOutput {
            parent,
            class,
            builder,
            viewport_ui_cb,
            commands,
            repaint_delay: _, // ignored - we listened to the repaint callback instead
        },
    ) in viewport_output.clone()
    {
        let ids = ViewportIdPair::from_self_and_parent(viewport_id, parent);

        let viewport = initialize_or_update_viewport(viewports, ids, class, builder, viewport_ui_cb, painter);

        let old_inner_size = viewport.window.as_ref().map(|window| window.inner_size());

        viewport.process_commands(egui_ctx, commands);

        // For Wayland : https://github.com/emilk/egui/issues/4196
        if cfg!(target_os = "linux")
            && let Some(window) = viewport.window.as_ref()
            && let Some(old_inner_size) = old_inner_size
        {
            let new_inner_size = window.inner_size();
            if new_inner_size != old_inner_size
                && let (Some(width), Some(height)) = (
                    NonZeroU32::new(new_inner_size.width),
                    NonZeroU32::new(new_inner_size.height),
                )
            {
                painter.on_window_resized(viewport_id, width, height);
            }
        }
    }

    remove_viewports_not_in(viewports, painter, viewport_from_window, viewport_output);
}

fn initialize_or_update_viewport<'a>(
    viewports: &'a mut Viewports,
    ids: ViewportIdPair,
    class: ViewportClass,
    mut builder: ViewportBuilder,
    viewport_ui_cb: Option<Arc<dyn Fn(&mut egui::Ui) + Send + Sync>>,
    painter: &mut egui_wgpu::winit::Painter,
) -> &'a mut Viewport {
    use std::collections::btree_map::Entry;

    profiling::function_scope!();

    if builder.icon.is_none() {
        // Inherit icon from parent
        builder.icon = viewports
            .get_mut(&ids.parent)
            .and_then(|vp| vp.builder.icon.clone());
    }

    match viewports.entry(ids.this) {
        Entry::Vacant(entry) => {
            // New viewport:
            log::debug!("Creating new viewport {:?} ({:?})", ids.this, builder.title);
            entry.insert(Viewport {
                ids,
                class,
                #[cfg(target_os = "linux")]
                held: crate::plan::HeldState::with_level(builder.window_level),
                builder,
                deferred_commands: vec![],
                info: Default::default(),
                actions_requested: Vec::new(),
                viewport_ui_cb,
                window: None,
                egui_winit: None,
                pending_delta: Default::default(),
            })
        }

        Entry::Occupied(mut entry) => {
            // Patch an existing viewport:
            let viewport = entry.get_mut();

            viewport.class = class;
            viewport.ids.parent = ids.parent;
            viewport.viewport_ui_cb = viewport_ui_cb;

            let (mut delta_commands, recreate) = viewport.builder.patch(builder);

            if recreate {
                log::debug!(
                    "Recreating window for viewport {:?} ({:?})",
                    ids.this,
                    viewport.builder.title
                );
                viewport.window = None;
                viewport.egui_winit = None;
                if let Err(err) = pollster::block_on(painter.set_window(viewport.ids.this, None)) {
                    log::error!(
                        "when rendering viewport_id={:?}, set_window Error {err}",
                        viewport.ids.this
                    );
                }
            }

            viewport.deferred_commands.append(&mut delta_commands);

            entry.into_mut()
        }
    }
}

/// What a window is cleared with: nothing when it is see-through, otherwise the opaque colour of the app, because every
/// surface is composed with its alpha.
fn clear_color_of(transparent: bool, color: [f32; 4]) -> [f32; 4] {
    // Premultiplied zero lets everything behind the window through
    if transparent {
        [0.0; 4]
    } else {
        [color[0], color[1], color[2], 1.0]
    }
}
