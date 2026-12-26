# Windows: resource use and performance

Machine as in [`02-tests-and-checks.md`](02-tests-and-checks.md), "Balanced" power plan. Raw numbers: [`resource/before/`](resource/before/),
[`resource/after/`](resource/after/). Script: [`measure-resource.ps1`](measure-resource.ps1) (`cargo xtask resource` has a macOS
sampler only).

**Trust level:** the baseline (commit `04ade81a`, 13:06 to 13:27) is **before** the product fixes. The screen was found locked at
13:34 and it is not known when it locked, so these numbers may have been taken on a locked screen. Only the size was measured after
the fixes. Treat the table as a first measurement, not an accepted result.

## Resource use, release build (before the fixes)

Limits are the project's own (`xtask/budgets/resource.toml`); they were set for macOS, and Windows counts memory differently.

| What | Windows | Limit | Result | macOS (README) |
|---|---|---|---|---|
| Memory in the tray (private working set) | 23.5 MB | 40 MB | ok | 25 MB |
| Threads in the tray | 15 | 12 | above | 9 |
| Processor use in the tray, 5 min | 0.02 % of one core | 0.05 % | ok | 0 % |
| Context switches per second in the tray (stand-in for wake-ups) | 4.3 | 1 | above, not the same measure | 0 |
| Start to tray icon (median of 10) | **1,955 ms** | 200 ms | **above** | 223 ms |
| Start to main window | **1,977 ms** | 300 ms | **above** | 255 ms |
| Open the window from the tray | **1,638 ms** | 200 ms | **above** | 57 ms |
| Processor time in the first 5 s | **0.97 s** | 0.30 s | **above** | 0.19 s |
| Memory with the main window open | **103 MB** (463 MB committed) | 55 MB | **above** | 46 MB |
| Threads with the window open | 58 | | | |
| Processor use with the window open, idle | 1.39 % of one core, 342 context switches/s | none | | |
| Growth from 1 to 35 captures | 5.3 MB | 3 MB | above; `captures_saved` in `soak.json` is 0 because the script counted only `.png` (fixed, not re-run) | |
| Program file / gzip | 51.6 / 22.4 MB (same after the fixes) | 38 / 17 MB | above | 45 MB |

The hotkey-to-overlay time was not measured.

## Why it starts slowly (the largest finding)

Start spends 23 ms until `kernel_ready` and then 1.8 to 2.4 s until `tray_ready`. In that time the graphics device is created, also for
a silent start, and the process loads Vulkan, Direct3D 12 and OpenGL drivers of both GPUs (Intel and NVIDIA).

The same release build with the environment variable `WGPU_BACKEND` (3 starts each, no code change, screen lock state unknown):

| Backend | Tray ready | Private working set, window open | Committed | Threads |
|---|---|---|---|---|
| default | 1.80 to 2.40 s | 102 MB | 462 MB | 64 |
| `dx12` | 1.27 to 1.39 s | 165 MB | 422 MB | 33 |
| `dx12`, `WGPU_POWER_PREF=low` | 1.16 to 1.57 s | 103 MB | 152 MB | 26 |
| `vulkan`, low power | 1.16 to 1.25 s | 298 MB | 368 MB | 24 |
| **`gl`** | **0.34 to 0.40 s** | **55 MB** | **68 MB** | **18** |

**Recommendation, not implemented:** on Windows, start with OpenGL and fall back to the other backends when it cannot open a window, as
Linux already does with Vulkan (`vendor/ui-host-native/src/native/painter.rs`). It is not done because rendering and see-through
windows could not be checked on a locked screen, and a wrong choice can turn an overlay black. Meanwhile a user can set
`WGPU_BACKEND=gl`.

## Performance benchmarks

`cargo xtask budget` (4 build jobs): **fails**.

| Finding | Count |
|---|---|
| Rows more than 20 % over the accepted value | 164 (median 1.72×, range 1.2× to 6.3×) |
| Rows more than 2× the TypeScript app | 4 (included above) |
| Rows without a measurement | 51 (`legacy.*`) |

The accepted values are macOS arm64 numbers (header of `xtask/budgets/imaging.toml`), so this compares two machines. It does **not**
show that the Windows code is slow or that anything regressed. A Windows gate needs its own accepted values, which the owner has to
approve. Many effects cost about 1.3 ms here against 0.25 ms there, which looks like one fixed cost (not investigated).
