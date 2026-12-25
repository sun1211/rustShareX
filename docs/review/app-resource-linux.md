# Resource use of the app on Linux

Release build of commit `008c08e9`, measured on 2026-12-25 with `cargo xtask resource` and the real app: real key presses, real captures, a real
recording. Raw results: [`app-resource-linux/`](app-resource-linux/).

## In short

- **Memory is low:** 18 MB while ShareX waits in the tray, 23 MB after its first use. No leak was found.
- **It is quick:** the tray icon is there after 0.22 s, the window after 0.29 s, the capture overlay about 0.11 s after the hotkey.
- **It does not sleep fully:** ShareX wakes 22 times per second while it waits. The limit is 1. This is the one result to fix on Linux.
- **The program file is too big:** 62 MB, the limit is 38 MB. The macOS one is also above it (45 MB).

## Results

Medians. The limits are the project's own (`xtask/budgets/resource.toml`). The macOS column is the one of the [README](../../README.md#resource-use): another computer
(Apple M1), so compare memory and wake-ups, not times.

| What | Linux | Lowest to highest | Limit | Result | macOS |
|---|---|---|---|---|---|
| **Waiting in the tray** | | | | | |
| Memory | 18.4 MB | 18.3 to 18.4 | 40 MB | ok | 25 MB |
| Processor use, over 5 minutes | 0.073 % of one core | 0.067 to 0.083 | 0.05 % | **above** | 0 % |
| Wake-ups per second | 21.9 | 21.9 to 21.9 | 1 | **above** | 0 |
| Threads | 12 | 12 to 12 | 12 | ok | 9 |
| **Main window open, nothing happens** | | | | | |
| Memory, with software drawing (see "Not measured") | 67 MB | 67 to 68 | 55 MB | **not judged** | 46 MB |
| Processor use, over 5 minutes | 0.077 % of one core | 0.067 to 0.080 | none | | not published |
| **Speed** | | | | | |
| Start to tray icon | 223 ms | 212 to 294 | 200 ms | **above** | 223 ms |
| Start to main window | 287 ms | 264 to 372 | 300 ms | ok | 255 ms |
| Open the window from the tray | 120 ms | 114 to 135 | 200 ms | ok | 57 ms |
| Hotkey to capture overlay | 107 ms | 89 to 422 | 150 ms | ok | 90 ms |
| Processor time in the first 5 s | 0.22 s | 0.20 to 0.28 | 0.30 s | ok | 0.19 s |
| **Working** | | | | | |
| Highest memory during a full-screen capture | 65 MB | 64 to 66 | none | | not published |
| Growth after 35 captures | 4.9 MB | 4.4 to 5.0 | 3 MB | **above** | not published |
| Editor with a Full HD picture, memory | 149 MB | 147 to 150 | none | | not published |
| Full HD recording at 30 fps, memory of ShareX | 92 MB | 91 to 97 | none | | not published |
| ... and of FFmpeg and the other helper | 62 MB | 62 to 62 | none | | not published |
| ... processor use of ShareX | 22 % of one core | 22 to 23 | none | | not published |
| ... processor use of FFmpeg and the other helper | 66 % of one core | 65 to 67 | none | | not published |
| **Size of the program** | | | | | |
| File | 62.1 MB | | 38 MB | **above** | 45 MB |
| Compressed, gzip / xz | 28.7 / 20.5 MB | | 17 / 11 MB | **above** | 22.9 / 15.6 MB |

Runs: 10 for each speed, 3 for everything else, 1 for the size.

## What is above a limit, and why

### 1. ShareX wakes 22 times per second while it waits

**What can go wrong:** on a laptop the processor is kept from its deepest sleep, which costs some battery. The processor use itself is tiny (0.22 s in
5 minutes).

**Why:** two threads of libraries look again and again if there is something to do. The kernel's count for each thread, over 30 s:

| Thread | Wake-ups per second | Why |
|---|---|---|
| Hotkeys (`global-hotkey` 0.10.0) | 20 | It asks the X server for a key press, then sleeps 50 ms: `std::thread::sleep(std::time::Duration::from_millis(50));` (`src/platform_impl/x11/mod.rs`, line 326) |
| Helper of the D-Bus library (`blocking` 1.7.0, used by `zbus`) | 2 | It waits 500 ms for work, again and again: `let timeout = Duration::from_millis(500);` (`src/lib.rs`, line 295) |
| All others | 0 | They sleep until something happens |

**What to do:** let the hotkey thread sleep until the X server reports a key, and not look every 50 ms. That removes 20 of the 22 and should bring the processor
use below its limit. The other 2 stay above the limit of 1 until the D-Bus library changes. Nothing was changed for this report.

### 2. Memory grows by 4.9 MB after the first use

**It is no leak.** One app, more and more captures, memory read after a 75 s rest:

