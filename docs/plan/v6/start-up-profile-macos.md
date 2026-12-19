# Where the first 175 ms of a silent start go (plan v6 card P5, row E-11)

Measured 2026-12-19 on the tree of commit `052141c4` (rows up to E-23, so with no child process on the start path and the
one-frame latency): the symbols build (`CARGO_PROFILE_RELEASE_STRIP=none`, line tables), Instruments' **Time Profiler**
(`xcrun xctrace record --template 'Time Profiler' --time-limit 5s --launch -- <bin> [-multi] -silent`), macOS 27.3, Apple
M1, empty `HOME` (no Keychain), a new `SHAREX_PERSONAL_FOLDER`, the Mac otherwise idle. Two recordings, one with `-multi`, one
without. The traces were exported (`xctrace export` of the `time-profile` table, 1 ms samples) and read by
`scratchpad/p5_report.py`; the two reports are `docs/plan/v6/baseline-raw/start-up-profile-{plain,multi}.txt`. `sample` was
not used (it blocks dyld). The perf marks of the same runs: plain `kernel_ready` +31.0 ms, **`tray_ready` +174.6 ms**; `-multi`
`kernel_ready` +58.5 ms, **`tray_ready` +179.2 ms**. The marks count from `main_entered`; the 210 ms of `start-silent` count from
the spawn of the process, so they also hold the time before `run` (exec, dyld, the runtime). That time was not measured on its own:
the profile shows 8 to 9 ms of CPU there, and the rest of the difference (about 35 ms in all) is the process loading, which
a sampling profiler cannot see.

## 1. The first 175 ms, explained

The clock starts at `main_entered` (the first sample inside `sharex_desktop::run`). Before it, dyld and the Rust runtime took
8 ms (plain) and 9 ms (`-multi`) of CPU.

| Main thread, `main_entered` to `tray_ready` | plain (175 ms) | `-multi` (179 ms) |
|---|---|---|
| CPU sampled | **108 ms** | **109 ms** |
| asleep (no sample for more than 2.5 ms; 17 gaps in each) | **69 ms** | **80 ms** |
| sum | 177 ms | 189 ms |
| wall time of the window | 175 ms | 179 ms |

So the window is explained to within 2 ms (plain) and 10 ms (`-multi`, where the gaps are longer than the window by a few
long ones at its edge): about **three fifths CPU, two fifths asleep**. The card's "first 200 ms within 20 ms" holds.

## 2. Where the CPU is (main thread, plain run; ms of 1 ms samples, innermost frame of our own crates, else the window system)

| ms | Owner | Meaning |
|---|---|---|
| **70** | `sharex_desktop::run` with no own frame deeper | **eframe, winit, AppKit, wgpu/Metal**: `eframe::run_native_ext` creates the event loop, the window, the Metal device, the surface and runs `did_finish_launching`; the whole of it sits under `run` → `show` → `run_native` (93 ms of the 108 in total include the 12 ms of `show`'s own work below) |
| 12 | `sharex_desktop::show` | the creator that eframe calls: the shell, the tray, the windows registered |
| **7** | `sx_platform::native::macos::support::screens` (`MacPlatform::displays`) | `CGGetActiveDisplayList` and `NSScreen` names, called by `lib.rs:289` at start to check a saved window position; 6 and 8 ms of sleeping sit around it |
| 3 | (no symbol) | |
| 2 | `sx_kernel::redact::COMPILED` | the first log line compiles the redaction regexes |
| 2 | `sx_menu_model::tray_icon::render_logo` | the tray icon is drawn with resvg |
| 2 | `sx_sharex_json::…::serde` | the settings document |
| 1 each | `NativeHistoryDb::open`, `NativeHotkeys::new`, `WatchFolders::with_sleeper`, `NativeSecureStore`, `settings::store::load`, `Dispatcher::execute` (the commands of jobs and workflows) | |

`-multi` differs by: `NativeSingleInstance::single_instance` 1 ms (it creates the socket), `NativeHistoryDb::open` 3 ms,
`FfmpegDeps::new`, `Feature::install` of appearance, recovery and tools-image 1 ms each, `fonts::install_for_app` 1 ms.

## 3. Where it sleeps (gaps in the main thread's samples)

Plain, 17 gaps, 69 ms; the five longest: **8 ms** at +3 ms (after `NativeHotkeys::new`, before `screens`), 6 ms at +154 (after
`Logger::info`, before `show`), **6 ms** at +21 (inside `screens`), 5 ms at +135 and 5 ms at +125 (inside `run`, in eframe).
`-multi`: 80 ms in 17 gaps, **9 ms** at +39 (between `PipelineSettings::default` and the install of the appearance feature) and
**9 ms** at +15 (between the socket of the single instance and `screens`). A sampling profiler sees a sleeping thread only as
the absence of samples, so **what each thread waits for is not named here** (a System Trace would; not recorded). The two gaps
next to `screens` are the display list asking the window server (an IPC call), by their position, not proved by a trace of the call.

Other threads in the window: 9 ms of CPU together (the hotkey thread, the effects worker, the accept thread), none longer than 3 ms.

## 4. Children of the start path

From E-22 (`kidwatch`, ten launches of the final build): none before `tray_ready`; one `ffmpeg -version` about 50 to 110 ms after it
(the checklist's FFmpeg lookup, on the first frame). Before E-22 the base launched 1 `date`, 6 `plutil` and 1 `ffmpeg` (8, or 11
without a named personal folder).

## 5. What this sizes (the cards S1 to S3 and the design choice)

| Item | Upper bound from this profile | Card |
|---|---|---|
| eframe, winit, AppKit and Metal set-up | **70 ms CPU and most of the 69 ms of sleeping**: about 130 of the 175 ms | not reachable by S2; this is what the own event loop of design B (B4) removes |
| the display list at start | 7 ms CPU + about 12 ms asleep next to it | **S2, item added by this profile (f)** (list the displays only when a saved window position has to be checked) |
| the kernel build (`compose_in`, 86 window contents, features installed): the `Feature::install` calls and the registrations | 1 to 5 ms CPU in all (`kernel_ready` is +31 ms in a plain start, most of it waiting) | S2 (c), (e): no step can save more than a few ms |
| the history database open | 1 to 3 ms | S2 (b) |
| the permission read | not on the main thread: it runs as an effect on its own thread (the 9 ms of "other threads") | S2 (a): nothing to gain on the main thread |
| the Fluent resources | no sample above 1 ms on the main thread; the cost is **memory** (1.4 MB live, `small-allocations-start-up.md`), not time | S2 (d) |
| the redaction regexes, the tray logo, the settings document | 2 ms each | none worth a card |

The picture is the same with and without `-multi`: about 130 ms of the start is the window system, and the part this plan's S-cards
can reach is under 30 ms (and the display list alone is about 19 ms of it).
