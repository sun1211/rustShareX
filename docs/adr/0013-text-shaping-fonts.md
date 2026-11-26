# 0013. Text shaping and fonts

- **Status:** Proposed (evidence: RS4 on macOS only; Windows and Linux NOT VERIFIED)
- **Date:** 2026-05
- **Card:** R0-13
- **Deciders:** owner

## Context
egui 0.37 must render 29 languages including Arabic, Persian, Hebrew, Hindi and Thai, plus CJK.

## Options
1. egui's built-in pipeline (harfrust + skrifa) with supplied fonts.
2. Integrate `cosmic-text` or `parley` for UI text.
3. Rely only on system fonts.

## Decision
Option 1. Shaping, joining and bidi ordering were correct for ar, fa, he, hi, th, vi with Noto fonts. Bundle Noto Sans, Arabic, Hebrew,
Thai, Devanagari (1.16 MB). CJK (4.5-8.3 MB per region) is an optional downloadable pack, with the system CJK face as fallback.
System-only fonts are not accepted as the default (Vietnamese and Hebrew mark errors with Arial Unicode and SF Hebrew).
`cosmic-text` is reserved for the editor text tool if R5-05 needs it.

## Consequences
- RTL paragraph alignment/mirroring and per-locale Han variants are not provided by egui: a D-entry and UI work in R9-08.
- Font size is the only cost; first-frame time did not change (about 190 ms in all modes).
- Windows/Linux rendering and RTL menus/caret are NOT VERIFIED before Acceptance.
- Evidence: `docs/reseach/spikes-rust/RS4-text-i18n.md` §1-3.
