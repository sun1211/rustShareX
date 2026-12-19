# Start-up allocations of 1 MiB or more (plan v6 card P3, row E-05)

- **Date:** 2026-12-18 · **Machine:** Apple M1, macOS 27.3, displays 2560×1440 + 1080×1920 (both on) · **Branch:** `v6/resource` at `48df4d2a`
- **Binary:** the release build with `--features alloc-trace`, built with `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only CARGO_PROFILE_RELEASE_STRIP=none` (66,697,184 B, only for tracing), signed with the local identity of `handoffs/E-03.md` §5
- **How:** `-silent`, `SHAREX_ALLOC_TRACE_FILE=<file>`, `SHAREX_PERF=1`; the 10 s clock starts at the `tray_ready` mark (a newly built binary waits for the Keychain dialog before that, up to 443 s here); the copy at +5 s equals the whole file in all three runs, so every listed allocation happened before 5 s after the tray mark. Raw files: `docs/plan/v6/handoffs/E-05/{first-run,tray,no-permission}.trace.txt`; the command log is `runs-granted.txt` and `runs-no-permission-and-blocked-attempt.txt` (the same folder).
- **Caveat:** the tracer captures and symbolizes a backtrace for every block of 1 MiB or more, so a traced run is slower and uses more memory than a normal one (the footprints in the logs, 129–144 MB, include the symbol caches). **Nothing here is a size or a time measurement**; it only says who asks for the big blocks.

## Result: the owner of each block

| Block (bytes) | Count in a granted run | Owner (top frames of the trace) | Source |
|---|---|---|---|
| 14,745,600 (14.06 MiB) = 2560 × 1440 × 4 | 3 (`to_vec`, `to_rgba`, `rgba_image` inside `cg_image_to_rgba`; the third is 14,745,616) | `grab_display` ← `capture_displays` ← `call` ← `call` ← `warm_started` ← closure in `sharex_desktop::show` (thread `unnamed`) | `apps/desktop/src/lib.rs:668` spawns `warmup.warm_started()`; `features/domain/capture/src/warmup.rs:106`; `apps/desktop/src/capture_bridge.rs:224` `DesktopWarmHost`; `crates/platform/src/native/macos/capture.rs:71` `grab_display` |
| 8,294,400 (7.91 MiB) = 1080 × 1920 × 4, 8,294,416, and 8,355,840 (7.97 MiB) = 1,920 rows × 4,352 B | 3 (the same three steps for the second display: `to_vec` copies the CGImage buffer with its padded rows, 8,355,840; `to_rgba` 8,294,400; `rgba_image` 8,294,416) | the same stack as above | same |
| 7,872,432 (7.51 MiB) | 1, **in all three runs** (also without permission) | `std::fs::read` ← `OnceLock` init ← `get_system_ui_font` ← `definitions_for_app` ← `install_for_app` (thread `main`) | `crates/ui-kit/src/fonts.rs:146` `get_system_ui_font`, `:231` `install_for_app` |
| 1,048,576 to 1,048,592 (1.00 MiB) | 5 to 11 | `render_logo`, `dock_icon`, `to_winit_icon`, `set_title_and_icon_mac` (window and Dock icons), egui image buffers (thread `main`) | `apps/desktop/src` `dock_icon`, `create_winit_window_attributes` |

What this shows:

1. **The warm-up is the owner of the display-sized blocks.** Each display is grabbed in three full copies (`to_vec`, `to_rgba`, `rgba_image`) at start: 3 × 14.06 + 3 × 7.91…7.97 MiB, about 66 MiB of address space for two displays. The sizes are exactly the two displays' pixel counts times 4, so the number of blocks follows the number of displays.
2. **No permission, no warm-up grab:** in run 3 there is no `capture_displays` block at all (13 allocations, one of 4 MiB or more: the font file). This is the real proof of the rule "no warm-up without Screen Recording" (card L7 accept line, row B-12) for the start-up path.
3. **A second start-up owner exists that the plan did not list:** the system UI font file is read whole (7,872,432 B) on the main thread at every start (`get_system_ui_font`), with or without permission. It is the same size class as the "7.9" block of the plan; whether the plan's 7.9 MiB meant this file or the second display's copies cannot be told from the plan's text, so both are reported above.
4. **STOP-4 does not apply:** the warm-up (`DesktopWarmHost` path) is the owner of the display blocks, so card L7 is built as written. The font read is reported for the card that owns fonts (L6) and for the verdict; this row changes no code.

