# sx-ui-host-native: the native frame loop of ShareX (plan v7 card K7-08)

A copy of `eframe` 0.37.0 (MIT OR Apache-2.0, <https://github.com/emilk/egui/tree/main/crates/eframe>) with the F7-01 patch of
`PATCH.md`, renamed `sx-ui-host-native`. It is the app's only frame loop (plan v7 card I7-03, ADR 0024); the app does
not link `eframe`. It is ours to change: plan v7 card K7-09 makes the window, the surface and the GPU device go away and come
back on demand, which `eframe::run_native` cannot do. It is a copy, not a rewrite: the first aim is parity with eframe, which a
copy gives by construction. Nothing outside `vendor/` depends on its internals; the app reaches it through `crates/ui-host`.

Changes against the patched `eframe` 0.37.0 are listed in `CHANGES.md`.
