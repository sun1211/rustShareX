# 07 · Image effects window, packager, confirmation

Behaviour: [`../../flow/14-editor-and-image-flows.md`](../../flow/14-editor-and-image-flows.md) §4. Entry format as in
[`01-app-shell.md`](01-app-shell.md). Source root: `$ORIG/ShareX.ImageEffectsLib/Presentation/`.

---

## S-FX-01 · Image effects

- **Original:** `ImageEffectsWindow.axaml(.cs)`, `ImageEffectsViewModel.cs`, `ImageEffectOptionsPanel.axaml(.cs)`, `GradientOptionsPanel.axaml(.cs)`, `ImageEffectCatalog.cs` · catalog [`ImageEffectsWindow`](../catalog/ImageEffectsWindow.md), [`ImageEffectsViewModel`](../catalog/ImageEffectsViewModel.md), [`ImageEffectOptionsPanel`](../catalog/ImageEffectOptionsPanel.md), [`GradientOptionsPanel`](../catalog/GradientOptionsPanel.md)
- **Opens from:** `ImageEffects` tool job (**tool mode**), task settings → Effects → "Image effects configuration…" and `.sxie` import (**preset mode**), after capture with "Show image effects window after capture" (**editor/dialog mode**).
- **Window:** title "ShareX - Image effects" (after a preview: "ShareX - Image effects - {W} × {H} - {ms} ms"), 1180 × 760, min 1040 × 620, centred.

```
┌ ShareX - Image effects - 1920 × 1080 - 42 ms ────────────────────────────────────────────────────────────┐
│ Presets  [＋][－][⧉][↑][↓]          │ Effects            [⟳] │ <Effect> options      │                    │
│ [My preset           ▾]             │ [Custom effect name  ] │ (generated editors)   │   preview image    │
│ [Preset name         ]              │ ☑ Canvas               │                       │   (checkered)      │
│                                     │ ☑ Drop shadow          │                       │   [progress]       │
│                                     │ ☐ Rounded corners      │                       │   error text       │
│                                     │ [＋][－][⧉][↑][↓][⌫]   │                       │                    │
├─────────────────────────────────────┴────────────────────────┴───────────────────────┴────────────────────┤
│ [📂 Open image...] [📋 Load from clipboard] [📦 Package preset...] [↗ Image effects page...]                │
│                                         [💾 Save image...] [⬆ Upload image] [Continue] [Close / Cancel]    │
└────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

| Area | Contents |
|---|---|
| Presets | header "Presets"; New preset (+), Remove preset (−), Duplicate preset, Move up, Move down; preset combo (display name or "Unnamed preset"); "Preset name" text box |
| Effects | header "Effects" + Refresh preview; "Custom effect name" text box; list (enable check box + name); Add effect (+) → context menu grouped by category (Adjustments, Manipulations, Drawings, Filters) → effect names; Remove effect, Duplicate effect, Move up, Move down, Clear effects (eraser; confirm "Clear all effects from the selected preset?") |
| Effect options panel | title "{effect} options" / "Effect options"; empty "Select an effect to edit its options." / "This effect has no configurable properties."; editors generated from the effect's properties: number, check box, enum combo, colour, text, point (X/Y pair), size (W/H pair), padding (L/T/R/B), gradient ("Edit gradient…" → gradient panel), file path ("Browse…", picker "Select {0}"); validation text |
| Gradient panel | "Direction" combo; "Color stops" + [Add stop]; rows: colour + offset + [Remove] |
| Preview | rendered result (checkered), progress while rendering, error text; click opens the result in the image viewer ("Image effects preview") |
| Footer | tool mode: Open image…, Load from clipboard, Save image…, Upload image; all modes: Package preset… (error "Enter a preset name before creating a package."), Image effects page… (docs); editor mode: Continue; Close (tool/preset) or Cancel (editor mode) |

- **Rebuild notes:** effect catalog, presets and `.sxie` are core (P2-06); editors are generated from the same effect schema
  as the editor's parameter dialog (S-ED-07) — one schema, two hosts.
- **Links:** F-FX-01..06 · P4-07 · flow 14 §4.

## S-FX-02 · Package image effect

- **Original:** `ImageEffectPackagerWindow.axaml(.cs)` · catalog [`ImageEffectPackagerWindow`](../catalog/ImageEffectPackagerWindow.md)
- **Window:** "ShareX - Package image effect", 680 wide, height to content, fixed, centred on owner.
- **Content:** "Package preset"; "Assets folder" + Browse… ("Select effect assets folder"); "Package file" + Browse… (save
  `*.sxie`, "Save image effect package"); "Overwrite an existing package" toggle; status ("The assets folder must be inside the
  ShareX image effects folder.", "Choose a package file path.", "A package already exists at this path. Enable overwrite to
  replace it.", "Package created successfully."); [Open effects folder] [Create package] [Close].
- **Links:** F-FX-* · P4-07, P2-06.

## S-FX-03 · Confirmation (image effects)

- **Original:** `ImageEffectsConfirmationWindow.axaml(.cs)` · catalog [`ImageEffectsConfirmationWindow`](../catalog/ImageEffectsConfirmationWindow.md)
- **Window:** "ShareX - Confirmation", 460 wide, height to content, fixed. Message (default "Continue?"), [Yes] [No].
- **Rebuild notes:** replace with the shared message box component (components.md).
- **Links:** F-FX-04 · P4-07.
