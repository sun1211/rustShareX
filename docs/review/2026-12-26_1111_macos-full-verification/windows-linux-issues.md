# Windows and Linux: issues found (on hold, nothing changed)

Listed only, as asked. **Nothing was run on Windows or Linux**; every row was read in the source at `e05ab748`. "Checked" means I opened the
cited line again after the first pass. Paths starting with `native/` are under `crates/platform/src/`.

## Linux

| Id | What goes wrong for the user | Evidence | Known before | Checked |
|---|---|---|---|---|
| L1 | Wayland: no global hotkeys, no capture of a window, no region overlay | `native/desktop/hotkeys.rs:96` `Unsupported("hotkeys on Wayland")`, `native/linux/capture.rs:159` `Unsupported("capture.window")`, `apps/desktop/src/compose.rs:99` | Hotkeys yes; the other two are not in the README | yes (first two) |
| L2 | Wayland: no screen recording | README "Screen recording does not work on Wayland yet"; card U-47 `BLOCKED` | yes | yes |
| L3 | Start with the system, browser extension and file types are missing although adapters exist | `apps/desktop/src/compose.rs:152` `if os != Os::Macos { return None; }` | start and browser yes, file types no | yes |
| L4 | "Transparent" window capture is refused | `native/linux/capture.rs:165` `Unsupported("capture.window.transparent")` | no | yes |
| L5 | No sound in the Studio preview | `native/shell/sound.rs:103` "Windows and Linux have no output yet" | yes | yes |
| L6 | `-ScreenRecorderCustomRegion` / `-ScreenRecorderActiveWindow` show no bar | [Linux resource report](../2026-12-26_1101_app-resource-linux/README.md) | yes | no |
| L7 | Without a compositor a recording is black | same report | yes | no |
| L8 | Program is 49.1 MB, limit 38 MB | same report. The macOS build is now 37.6 MB, so the Linux number may be out of date | yes | no |
| L9 | One flaky pin test, four "quiet machine" limits not judged, real graphics cards never used | `E2E-REPORT.md`, Linux section | yes | yes |
| L10 | No password store on the system: what happens is not decided | `docs/adr/0010` "is not decided" | yes | no |
| L11 | File names from image steps follow macOS rules | `features/domain/tasks/src/pipeline/image_steps.rs:296` `if cfg!(windows) … else NamePlatform::Macos` | no | yes |
| L12 | After a change of keyboard layout a hotkey may sit on the wrong key until restart (plausible, not proven) | `native/linux/hotkeys.rs:78-85` handles only key press and release | no | yes (code), effect not proven |

## Windows

| Id | What goes wrong for the user | Evidence | Known before | Checked |
|---|---|---|---|---|
| W1 | No start with the system, "Upload with ShareX", "Send to", file types or browser extension | `apps/desktop/src/compose.rs:152` (as L3) | start and browser yes, the rest no | yes |
| W2 | The end-to-end suites have no recorded Windows run | counts below: 1,336 of 1,409 rows "not run" | yes | yes |
| W3 | "Transparent" window capture is refused; the original has it | `native/windows/capture.rs:164` | no | yes |
| W4 | Recording goes through FFmpeg only; the recorder bar can be visible in the video | `native/windows/screen_stream.rs:9`, `docs/plan/v8/GAPS.md` G-08 | yes | no |
| W5 | No sound in the Studio preview; recording system sound is not tested | `native/shell/sound.rs:103`, README Requirements | yes | yes |
| W6 | "Show in folder" may report a failure although the folder opened: Explorer often ends with code 1 (plausible, not run) | `native/shell/launcher.rs:29` `if status.success()` | no | yes (code) |
| W7 | "Show in folder" with a space in the path may open the wrong folder (plausible, not run) | `native/shell/os.rs:121` `format!("/select,{}", …)` as one argument | no | yes (code) |
| W8 | Memory, speed, overlays and OCR were never measured | `docs/architect.md` §16 "not measured" | yes | yes |

## Both

- **No installer or download.** `packaging/` holds only `macos/`; `.github/workflows/release.yml` is one `echo` line.
- **No resource gate:** `bench.yml` runs on macOS only.
- `CHANGELOG.md` says 0.1.0 is "for macOS 12 and newer" while the README lists all three systems.
- `E2E-REPORT.md:700` has a `|` inside a cell, so its result columns are shifted (affects all systems).

Rows of `E2E-REPORT.md` by result (`evidence/e2e-report-counts-win-linux.txt`):

```
rows 1409
Windows {'not run': 1336, 'not ported': 67, 'malformed': 1, 'pass': 5}
Linux {'pass': 1003, 'not run': 339, 'not ported': 67}
```

**Not covered:** the Windows inspector, OCR, print, media and cursor code and the Linux window list and tray code were not read.
