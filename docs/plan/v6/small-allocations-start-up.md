# Small allocations, ColorSync and dirty data pages at tray idle (plan v6 card L8 step 1, row E-25)

Measured 2026-12-19 on commit `052141c4` (every row up to E-23), release build with symbols (`CARGO_PROFILE_RELEASE_STRIP=none`,
line tables), macOS 27.3, Apple M1, empty `HOME` (no Keychain), `SHAREX_PERSONAL_FOLDER` a new folder, `-silent`, the launch
as `idle-tray` does it, 30 s after the start. The raw files are in the scratchpad folder `e25/` of the session
(`footprint.txt`, `heap-s.txt`, `vmmap-summary.txt`, `vmmap-w.txt`, `mh.txt`, `owners.txt`); the scripts are `e25_census.zsh`
and `e25_owners.py`.

**Deviation (EC2), stated first.** The card says "the P3 tracer lowered to 64 KiB for the first 5 s". That tracer (`alloc-trace`)
logs only the allocations of the Rust global allocator that are at least its threshold, so at 64 KiB it cannot see the small
allocations this report is about, nor those made by AppKit, Metal and the C libraries. I used the system's own allocation
history instead (`MallocStackLogging=1` and `malloc_history <pid> -allBySize`, second launch with the same arguments), which
records every `malloc` of every library with its stack. The tracer at 64 KiB was not run.

## 1. The totals

| Measure | Value | Source |
|---|---|---|
| Physical footprint at +30 s (plain launch of this symbols binary, with another build running on the Mac) | **51 MB** (the stripped release binaries measure 41 MB at the same state) | `footprint.txt` |
| Live malloc nodes | **125,535** nodes, **26,845,047 B** (26.8 MB) in 6 zones | `heap -s` |
| Size classes | 1040 KB ×1, 272 KB ×27, 208 KB ×1, 144 KB ×1, 96 KB ×1, 80 KB ×2, 64 KB ×1, 48 KB ×27, … (long tail of small blocks) | `heap -s` |
| Live allocations with a stack | 108,442 in 39,390 distinct stacks, of which **106,353 are under 1 KiB** and together **10.8 MB** | `malloc_history` |
| `footprint` categories | Malloc Small **25 MB**, IOSurface 5.8 MB, Untagged 4.2 MB, graphics (unmapped) 2.4 MB, `__DATA_DIRTY` 1.9 MB, `__DATA` 1.7 MB, IOAccelerator 1.5 MB, `__DATA_CONST` 1.4 MB, CoreAnimation 1.3 MB, CG Image 1.1 MB | `footprint.txt` |

The "≈ 37,000 small Rust-heap allocations" of the study is **≈ 106,000 live ones under 1 KiB here** (the study counted the
Rust heap only; this counts every library).

## 2. Residue 1: the small allocations; top 10 owners (the innermost frame of our own crates, else of a dependency)

| # | Live allocations < 1 KiB | Bytes | Owner (call site) | What it is |
|---|---|---|---|---|
| 1 | 53,510 | 4,879 KiB | `sharex_desktop::run` `lib.rs:317` (`eframe::run_native`) | everything eframe, winit, AppKit, Metal and wgpu create inside the event loop: windows, delegates, surfaces, accessibility tree. Not ours to cut |
| 2 | 5,961 | **1,400 KiB** | `sx_kernel::i18n::I18n::add_resource` `i18n.rs:135` | the Fluent resources parsed at start: every `.ftl` of the app, in the one language |
| 3 | 6,464 | 736 KiB | `sx_shell::Shell::ui` `lib.rs:513` | the first frames' widget data (parked windows: toast, dialog) |
| 4 | 4,347 | 478 KiB | `sx_feature_watch_folders::commands::register` `commands.rs:138` | the watch-folder rules registered at start |
| 5 | 4,170 | 363 KiB | (system frames only) | Metal and AppKit with no frame of ours |
| 6 | 2,390 | 355 KiB | `sx_platform::native::macos::support` `support.rs:105` | the display list (`CGGetActiveDisplayList`, `NSScreen` names) |
| 7 | 3,627 | 349 KiB | `sx_platform::native::desktop::tray` `tray.rs:154` | the tray icon and its menu |
| 8 | 2,477 | 243 KiB | `sx_platform::native::desktop::app_menus` `app_menus.rs:162` | the native menu bar items (a tray-only app builds them too) |
| 9 | 3,810 | 199 KiB | `sx_feature_settings::store::load` `store.rs:346` | the loaded settings documents |
| 10 | 1,890 | 170 KiB | `sharex_desktop::show` `lib.rs:677` | the app composition (hotkey tables, windows registered) |

