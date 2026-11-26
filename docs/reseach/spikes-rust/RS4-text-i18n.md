# RS4: text, fonts, RTL, complex scripts in egui; Fluent (card R0-13)

Machine: macOS 27.2.1, Apple silicon arm64, Rust 1.100.0, egui/eframe 0.37 (glow backend, real window), cosmic-text 0.19,
fluent-bundle 0.16, fluent-langneg 0.13. Spike: `spikes/rs4-text/` (own workspace). Images: `spikes/rs4-text/out/*.png`.
Reproduce:
```
cd spikes/rs4-text && cargo build --release
./target/release/eguirender <none|arial|system|noto|noto-nocjk> out/egui-<mode>.png   # real window + screenshot
./target/release/cosmic out/cosmic.png                                                # shaping reference
cargo test --release --test fluent -- --nocapture --test-threads=1
```
The 29 samples are the `$TS` `languages.ts` set (`src/lib.rs`), one UI sentence each.

## 1. egui text pipeline (0.37 uses `harfrust` + `skrifa`, so it shapes and runs bidi)
Compared by eye against cosmic-text (rustybuzz + unicode-bidi) at 20 px, see `out/compare.png`, `out/egui-noto.png`, `out/cosmic.png`.

| Check | egui 0.37 | cosmic-text 0.19 |
|---|---|---|
| Arabic / Persian joining and mark placement | correct | correct |
| Visual order of RTL runs, digits and brackets | correct | correct |
| RTL paragraph alignment (right edge, mirrored layout) | NOT done: RTL text is left-aligned like LTR | yes (the demo right-aligns by run) |
| Hebrew | correct with Noto; SF Hebrew system face shows stray mark artifacts (dot under letters and digits) | correct |
| Devanagari conjuncts (क्ष, श्री) | correct with Noto and Devanagari Sangam | correct |
| Thai (vowel/tone marks) | correct with Noto; marks slightly clipped by row height with system Thonburi (that face is missing on this macOS, fell back) | correct |
| Vietnamese stacked marks | wrong with system Helvetica/Arial Unicode fallbacks (marks misplaced), correct with Noto Sans | correct |
| CJK (ja, ko, zh-CN, zh-TW) | correct once a CJK face is present | correct |
| Per-locale Han variant (ja/zh-CN/zh-TW share code points) | NOT possible: fallback is by family order, no locale tag | via `Attrs` language |

So **egui is enough for glyph shaping**; the gaps are layout (RTL alignment/mirroring, per-locale Han) and which fonts are supplied.
Not tested: egui menus and tooltips in RTL (they share the same galley path), `TextEdit` caret movement in mixed bidi text
(only rendering of `مرحبا بالعالم Hello שלום` in a `TextEdit` was checked and is correct visually). Marked NOT VERIFIED.

## 2. Fonts: coverage, size, first frame
`FIRST_FRAME_MS` = process start to the end of the first `ui()` call (includes window + GL init), 5 runs per mode:

| Mode | Font bytes | First frame (ms, 5 runs) | Coverage result |
|---|---|---|---|
| none (egui defaults only) | 0 | 184 194 221 216 265 | Latin, Cyrillic (partial), no ar/he/hi/th/CJK (tofu) |
| `noto-nocjk` (Noto Sans + Arabic + Hebrew + Thai + Devanagari) | 1.16 MB | 187 187 197 212 215 | all 24 non-CJK samples correct |
| `noto` (above + SC, JP, KR, TC subset OTF) | 24.4 MB | 178 191 192 192 193 | all 29 correct (Han uses first CJK face) |
| `arial` (Arial Unicode.ttf, system) | 23.3 MB | 170 170 176 177 186 | all scripts drawn, Vietnamese/Hebrew mark issues |
| `system` (8 macOS faces) | 106 MB read | 181 186 187 196 209 | per-script ok, Vietnamese issue, Thonburi absent |

