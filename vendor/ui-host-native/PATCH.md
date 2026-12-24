# eframe 0.37.0, the F7-01 change

This loop started as the published `eframe` 0.37.0 (MIT OR Apache-2.0) with this one change.

**The change** (`src/native/run.rs`, `handle_user_event`, the `UserEvent::RequestRepaint` arm): the 100 ms delay that eframe puts
on every repaint request of an invisible or minimized window (`INVISIBLE_WINDOW_REPAINT_INTERVAL`) applies only on Windows,
where upstream added it (egui issue 7776). On macOS and Linux a request is scheduled for the time it asks for.

**Why:** with the main window hidden to the tray, every wake of the UI from another thread (the hotkey sink, a finished job, a
tray click) waited 100 ms for its frame. The hotkey took 101 ms to reach the kernel, and the overlay's two later frames waited
as well (plan v7 card F7-01; measured in `docs/plan/v6/rev7/REPORT.md`).

To see every change: `diff -r vendor/ui-host-native "$(ls -d ~/.cargo/registry/src/*/eframe-0.37.0)"` (the published crate).