## 1. first-run state, Screen Recording granted (RR-2 `first-run`: no settings file, the start screen opens)

18 allocations of 1 MiB or more; top 6 frames of each (tracer and allocator frames removed).

| # | bytes | MiB | thread | top 6 frames |
|---|---|---|---|---|
| 1 | 1,048,576 | 1.00 | main | from_elem<u8> ← new ← render_logo ← dock_icon ← show ← run |
| 2 | 1,048,576 | 1.00 | main | render_logo ← dock_icon ← show ← run ← main ← call_once<fn(), ()> |
| 3 | 1,048,592 | 1.00 | main | render_logo ← dock_icon ← show ← run ← main ← call_once<fn(), ()> |
| 4 | 1,048,576 | 1.00 | main | to_vec<u8> ← dock_icon ← show ← run ← main ← call_once<fn(), ()> |
| 5 | 1,048,576 | 1.00 | main | to_winit_icon ← create_winit_window_attributes ← create_window ← create_window ← resumed ← {closure#0}<eframe::native::wgpu_integration::WgpuWinitApp> |
| 6 | 7,872,432 | 7.51 | main | std::fs::read::inner ← <std::sync::once::Once>::call_once_force::<<std::sync::on… ← <std::sys::sync::once::queue::Once>::call ← <std::sync::once_lock::OnceLock<core::option::Option<allo… ← get_or_try_init<core::option::Option<alloc::sync::Arc<(dy… ← get_or_init<core::option::Option<alloc::sync::Arc<(dyn co… |
| 7 | 1,048,576 | 1.00 | main | clone ← to_image ← set_title_and_icon_mac ← set_title_and_icon ← update ← pre_update |
| 8 | 1,048,576 | 1.00 | main | from_elem<ecolor::color32::Color32, alloc::alloc::Global> ← from_elem<ecolor::color32::Color32> ← filled ← new ← new ← new |
| 9 | 1,048,576 | 1.00 | main | to_winit_icon ← create_winit_window_attributes ← create_window ← initialize_window ← {closure#0} ← {closure#0}<eframe::native::wgpu_integration::render_imme… |
| 10 | 14,745,600 | 14.06 | unnamed | to_vec ← cg_image_to_rgba ← grab_display ← capture_displays ← call ← call |
| 11 | 1,048,576 | 1.00 | main | to_vec<ecolor::color32::Color32, alloc::alloc::Global> ← to_vec_in<ecolor::color32::Color32, alloc::alloc::Global> ← clone ← take_delta ← take_delta ← font_image_delta |
| 12 | 14,745,600 | 14.06 | unnamed | to_rgba ← cg_image_to_rgba ← grab_display ← capture_displays ← call ← call |
| 13 | 1,048,576 | 1.00 | main | to_winit_icon ← create_winit_window_attributes ← create_window ← initialize_window ← {closure#0} ← {closure#0}<eframe::native::wgpu_integration::render_imme… |
| 14 | 14,745,616 | 14.06 | unnamed | rgba_image ← cg_image_to_rgba ← grab_display ← capture_displays ← call ← call |
| 15 | 1,048,576 | 1.00 | main | to_winit_icon ← create_winit_window_attributes ← create_window ← initialize_window ← initialized_all_windows ← run_ui_and_paint |
| 16 | 8,355,840 | 7.97 | unnamed | to_vec ← cg_image_to_rgba ← grab_display ← capture_displays ← call ← call |
| 17 | 8,294,400 | 7.91 | unnamed | to_rgba ← cg_image_to_rgba ← grab_display ← capture_displays ← call ← call |
| 18 | 8,294,416 | 7.91 | unnamed | rgba_image ← cg_image_to_rgba ← grab_display ← capture_displays ← call ← call |

## 2. tray-only seeded state, Screen Recording granted (RR-2 `tray`)

17 allocations of 1 MiB or more; top 6 frames of each (tracer and allocator frames removed).

| # | bytes | MiB | thread | top 6 frames |
|---|---|---|---|---|
| 1 | 1,048,576 | 1.00 | main | from_elem<u8> ← new ← render_logo ← dock_icon ← show ← run |
| 2 | 1,048,576 | 1.00 | main | render_logo ← dock_icon ← show ← run ← main ← call_once<fn(), ()> |
| 3 | 1,048,592 | 1.00 | main | render_logo ← dock_icon ← show ← run ← main ← call_once<fn(), ()> |
| 4 | 1,048,576 | 1.00 | main | to_vec<u8> ← dock_icon ← show ← run ← main ← call_once<fn(), ()> |
| 5 | 1,048,576 | 1.00 | main | to_winit_icon ← create_winit_window_attributes ← create_window ← create_window ← resumed ← {closure#0}<eframe::native::wgpu_integration::WgpuWinitApp> |
| 6 | 7,872,432 | 7.51 | main | std::fs::read::inner ← <std::sync::once::Once>::call_once_force::<<std::sync::on… ← <std::sys::sync::once::queue::Once>::call ← <std::sync::once_lock::OnceLock<core::option::Option<allo… ← get_or_try_init<core::option::Option<alloc::sync::Arc<(dy… ← get_or_init<core::option::Option<alloc::sync::Arc<(dyn co… |
| 7 | 1,048,576 | 1.00 | main | clone ← to_image ← set_title_and_icon_mac ← set_title_and_icon ← update ← pre_update |
| 8 | 1,048,576 | 1.00 | main | from_elem<ecolor::color32::Color32, alloc::alloc::Global> ← from_elem<ecolor::color32::Color32> ← filled ← new ← new ← new |
| 9 | 1,048,576 | 1.00 | main | to_winit_icon ← create_winit_window_attributes ← create_window ← initialize_window ← {closure#0} ← {closure#0}<eframe::native::wgpu_integration::render_imme… |
| 10 | 1,048,576 | 1.00 | main | to_vec<ecolor::color32::Color32, alloc::alloc::Global> ← to_vec_in<ecolor::color32::Color32, alloc::alloc::Global> ← clone ← take_delta ← take_delta ← font_image_delta |
| 11 | 1,048,576 | 1.00 | main | to_winit_icon ← create_winit_window_attributes ← create_window ← initialize_window ← {closure#0} ← {closure#0}<eframe::native::wgpu_integration::render_imme… |
| 12 | 14,745,600 | 14.06 | unnamed | to_vec ← cg_image_to_rgba ← grab_display ← capture_displays ← call ← call |
| 13 | 14,745,600 | 14.06 | unnamed | to_rgba ← cg_image_to_rgba ← grab_display ← capture_displays ← call ← call |
| 14 | 14,745,616 | 14.06 | unnamed | rgba_image ← cg_image_to_rgba ← grab_display ← capture_displays ← call ← call |
| 15 | 8,355,840 | 7.97 | unnamed | to_vec ← cg_image_to_rgba ← grab_display ← capture_displays ← call ← call |
| 16 | 8,294,400 | 7.91 | unnamed | to_rgba ← cg_image_to_rgba ← grab_display ← capture_displays ← call ← call |
| 17 | 8,294,416 | 7.91 | unnamed | rgba_image ← cg_image_to_rgba ← grab_display ← capture_displays ← call ← call |

## 3. first-run state **without** Screen Recording (RR-9: a `launchctl` job, not a child of the terminal that holds the permission)

13 allocations of 1 MiB or more; top 6 frames of each (tracer and allocator frames removed).

| # | bytes | MiB | thread | top 6 frames |
|---|---|---|---|---|
| 1 | 1,048,576 | 1.00 | main | from_elem<u8> ← new ← render_logo ← dock_icon ← show ← run |
| 2 | 1,048,576 | 1.00 | main | render_logo ← dock_icon ← show ← run ← main ← call_once<fn(), ()> |
| 3 | 1,048,592 | 1.00 | main | render_logo ← dock_icon ← show ← run ← main ← call_once<fn(), ()> |
| 4 | 1,048,576 | 1.00 | main | to_vec<u8> ← dock_icon ← show ← run ← main ← call_once<fn(), ()> |
| 5 | 1,048,576 | 1.00 | main | to_winit_icon ← create_winit_window_attributes ← create_window ← create_window ← resumed ← {closure#0}<eframe::native::wgpu_integration::WgpuWinitApp> |
| 6 | 7,872,432 | 7.51 | main | std::fs::read::inner ← <std::sync::once::Once>::call_once_force::<<std::sync::on… ← <std::sys::sync::once::queue::Once>::call ← <std::sync::once_lock::OnceLock<core::option::Option<allo… ← get_or_try_init<core::option::Option<alloc::sync::Arc<(dy… ← get_or_init<core::option::Option<alloc::sync::Arc<(dyn co… |
| 7 | 1,048,576 | 1.00 | main | clone ← to_image ← set_title_and_icon_mac ← set_title_and_icon ← update ← pre_update |
| 8 | 1,048,576 | 1.00 | main | from_elem<ecolor::color32::Color32, alloc::alloc::Global> ← from_elem<ecolor::color32::Color32> ← filled ← new ← new ← new |
| 9 | 1,048,576 | 1.00 | main | to_winit_icon ← create_winit_window_attributes ← create_window ← initialize_window ← {closure#0} ← {closure#0}<eframe::native::wgpu_integration::render_imme… |
| 10 | 1,048,576 | 1.00 | main | to_vec<ecolor::color32::Color32, alloc::alloc::Global> ← to_vec_in<ecolor::color32::Color32, alloc::alloc::Global> ← clone ← take_delta ← take_delta ← font_image_delta |
| 11 | 1,048,576 | 1.00 | main | to_winit_icon ← create_winit_window_attributes ← create_window ← initialize_window ← {closure#0} ← {closure#0}<eframe::native::wgpu_integration::render_imme… |
| 12 | 1,048,576 | 1.00 | main | to_winit_icon ← create_winit_window_attributes ← create_window ← initialize_window ← initialized_all_windows ← run_ui_and_paint |
| 13 | 1,048,576 | 1.00 | main | to_winit_icon ← create_winit_window_attributes ← create_window ← initialize_window ← initialized_all_windows ← run_ui_and_paint |

## Accept lines of the card

- [x] The report names the owner of each of the 3 × 14.1 MiB and the 7.9 MiB blocks: `DesktopWarmHost` warm-up (`warm_started` → `capture_displays`), plus the system font read (`get_system_ui_font`); see the table above.
- [x] The feature is absent from `cargo tree -p sharex-desktop` without it (shown in `handoffs/E-05.md` §2).

## Not verified

- Runs 1 and 2 waited for the Keychain dialog (443 s and 34 s), so their start was not a clean 200 ms start; the allocations do not depend on that wait, but the 5 s window in this report starts at the tray mark, not at the process start.
- Only one machine and one pair of displays: the display blocks scale with the displays (a single 1080×1920 display would give 3 × 7.9 MiB).
- The first two attempts of the final run set (copies of `runs-no-permission-and-blocked-attempt.txt`) stopped at the Keychain dialog before `tray_ready` and are not used.