Reading: apart from the window system (row 1), the owners are all under 1.5 MB and spread over ten call sites; the only one
over 1 MB that tray mode does not need in full is **row 2, the Fluent resources (1.4 MB live in 5,961 blocks)**, which the plan's
card S2 (d) already names ("only the current language's bundle", E-27d). Nothing else is a single owner worth a card of its own.

## 3. Residue 2: ColorSync

`vmmap -summary`: `ColorSync` is **one region of 16 KB** (virtual 16 KB, dirty 0). The study's **4.4 MB is gone**. The change that
removed it was not one of this plan's cards that claims it (the study suspected the warm-up grab, L7); the number is a fact of
this build, not a claim about why.

## 4. Residue 3: dirty binary data pages

`footprint`: `__DATA_DIRTY` 1,935 KB + `__DATA` 1,740 KB + `__DATA_CONST` 1,408 KB + `__AUTH` 575 KB = **5.66 MB**, the
study's 5.7 MB. Whose they are:

- The app's **own** data: `__DATA_CONST,__const` is **1,397 KiB of the binary** and `__DATA,__data` 221 KiB (`size -m`,
  `nm -n -m` by address distance). `__DATA_CONST` holds pointers (vtables, tables of function pointers and `&str`), which dyld
  rebases at launch, so the whole 1.4 MB is written and counts as dirty (matches the 1,408 KB line). Its owners are anonymous
  constants (`_anon.<hash>.<n>`; the biggest 117 KiB, 66 KiB, 60 KiB, 32 KiB, 30 KiB), so no crate name can be given from the
  symbol table.
- `__DATA,__data` is 221 KiB, of which **193 KiB are three elliptic-curve base-point tables** (`p521` 113 KiB, `p384` 55 KiB, `p256`
  25 KiB, pulled in by the SSH client) that are rebased too; the rest is SQLite's built-in function table (5 KiB) and Skia's
  `SkOpts` (4 KiB).
- The remaining **about 4 MB** belong to the **system frameworks** loaded into the process (1,008 `__DATA_DIRTY` and 1,028
  `__DATA` regions, one per library and section): AppKit, Metal, CoreGraphics and the rest, not to our binary. No card of this
  plan can change them.

## 5. What follows (step 2 of the card, "only what a number justifies")

| Owner | Size | Needed in tray mode? | Follow-up |
|---|---|---|---|
| Fluent resources (`I18n::add_resource`) | 1.4 MB live | the current language only | **row E-27d** (already in the plan); no new card |
| `__DATA_CONST` of the binary | 1.4 MB dirty | yes (vtables and tables); only a smaller binary shrinks it | none |
| three curve tables | 0.19 MB | not in tray mode | below the card's 1 MB threshold; none |
| watch-folder registration, tray, menus, settings | 0.2 to 0.5 MB each | yes | below the threshold; none |

No new fix card is added: no owner outside the window system and the Fluent resources is above 1 MB, and the card says no change
is made without a number. NOT VERIFIED: the figures of the study (ColorSync 4.4 MB, 37,000 allocations) come from another
state of the app and are not repeatable here; the owner table counts live allocations at one moment (+30 s).
