# T4 · Performance on Linux (memory, processor, idle, active)

Commit measured: `e05ab748` (release build). Date: 2026-12-26 (UTC).

## Verdict

- **While waiting, ShareX costs almost nothing:** 16.6 MB of memory, 0 % processor, 0 wake-ups.
- **It gets heavy only while you use it, and gives the memory back** about 70 s after the last window closes.
- **The program file is too big** for the project's own limits (the only 4 failed limits).
- **Recording was not measured (BLOCKED).**

## Test machine (read before comparing numbers)

Virtual machine, 4 cores Intel Xeon 2.10 GHz, 16 GB, Ubuntu 24.04. **Virtual X11 screen 1920x1080, Openbox, `picom`.
No graphics card: drawing is done by the processor**, so window memory and times will differ on a real desktop.

Words used: **memory** = memory that belongs only to this program (`Pss_Anon + Pss_Shmem + SwapPss`, not the larger "RSS"
of task managers). **Processor %** = share of one core. **Wake-ups** = how often a sleeping program is woken.

## 1. A session, sampled once a second

Median per phase; "peak" is the highest sample. Data: [`data/phases/`](data/phases/).

| Phase | Memory | Processor (median / peak) | Threads |
|---|---|---|---|
| Waiting in the tray (2 min) | 16.7 MB (RSS 92) | 0 / 1 % | 10 |
| Main window open, untouched | 49.9 MB (RSS 149) | 0 / 0 % | 24 |
| Window closed, first ~70 s | 50.6 MB | 0 % | 24 |
| Window closed, after ~70 s | 18.1 MB | 0 % | 10 |
| Region selection open (3 times) | 105.6 MB | peak 142 % | 27 |
| 20 full-screen captures, one every 2 s | 68.2 MB | 33 / 98 % | 28 |
| Editor with a 1920x1080 picture, untouched | 154.7 MB (peak 160.9 while opening) | 0 % (peak 181 % while opening) | 26 |
| Editor closed, after ~70 s | 22.0 MB | 0 % | 10 |
| Recorder bar open, not recording | 55–61 MB | 0 % | 27 |

All 20 captures produced a file.

**The whole system** (includes the screen server and the test tools):

| Phase | All-core processor, median / peak | Memory in use |
|---|---|---|
| Before ShareX started | 0.1 / 0.5 % | 609 MB |
| ShareX in the tray | 0.2 / 2 % | 629 MB |
| During 20 captures | 9.2 / 26 % | 878 MB |
| After ShareX quit | 0.2 / 4 % | 646 MB |

## 2. The project's benchmark (`cargo xtask resource`)

Medians. Data: [`data/resource/`](data/resource/). Limits: `xtask/budgets/resource.toml`. "25 Dec" is the earlier report
(`docs/review/app-resource-linux.md`), on a 2.80 GHz machine.

| What | Now (lowest to highest) | 25 Dec | Limit (goal) | Result |
|---|---|---|---|---|
| Memory in the tray (3 runs, 5 min) | 16.6 MB (16.5–16.6) | 16.5 | 40 (30) | ok |
| Processor / wake-ups in the tray | 0 % / 0 per s | 0 / 0 | 0.05 % / 1 | ok |
| Threads in the tray | 11 | 11 | 12 (9) | ok, above goal |
| Memory, main window open (3 runs) | 54.6 MB (54.6–54.9) | 54.2 | 55 (45) | ok, **0.4 MB below the limit** |
| Growth after 35 captures (3 runs) | 2.78 MB (2.63–2.78) | 2.8 | 3 (1) | ok, **close to the limit** |
| Extra memory during one capture (3 runs) | 36.7 MB over the tray value | 54 MB total | none | |
| Start to tray icon (10 runs) | 167 ms (161–211) | 169 | 200 (120) | ok, above goal |
| Start to main window (10 runs) | 230 ms (218–265) | 225 | 300 (200) | ok, above goal |
| Open the window from the tray (10 runs) | 99 ms (86–124) | 94 | 200 (150) | ok |
| Hotkey to capture overlay (10 presses) | 71 ms (68–348; the first press is the slow one) | 83 | 150 (100) | ok |
| Processor time in the first 5 s | 0.14 s | 0.15 | 0.30 (0.15) | ok |
| Program file | **49.18 MB** | 49.1 | 38 | **FAIL** |
| Program file, gzip / xz | **23.25 / 17.36 MB** | 23.2 / 17.3 | 17 / 11 | **FAIL** |
| Growth against the last accepted size | **49.18 MB** | | 42.538 + 0.1 | **FAIL** |

## What to do, most useful first

1. **Program size:** decide whether to shrink the program or raise the limits. The options are in the 25 December report, section 4.
2. **Window memory (54.6 of 55 MB) and capture growth (2.78 of 3 MB):** almost no room is left. Run `cargo xtask resource --check` before accepting a change to either.
3. **Editor (155 MB):** the largest memory use measured. No limit exists for it; set one if it matters.

## Not measured

- **Screen recording: BLOCKED (2 attempts).** My script dragged an area after `Shift+Print`, but that key only opens the
  recorder bar ([picture](data/phases-recorder-bar/rec-select.png)); recording starts with its red button. No video was
  made. The phases named "recording" in the raw files are **not** recording. 25 December measured 77 MB and 19 % of a
  core for ShareX, plus 58 MB and 63 % for FFmpeg, at Full HD 30 fps; that was not repeated.
- A real graphics card, Wayland, a real desktop, laptop battery use, uploads, Studio export, GIF recording.
- Limits the tool skipped: 50 open/close cycles, frames with an idle window, reopening during the 60 s wait, macOS `.app` size.
- The capture-growth run did not do its 5 window open/close cycles (the tool noted "a window was still on screen").

## Measure again

```bash
cargo build --release -p sharex-desktop
```

```bash
docs/review/2026-12-26_0441-linux/bench/run.sh resource
```

```bash
docs/review/2026-12-26_0441-linux/bench/run.sh phases
```

Needs the packages of `.github/workflows/ci.yml` (Linux) plus `picom`, `wmctrl` and `ffmpeg`.