| Captures | Memory |
|---|---|
| 0 | 18.7 MB |
| 35 | 23.4 MB |
| 70 | 23.6 MB |
| 105 | 23.8 MB |

The first use costs about 5 MB once. After that 70 more captures add 0.4 MB. Opening and closing the window 5 times, without a capture, ends at 22.6 MB, so most of the
5 MB comes from the first window and not from the captures. **What to do:** nothing for users; the 3 MB limit was set on macOS.

### 3. The program file is 62 MB

The limit is an aim that macOS misses too. The Linux file is 17 MB bigger; which part of the program causes that was not examined. It costs disk space and download time, not memory.

### 4. The tray icon comes 23 ms late

223 ms against 200 ms; nobody notices this. It is the same on macOS.

### The first hotkey press is slower

The first press after the start took 422 ms, the nine after it 89 to 121 ms: ShareX builds its drawing system only when it is needed, which keeps the waiting memory low.
With a real graphics card this time will be different.

## Two faults found on the way

They are not about resource use, and were not changed.

1. **Two recording commands seem to do nothing from the tray.** With ShareX only in the tray, `sharex-desktop -ScreenRecorderCustomRegion` and `-ScreenRecorderActiveWindow` show no
   recorder bar. It appears only when something else opens a window. The hotkey Shift+Print works. Way around: open the main window first.
2. **Without a compositor a recording can be black.** The recorder's frame is a see-through window; on a bare window manager that cannot show such windows it covers the recorded area in black. GNOME,
   KDE, Cinnamon, XFCE and MATE normally have a compositor; a bare window manager such as Openbox needs one, for example `picom`. Seen with Openbox only.

## How it was measured

| | |
|---|---|
| Computer | Virtual machine, 4 cores of an Intel Xeon 2.80 GHz, 16 GB, Ubuntu 24.04.5 |
| Screen | Virtual X11 screen, 1920x1080, Openbox; the recording and the editor also with the compositor `picom` |
| Drawing | By the processor (Mesa llvmpipe / lavapipe); there is no graphics card |
| Program | `cargo build --release -p sharex-desktop`, 62,140,768 bytes |

`cargo xtask resource` asks macOS programs such as `footprint` for its numbers. [`linux-tools.py`](app-resource-linux/linux-tools.py) stands in for them and reads the same facts from the Linux
kernel. The measuring code of the project was not changed.

| Number | Where it comes from |
|---|---|
| Memory | `Pss_Anon + Pss_Shmem + SwapPss` of `/proc/<pid>/smaps_rollup`: what belongs to no file. The end-to-end tests use the same sum, and it is the nearest to the macOS number. Task managers often show the resident size, which also counts program files: 119 MB in the tray, 189 MB with the window open |
| Processor use | `/proc/<pid>/stat`, in steps of 10 ms |
| Wake-ups | `voluntary_ctxt_switches` of all threads. macOS counts interrupt wake-ups; both are 0 for a program that sleeps |
| Times | The marks that the app itself writes (`SHAREX_PERF_FILE`) |

**What limits the numbers**
- The idle runs shared the computer with each other and with the recording runs. Their numbers are per program, so this matters little. All speed runs were alone on a quiet computer.
- System sound was off in the recording, because this computer has no sound device. The main window was open. The moving part of the picture was 640x480.
- The raw files name "Malloc Large", `power` and `ports`. These exist only on macOS; their 0 means "not measured".
- `soak-real` notes "a window was still on screen": that was ShareX's small notification after a capture. The main window did close.

**Not measured**
- **A real graphics card.** Memory with a window open, editor memory, overlay time and recording will differ. Here the drawing memory counts as memory of ShareX, so the 67 MB cannot be judged.
- **Wayland,** a real desktop such as GNOME or KDE, and battery use.
- **Studio export, GIF recording and uploads.**

## Measure it again

On a Linux computer with X11, Python 3, `xdotool`, `wmctrl`, `xprop` and `xrandr`. **Close your own ShareX first, and do not touch the keyboard: the script presses real keys.**

```bash
mkdir -p target/linux-tools && for name in footprint physfoot ps lsof top sw_vers sysctl system_profiler lsappinfo inject axclose winlist; do ln -sf "$PWD/docs/review/app-resource-linux/linux-tools.py" "target/linux-tools/$name"; done
```

```bash
cargo build --release -p sharex-desktop
```

One measurement; the names are `size`, `start-silent`, `start-window`, `wake-main`, `idle-real`, `idle-window`, `hotkey-real`, `peak-real` and `soak-real`:

```bash
PATH="$PWD/target/linux-tools:$PATH" RR_TOOLS="$PWD/target/linux-tools" cargo xtask resource --scenario idle-real
```

The results are in `target/resource/`. They say "macOS" before the Linux name, because the tool has that word built in; it was removed from the raw files here.
