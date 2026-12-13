# 0022 · A platform trait for the macOS menu bar and the Dock menu

- **Status:** Proposed
- **Date:** 2026-12-13
- **Card:** R-19 (`docs/plan/v3/08-task-cards.md`, question Q6)
- **Deciders:** owner (+ agent)

## Context

`build_application_menu` and `build_dock_menu` (`features/domain/tray`) were built and tested but never shown: the app only
set a tray menu. `$TS` hands Electron a template (`Menu.setApplicationMenu`, `app.dock.setMenu`). No existing platform trait
fits: `Tray` has one flat menu of rows with no separators, shortcuts or OS-supplied entries, and belongs to the status icon.

## Options

| Option | Pros | Cons |
|---|---|---|
| A. New trait `AppMenus` (`set_application_menu`, `set_dock_menu`) over a small entry type; `muda` (already a dependency) builds the menus; clicks use the process-wide menu-event handler of the tray | Same split as `Tray`: a `Send + Sync` state model, a main-thread host, a fake; no new crate | The Dock menu needs one Objective-C runtime call (below) |
| B. Extend `Tray` with a second and third menu | No new trait | Mixes three unrelated surfaces; the tray rows cannot carry separators or shortcuts |
| C. `objc2-app-kit` `NSMenu` directly, no `muda` | One toolkit less | Re-implements the row conversion and the click routing `muda` already gives the tray |

## Decision

A. `crates/platform/src/app_menus.rs` holds the trait and the entry type (`Item`, `Standard`, `Separator`, `Submenu` with a
role). `fake::FakeAppMenus` records both menus. `native::desktop::app_menus` has `NativeAppMenus` (state) and `AppMenusHost`
(main thread; `muda::Menu::init_for_nsapp` for the bar, the Window and Help roles after it is installed). A click on any row
reaches the app as `TrayEvent::MenuItem(id)`, because `muda` has one event handler per process (`route_menu_events`). The
`tray` feature builds the entries (`native_menus`) from the same tree as the tray, so Capture, Tools and Recent are the tray's
own rows.

AppKit has no setter for the Dock menu: it asks the application delegate for `-applicationDockMenu:`. `winit` owns the
delegate (`WinitApplicationDelegate`) and does not implement the method, so `native::macos::dock_menu` adds it once to the
delegate's class with `class_addMethod` and answers with the retained `NSMenu` `muda` built. If a later `winit` implements it,
the hook refuses and says so in the log.

## Consequences

- The Dock hook is `unsafe` (two blocks, each with a SAFETY comment) in the folder where `unsafe` is allowed. It depends on
  `winit` keeping `NSApp.delegate` as one class for the whole run.
- Non-macOS systems keep the state and show nothing.
- The standard entries (Services, Hide Others, Show All, Close Window, Window) use the OS text; only "Hide ShareX" is
  translated by the app.
- **Deviation from the spec (S-NEW-05 lists an Edit menu): there is none.** `winit`'s view implements `keyDown:` only, with
  no `copy:`, `paste:` or `performKeyEquivalent:`. A menu row on ⌘C or ⌘V takes the key press before the view sees it and
  sends `copy:` or `paste:` to a responder chain that does not answer, so egui would never get the key. The trait has the
  `Undo`..`SelectAll` entries so the menu can be added once the app turns a click into `egui::Event::Copy`, `Cut` and `Paste`.
  Not verified on a display: the claim comes from reading `winit` 0.30 and `muda` 0.22.
- Check: `cargo test -p sx-platform --features fake` and `-p sx-feature-tray` (to be written by the owner); by hand on macOS:
  `cargo run -p sharex-desktop`, look at the menu bar, right-click the Dock icon.
