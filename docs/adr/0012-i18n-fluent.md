# 0012. Internationalisation with Fluent

- **Status:** Proposed (evidence: RS4 on macOS, `tests/fluent.rs` 6/6)
- **Date:** 2026-05
- **Card:** R0-13
- **Deciders:** owner

## Context
`$TS` ships 29 languages (3 RTL) with plurals and placeholders and switches language live. The port needs a catalogue format and runtime usable from egui and the task threads.

## Options
1. Fluent (`fluent-bundle`, `.ftl`).
2. gettext / `.po`.
3. Hand-rolled JSON maps like `$TS`.

## Decision
Fluent with `fluent-bundle::concurrent::FluentBundle` and `fluent-langneg`: one `.ftl` per language embedded in the binary,
a fallback chain `[active, en]`, language negotiation for regional tags, `use_isolating(false)` for UI strings, missing arguments logged.
A broken `.ftl` is a CI failure.

## Consequences
- Plurals follow CLDR (ru, pl, ar verified); the `$TS` JSON catalogues need a conversion step (card to be added to R9-08).
- Live switch is a bundle swap; no restart.
- Translators need Fluent syntax; keys missing in a language fall back to English.
- Evidence: `docs/reseach/spikes-rust/RS4-text-i18n.md` §4.