First-frame time is **not** sensitive to font count (mapped lazily; about 190 ms is window + GL start). Loading 24 MB of CJK
adds no measurable first-frame cost on this machine. Bundling cost is the file size:

| Font file | Raw | gzip -9 | xz -9e |
|---|---|---|---|
| NotoSans | 622 kB | 313 kB | 239 kB |
| NotoSansArabic | 235 kB | 98 kB | 78 kB |
| NotoSansDevanagari | 244 kB | 102 kB | 81 kB |
| NotoSansHebrew | 27 kB | 14 kB | 12 kB |
| NotoSansThai | 38 kB | 19 kB | 17 kB |
| NotoSansJP / KR / SC / TC (SubsetOTF) | 4.5 / 4.6 / 8.3 / 5.7 MB | 3.9 / 3.7 / 7.2 / 4.9 MB | 3.3 / 3.1 / 5.8 / 4.1 MB |

Non-CJK set ≈ 1.16 MB raw (0.45 MB xz): bundle it. CJK sets are 4.5-8.3 MB each, CJK glyph data does not compress: ship them
as optional downloadable font packs (like OCR language packs) and use system CJK faces (Hiragino, PingFang, Apple SD Gothic Neo,
Hiragino Sans GB, Arial Unicode) as the fallback until the pack is installed. Binary size of the egui test app: 14.6 MB (cosmic-text-only tool: 3.4 MB).

## 3. egui vs cosmic-text/parley
cosmic-text adds a second text stack with its own glyph cache, which egui does not consume (egui lays out its own galleys), so it
would only help for custom canvas text (editor annotations, R5-05). Since egui 0.37 already shapes with harfrust, **no integration
is needed for UI labels**. cosmic-text shaping of all 29 samples: 23 ms total (0.8 ms each), font database init 17 ms with 791
system faces. `parley` was not evaluated (not needed). For the editor text tool, re-evaluate in R5-05 (rich text and
per-locale `Attrs`).

## 4. Fluent (`fluent-bundle` concurrent, 6 tests, all pass)
- Plurals use CLDR rules: ru 1/21 one, 2/22 few, 5/11/25 many; pl 1/2/5/12/22; ar all six categories (0, 1, 2, 3, 11, 100).
- Placeholders with strings and numbers work; a missing argument renders `{$name}` and reports an error (log it, never panic).
- Default isolating marks add 4 chars (U+2068/2069 per placeholder pair): set `use_isolating(false)` or strip them for egui labels; for RTL
  sentences with embedded LTR names consider keeping them but render with a font that has the glyphs (they are invisible controls).
- Fallback: a missing key in `fr` resolved through the chain `[fr, en]`; `fluent-langneg` maps `es-MX`→`en` (when es not shipped) and `fr-CA`→`fr`.
- Live switch: replacing the bundle changes the next lookup, no restart (the `$TS` X11 deviation in the card).
- `concurrent::FluentBundle` is `Send + Sync`, usable from the tasks threads.
- A broken `.ftl` fails at `FluentResource::try_new`, so CI can validate every locale.

## Decisions (ADR 0012, 0013 drafts, Proposed)
- **0012:** Fluent (`fluent-bundle` concurrent + `fluent-langneg`), `.ftl` per language, English fallback chain, isolating off.
- **0013:** keep egui's own shaping (no cosmic-text/parley in the UI); bundle Noto non-CJK (1.2 MB) and CJK as optional packs with
  system-face fallback; RTL layout mirroring and per-locale Han variants are UI work (D-entry) not solved by the engine.

## NOT VERIFIED
- Windows and Linux system-font names and rendering: `cargo run --release --bin eguirender system out/x.png` on each OS (the list in `src/lib.rs` is macOS-only).
- RTL menus and `TextEdit` caret/selection in bidi text; mirrored RTL layout (needs a layout prototype in R5/R9-08).
- Per-locale Han glyph selection; Noto CJK static subsets sized to the UI string set.
- Memory (RSS) impact of loaded fonts: see RS8 for the process baseline.
