# Resource use of the app on Linux

Release build of commit `ff54f9ef`, measured on 2026-12-25 with `cargo xtask resource` and the real app: real key presses, real captures, a real
recording. "Before" is commit `008c08e9`, measured the same day; the changes in between are the ones described under "What was too high". Raw results:
[`app-resource-linux/`](app-resource-linux/), and [`before/`](app-resource-linux/before/).

## In short

- **ShareX sleeps while it waits:** 0 wake-ups and no measurable processor time in 5 minutes. It was 22 wake-ups per second.
- **It needs less memory:** 16.5 MB in the tray, 54 MB with the window open, and the first use now costs 2.8 MB instead of 4.9 MB.
- **It is quicker:** the tray icon is there after 0.17 s, the window after 0.22 s.
- **The program file is still too big:** 49 MB instead of 62 MB, but the limit is 38 MB. macOS misses it too. What is left needs a decision (see 4).

## Results

Medians. The limits are the project's own (`xtask/budgets/resource.toml`). The macOS column is the one of the [README](../../README.md#resource-use): another computer
(Apple M1) and the code before these changes, so compare memory and wake-ups, not times.

| What | Before | Now | Lowest to highest | Limit | Result | macOS |
|---|---|---|---|---|---|---|
| **Waiting in the tray** | | | | | | |
| Memory | 18.4 MB | 16.5 MB | 16.5 to 16.6 | 40 MB | ok | 25 MB |
| Processor use, over 5 minutes | 0.073 % of one core | 0 % | 0 to 0 | 0.05 % | ok | 0 % |
| Wake-ups per second | 21.9 | 0 | 0 to 0 | 1 | ok | 0 |
| Threads | 12 | 11 | 11 to 11 | 12 | ok | 9 |
| **Main window open, nothing happens** | | | | | | |
| Memory, with software drawing | 67 MB | 54.2 MB | 54.0 to 54.2 | 55 MB | ok | 46 MB |
| Processor use, over 5 minutes | 0.077 % of one core | 0 % | 0 to 0 | none | | not published |
| **Speed** | | | | | | |
| Start to tray icon | 211 ms * | 169 ms | 164 to 184 | 200 ms | ok | 223 ms |
| Start to main window | 254 ms * | 225 ms | 210 to 239 | 300 ms | ok | 255 ms |
| Open the window from the tray | 120 ms | 94 ms | 94 to 101 | 200 ms | ok | 57 ms |
| Hotkey to capture overlay | 107 ms | 83 ms | 79 to 340 | 150 ms | ok | 90 ms |
| Processor time in the first 5 s | 0.20 s * | 0.15 s | 0.15 to 0.17 | 0.30 s | ok | 0.19 s |
| **Working** | | | | | | |
| Highest memory during a full-screen capture | 65 MB | 54 MB | 54 to 54 | none | | not published |
| Growth after 35 captures | 4.9 MB | 2.8 MB | 2.5 to 3.0 | 3 MB | ok, just | not published |
| Editor with a Full HD picture, memory | 149 MB | 135 MB | 135 to 152 | none | | not published |
| Full HD recording at 30 fps, memory of ShareX | 92 MB | 77 MB | 77 to 79 | none | | not published |
| ... and of FFmpeg and the other helper | 62 MB | 58 MB | 58 to 58 | none | | not published |
| ... processor use of ShareX | 22 % of one core | 19 % | 19 to 19 | none | | not published |
| ... processor use of FFmpeg and the other helper | 66 % of one core | 63 % | 56 to 65 | none | | not published |
| **Size of the program** | | | | | | |
| File | 62.1 MB | 49.1 MB | | 38 MB | **above** | 45 MB |
| Compressed, gzip / xz | 28.7 / 20.5 MB | 23.2 / 17.3 MB | | 17 / 11 MB | **above** | 22.9 / 15.6 MB |

Runs: 10 for each speed, 3 for everything else, 1 for the size.
\* Measured again right before the new program, on the same quiet computer. The first time it was 223 ms, 287 ms and 0.22 s, so the computer itself had become a little quicker;
the other speed rows and the processor use of the recording were not repeated, and a part of their gain may come from that.

## What was too high, why, and what was changed

### 1. Wake-ups (22 per second) and processor use while waiting

Two threads of libraries looked again and again if there was something to do.

| Thread | Wake-ups per second | Cause | Fix |
|---|---|---|---|
| Hotkeys (`global-hotkey` 0.10.0) | 20 | It asks the X server for a key press, then sleeps 50 ms: `std::thread::sleep(std::time::Duration::from_millis(50));` (`src/platform_impl/x11/mod.rs`, line 326) | Own key grabs (`crates/platform/src/native/linux/hotkeys.rs`): the thread sleeps until the X server reports a key |
| Helper of the D-Bus library (`blocking` 1.7.0, used by `zbus`) | 2 | Its last idle thread never ends and waits 500 ms again and again | `blocking` 1.6.2, where an idle thread ends. **A later `cargo update` can bring the fault back**; `docs/dependencies.md` says so |

The new test `a_waiting_hotkey_does_not_wake_the_process` failed before the change with "40 wake-ups in two seconds without a key" and passes now.

### 2. Memory after the first use (+4.9 MB)

One text that was not loaded yet made ShareX read the text files of **all** windows, and keep them: 0.12 MB of text takes 2 MB when it is read. The small pieces also lay between the blocks the
window had used, so the holes around them could not go back to the system. Now only the file with the missing text is read (`crates/kernel/src/i18n.rs`).

What is left is close to the limit: one of three runs reached 2.98 MB. It is one-time cost and not a leak (before the change 105 captures ended 0.4 MB above 35).

### 3. Memory with a window open (67 MB)

The graphics library loads the Vulkan **and** the OpenGL drivers and draws with one of them. On Linux ShareX now starts with Vulkan alone. OpenGL is loaded as well when Vulkan cannot open the window, or
when Vulkan would draw in software on a computer that has a graphics card.

- Checked here: without any Vulkan driver the window opens through OpenGL and looks the same.
- **Not checked:** the case "OpenGL card, Vulkan in software only" on a real computer. Its rule has a test, the computer for it is missing. There the first window will take longer to open, because both ways are tried.

### 4. The program file (62 MB)

No single part fills it: the biggest, the language's own library, has 3.9 of 45 MB of program code. The cause was the setting: everything was built for speed, which copies code to many places.
Now everything is built for size **except** the code that works on pictures.

- **Speed was checked:** 286 picture benchmarks, none more than 20 % slower (the project's rule), median +0.5 %. The worst is +16 %, on an effect that takes 3 ms. Saving a 4K PNG takes 6 % longer.
- **Tried and left out:** merging equal functions saves 0.7 MB. Building the picture code for size too saves 1.3 MB, but an earlier measurement found 143 of 256 benchmarks more than 20 % slower.
- **38 MB is not in reach this way.** The two big savings that remain were both declined earlier: ending the program at an internal error instead of failing one command (7.8 MB on macOS), and
  dropping the built-in emoji pictures. Either reopen one of them or raise the limit.

### The first hotkey press is slower

The first press after the start took 340 ms, the nine after it 79 to 87 ms: ShareX builds its drawing system only when it is needed, which keeps the waiting memory low.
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
| Program | `cargo build --release -p sharex-desktop`, 49,102,304 bytes |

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
- **A real graphics card.** Memory with a window open, editor memory, overlay time and recording will differ. Here the drawing memory counts as memory of ShareX.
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
