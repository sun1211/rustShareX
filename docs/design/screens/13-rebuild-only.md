# 13 · Rebuild-only screens (S-NEW-*)

Screens the original ShareX 21 does not have but the cross-platform rebuild needs. They follow the design system and
component rules of the original screens (`../design-system.md`, `../components.md`) so they look native to the app.
Entry format as in [`01-app-shell.md`](01-app-shell.md); each has a plan card and an E2E owner like every other S-ID.
No reference screenshot exists (P0-12b); P7-26 reviews them against this description.

---

## S-NEW-01 · Permissions onboarding (first run)

- **Platforms:** macOS (Screen Recording, Accessibility, Input Monitoring, Microphone, Camera); Linux Wayland (portal
  permission and restore token); Windows: not shown unless a hotkey failed to register.
- **Opens from:** first run after the start screen (S-SHELL-05); "Run setup again" on S-NEW-02.
- **Layout:** centred card 640 × 520 (min 560 × 460): title "Let ShareX capture your screen", subtitle "ShareX needs a few
  permissions. You can change them later in Settings → Checklist."; one row per permission: icon, name, why it is needed
  ("Screen Recording — capture screenshots and recordings", "Accessibility — detect windows and move the cursor with the
  arrow keys in region capture", "Input Monitoring — mouse highlighter", "Microphone / Camera — recording with audio and
  camera"), status chip (Granted / Not granted / Not needed), [Open System Settings] per row; footer [Skip] [Continue].
- **States:** all granted (Continue primary); some missing (rows highlighted, Continue still allowed); macOS requires an app
  restart after granting Screen Recording → banner "Restart ShareX to apply" + [Restart].
- **Start behaviour (macOS):** while Screen Recording is not granted, the start also opens its System Settings pane by itself, right
  after the window so the pane ends up in front of it; the OS prompt comes first, which lists ShareX in the pane. Nothing opens when
  Screen Recording is granted (a missing Accessibility keeps its own OS prompt). It repeats at every start until granted, like the window.
- **Opening the running app again (macOS):** a Dock icon click or a second launch without arguments checks the permissions again, by the same rule
  as a start; while one is missing the window comes back (or comes forward if it is open). The OS prompts and the System Settings pane stay with the
  start. A second launch that has a job to run does not open it.
- **Keyboard:** Tab order rows → footer; Esc = Skip.
- **Links:** P3-22 · E2E P3-27 (permission states stubbed through `PermissionInspector`).

## S-NEW-02 · Checklist page (application settings)

- **Platforms:** desktop.
- **Opens from:** Application settings navigation "Checklist" (S-SET-01), toast "Permission needed: <permission>. Click to open the Checklist." (a capture failed for a missing permission; a click on it
  opens this page, also when Application settings are open on another page), tray
  tooltip when a capture fails for a permission.
- **Layout (v2 design, `sharex-design.html` S-SET-01 · Checklist):** a settings page titled "Checklist" with one card "Checklist". The card
  heading has a ghost icon [Refresh status] button at its right end (`.btn.icon.ghost.sm`, refresh-cw; its icon spins while the read runs, a
  still dimmed icon under reduced motion). Under it the intro "Things ShareX needs from this computer. Fix anything marked as not granted.",
  the list (`.chk-list`) and the legend "Legend: Granted · Needs attention · Not granted · Not needed". One row (`.chk-item`) per item, in this
  order: Screen Recording (monitor), Accessibility (scan-eye), Input Monitoring (mouse-pointer-click), Microphone (mic), Camera (camera),
  FFmpeg (film; found path + version below the reason), Global hotkeys (keyboard; failed count). Each row: a 32 px status tile (green / amber /
  red / grey), name, reason, a 130 px badge slot (Granted + circle-check, Needs attention + triangle-alert, Not granted + circle-x, Not needed
  + minus) and a 170 px button slot holding [Open System Settings] (external-link) on Screen Recording, Accessibility and Input Monitoring; the
  slot is empty on the other rows so the badges line up.
- **Row click:** every permission row opens its System Settings pane when clicked, so Microphone and Camera, which have no button (also while
  "Not needed"), still lead to the pane where they are granted. Rows that open a pane show a pointer and a hover background; the rows without a
  button are keyboard buttons (Tab, Enter / Space). The button of a row stops its own click, so a pane opens once. FFmpeg and hotkeys do not open
  anything.
- **Refresh:** reads permissions, FFmpeg and hotkeys again (the page also reads them whenever the window regains focus). The icon spins for at
  least 0.6 s so a quick read is still seen; a second press while it spins is ignored; a failed read ends the spin and keeps the rows shown.
- **Not built yet:** system audio (available / not available on this OS version), OCR language packs (installed list, [Manage…] → S-NEW-09),
  updates (channel, last check) and the FFmpeg [Download] [Choose path…] buttons (→ S-NEW-06): the v2 design shows none of them.
- **Links:** P3-22, P6-01, P7-01 · E2E P3-27.

## S-NEW-03 · Import from an existing ShareX

- **Platforms:** desktop (Windows: also DPAPI decryption); web/mobile: `.sxb` import only.
- **Opens from:** Application settings → Settings page "Import from an existing ShareX…"; first run when an original
  personal folder is detected ("We found ShareX settings in Documents\ShareX. Import them?").
- **Layout:** wizard 720 × 560: step 1 **Source** (detected folders list + [Browse…]; `.sxb` file option); step 2
  **What to import** (☑ Settings ☑ Workflows and hotkeys ☑ Destinations and accounts ☑ Custom uploaders ☑ History ☑ Image
  effects; secrets note "Passwords and tokens are moved to the system keychain"); step 3 **Progress** (per item);
  → S-NEW-04 report. Footer [Back] [Next/Import] [Cancel].
- **States:** nothing found; folder unreadable; import running (cancel disabled after secrets are written); done.
- **Links:** P1-32, P3-19, P7-22 · E2E P3-27.

## S-NEW-04 · Import report

- **Platforms:** desktop, web, mobile (after any import).
- **Layout:** sections with counts and expandable lists: **Imported**; **Skipped** (reason); **Inert on this machine**
  (path/device/font values kept but not usable here, flow 02 §10); **Secrets to re-enter** (DPAPI blobs on non-Windows;
  link per destination page); **Accounts to reconnect** (OAuth tokens issued to the original app, X12; [Reconnect]
  per account); **Integrations to re-apply** (shell menus, file types, startup — OS state, [Open Integration page]);
  [Copy report] [Close].
- **Links:** P5-22, P1-32 · E2E P5-21 (accounts) and P3-27 (settings).

## S-NEW-05 · macOS application menu, Dock menu; Linux tray fallback

- **Platforms:** macOS (menu bar always exists; Dock icon); Linux without a StatusNotifier host.
- **macOS application menu:** ShareX (About ShareX, Check for Updates…, Settings… ⌘,, Services ▸, Hide ShareX ⌘H, Hide
  Others, Show All, Quit ShareX ⌘Q) · File (Upload file… ⌘U, Upload from clipboard ⌘⇧V, Close Window ⌘W) · Edit (standard)
  · Capture (the S-SHELL-02 Capture submenu) · Tools (categories of S-SHELL-03) · Window (standard) · Help (ShareX docs,
  Report an issue). The editor's Ctrl+H "toggle toolbars" becomes ⌘⌥H because ⌘H is Hide (P4-02).
- **Dock menu:** Capture region, Capture screen, Start/Stop recording, Upload from clipboard, Open history, recent items.
- **Dock icon click:** shows the main window (S-SHELL-01).
- **Linux tray fallback:** with no tray host, closing the main window minimizes instead of hiding to tray, and the first
  time a hint explains "Your desktop has no system tray; ShareX stays in the taskbar".
- **Links:** P7-16, P3-06 · E2E P7-25 (menu template read through `app.evaluate`).

## S-NEW-06 · FFmpeg missing prompt

- **Platforms:** desktop.
- **Opens from:** any recording or video tool when FFmpeg is not found (`CheckFFmpeg`); Checklist row.
- **Layout:** dialog 520 wide: title "FFmpeg is required", text "Screen recording and video tools use FFmpeg. ShareX can
  download it for you ({size}, {licence}) or use an existing copy."; [Download] (→ S-COM-09 progress, checksum verified)
  [Choose ffmpeg…] [Cancel]; link "About FFmpeg licences".
- **States:** download failed (checksum or network) with [Retry]; offline.
- **Links:** P6-01, D14, X10 · E2E P7-25.

## S-NEW-07 · Web shell

- **Platforms:** web.
- **Routes:** `/` (main: recent tasks, "Capture" button → browser screen picker, "Paste or drop an image" area), `/editor`,
  `/tools/<tool>`, `/history`, `/image-history`, `/settings/<page>`, `/destinations`, `/oauth-callback`.
- **Capture prompt:** explanation before `getDisplayMedia` ("Your browser will ask which screen, window or tab to share.
  ShareX takes one frame and stops sharing."), then the in-page region overlay on the frame (S-CAP-01 web variant).
- **Install / offline:** install banner when the PWA is installable; offline banner; update-available banner (new service
  worker) with [Reload].
- **Responsive:** below 600 px the navigation becomes a bottom bar and dialogs become bottom sheets.
- **Links:** P8-01, P8-03, P8-09 · web E2E P8-08/P8-09.

## S-NEW-08 · Mobile Home and navigation

- **Platforms:** Android, iOS.
- **Layout:** tab bar Home · History · Tools · Settings; Home = recent uploads list (thumbnail, URL, copy/share buttons) +
  primary actions (Pick image, Paste, Android: Capture screen / Record screen) + the "Shared to ShareX" progress sheet;
  Destinations and Workflows under Settings.
- **Share flow sheet:** workflow picker (default preselected), progress, result URL with [Copy] [Share] [Open].
- **Links:** P9-01, P9-04, P9-09 · Maestro P9-10.

## S-NEW-09 · OCR language packs

- **Platforms:** desktop, web (Tesseract); mobile uses the OS engines (no packs).
- **Opens from:** first OCR without a pack for the chosen language; Checklist row; OCR window language picker "Manage
  languages…".
- **Layout:** list of languages (name, code, size, installed / not installed), [Download] / [Remove] per row, licence
  notice (Apache-2.0 data), progress per download, offline error.
- **Links:** P7-01, X8 · E2E P7-24.

## S-NEW-10 · Server trust prompt (FTPS / SFTP)

- **Platforms:** desktop, CLI (as a terminal prompt or `--trust` flag).
- **Opens from:** first connection to an FTPS/SFTP account, or when its pinned certificate / host key changed (X9).
- **Layout:** dialog: title "Verify the server" / "The server's identity changed"; host, port, fingerprint (SHA-256), for
  FTPS the certificate subject/issuer/validity; text explaining the risk; [Trust and continue] [Cancel upload]. Cancelling
  keeps the file (convention §11.4).
- **Links:** P5-11, ADR 0022 · E2E P5-21.
