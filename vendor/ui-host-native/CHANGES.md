# Changes against eframe 0.37.0 + F7-01 (`PATCH.md`)

- K7-08: renamed (package `sx-ui-host-native`, library `sx_ui_host_native`).
- K7-08: `src/plan.rs` is new (the pure table of repaint times, tests in `crates/ui-host/tests/plan.rs`), and `src/native/run.rs` keeps
  its repaint times in it instead of a `HashMap` (`request`, `take_due`, `pull_earlier`, `next`); nothing else in the loop changed.
- K7-08: formatted with the repository's `rustfmt.toml` (`cargo fmt --all` reaches this crate because `crates/ui-host` depends on
  it by path). Only whitespace.
- K7-09: `src/lifecycle.rs` is new (the pure `step(state, event, now)` of the UI stack: Down, Warming, Up, Linger; tests in
  `crates/ui-host/tests/lifecycle.rs`).
- K7-09: `src/epi.rs`: `NativeOptions::ui_lifecycle` (`UiLifecycle { linger, observer, gpu_created }`, `None` keeps eframe's
  behaviour: the root window and the GPU live as long as the process); the `App` trait gets default methods `ui_wanted`,
  `ui_shows_root`, `ui_held`, `ui_released(ctx, wake)`, `ui_built(ctx)`; `LoopWaker` is the handle a thread holds to reach the loop
  while no context exists.
- K7-09: `src/native/wgpu_integration.rs`: `init_run_state` is split (`build_ui`, `install_repaint_callback`, `loop_waker`), and the
  app has `bring_up` (a new egui context, new window, new GPU), `tear_down` (windows, `Painter::destroy`, surfaces, device, queue,
  adapter, instance and the context are dropped; a bare context and a window-less integration stay, so the app's logic still
  runs), `lifecycle()` (reads `ui_wanted`/`ui_held`, runs `step`) and `run_down_logic` (one logic pass without a window).
- K7-09: `src/native/run.rs`: `UserEvent::Wake { when }` (a wake from a thread while Down, or a delayed one while Up), a due Down tick,
  and the lifecycle look at the start of `check_redraw_requests`; `src/native/epi_integration.rs`: `EpiIntegration::new` takes
  `Option<&Arc<Window>>`; `src/native/winit_integration.rs`: the `WinitApp` trait gets default `lifecycle`, `is_down`,
  `run_down_logic`, `lifecycle_wake`.
- v8 K-08: `src/native/wgpu_integration.rs`: the painter allows see-through surfaces for every window (eframe takes the flag of the root
  window), and `clear_color_of` clears a window with `transparent` to nothing and any other to the opaque colour. Without it the frame
  of the recorder was an opaque black panel over the recorded region.
- v8 C-02: `src/native/run.rs`: `new_events` sets the event loop like the other handlers. A timer that woke the loop painted the invisible root
  window without it, so the capture overlay could not be created and egui stopped the app ("the user callback was never called").
- Linux: `src/plan.rs` `HeldState`, used by `Viewport::process_commands` in `src/native/wgpu_integration.rs`: a position set while a window
  is hidden and the "stay above the others" level are sent again right after the window is shown. X11 window managers place a window when
  it appears and ignore the level of a hidden one; without this every notification appeared in the top-left corner, and notifications,
  pinned pictures and the recording bar went behind the next window that was clicked.
- Linux: `src/plan.rs` `HeldState::title`, used by the same file: a window's title set last is what the app reads back, because winit
  always tells an empty one on Linux. The windows compare it with the title they want; without this each open one set its title on
  every frame and the app never stopped drawing.
- Linux: `src/drivers.rs` (pure, tests in `crates/ui-host/tests/drivers.rs`) and `src/native/painter.rs` are new: the stack starts with the
  Vulkan drivers alone and is built again with OpenGL when the first window cannot be drawn on, or is drawn in software on a computer with
  a graphics card. eframe loads both kinds, and the unused one kept 12 MB while a window was open.
