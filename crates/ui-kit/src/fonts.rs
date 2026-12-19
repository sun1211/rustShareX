//! Bundled fonts and the fallback chain (ADR 0013, RS4; the UI face and the weights are plan v4/03 F-0 / F-1).
//!
//! egui shapes with harfrust, which gets Arabic joining, Devanagari conjuncts, Thai marks and bidi ordering right
//! when the face has the glyphs. Noto Sans plus the Arabic, Hebrew, Thai and Devanagari faces are bundled (≈1.16 MB)
//! as the script fallbacks; CJK is an optional downloadable pack and the OS face is the last fallback.
//!
//! **The UI face follows the design's font stack** (`--sx-font-sans`: Inter, then the system UI font). Inter (variable, OFL)
//! is bundled. On macOS the stack falls through to `system-ui` when Inter is not installed, which is SF Pro, so
//! [`install_for_app`] loads `/System/Library/Fonts/SFNS.ttf` there (mapped at run time, never bundled and not copied to the
//! heap). Both are variable
//! fonts: the design's weights (400, 450, 500, 600, 700) are one family each, the same file with a different `wght`
//! coordinate, so `FontId::new(size, weight_family(600))` draws semibold in every egui path (labels, `TextEdit`, painter).

use egui::epaint::text::{Blob, FontTweak, VariationCoords};
use egui::{FontData, FontDefinitions, FontFamily};
use std::path::Path;
use std::sync::Arc;
use sx_platform::fs::FileMapper;

/// The weights the kit uses (`--sx-weight-*`, plus the 450 of `.navrail .ni`).
pub const WEIGHTS: [u16; 5] = [400, 450, 500, 600, 700];

/// The bundled UI face: Inter 4.1 variable (`wght` 100–900, `opsz` 14–32), SIL OFL (`assets/fonts/OFL-Inter.txt`).
const UI_FONT: &[u8] = include_bytes!("../assets/fonts/InterVariable.ttf");

/// Where the macOS system UI font (SF Pro, variable) lives.
const MAC_SYSTEM_UI_FONT: &str = "/System/Library/Fonts/SFNS.ttf";

/// The optical size SF Pro is set to for UI text: `opsz` 17 is its "Text" master, which Chromium picks for 13 px text.
const SYSTEM_OPTICAL_SIZE: f32 = 17.0;

/// One bundled face.
#[derive(Debug, Clone, Copy)]
pub struct Face {
    /// Name in the egui registry.
    pub name: &'static str,
    /// The font file.
    pub bytes: &'static [u8],
    /// A sample the face must be able to draw (tested).
    pub sample: &'static str,
}

/// The bundled set, in fallback order.
pub const BUNDLED: [Face; 5] = [
    Face {
        name: "sx-noto-sans",
        bytes: include_bytes!("../assets/fonts/NotoSans.ttf"),
        sample: "Hello Tiếng Việt Ελληνικά Кириллица",
    },
    Face {
        name: "sx-noto-sans-arabic",
        bytes: include_bytes!("../assets/fonts/NotoSansArabic.ttf"),
        sample: "مرحبا بالعالم",
    },
    Face {
        name: "sx-noto-sans-hebrew",
        bytes: include_bytes!("../assets/fonts/NotoSansHebrew.ttf"),
        sample: "שלום עולם",
    },
    Face {
        name: "sx-noto-sans-thai",
        bytes: include_bytes!("../assets/fonts/NotoSansThai.ttf"),
        sample: "สวัสดีชาวโลก",
    },
    Face {
        name: "sx-noto-sans-devanagari",
        bytes: include_bytes!("../assets/fonts/NotoSansDevanagari.ttf"),
        sample: "नमस्ते दुनिया",
    },
];

/// Operating system hint for small chrome differences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsHint {
    /// Windows.
    Win,
    /// macOS.
    Mac,
    /// Linux and other Unix.
    Linux,
}

impl OsHint {
    /// The OS this binary was built for.
    pub fn current() -> Self {
        get_os_hint(std::env::consts::OS)
    }

    /// The name of the primary modifier key in shortcut hints (`Ctrl` or `⌘`).
    pub fn modifier_label(self) -> &'static str {
        // macOS uses Command, everything else Control
        match self {
            Self::Mac => "⌘",
            Self::Win | Self::Linux => "Ctrl",
        }
    }
}

/// Maps a Rust `OS` constant (`"macos"`, `"windows"`, …) to the hint.
pub fn get_os_hint(os: &str) -> OsHint {
    // Anything that is not Windows or macOS behaves like Linux
    match os {
        "macos" => OsHint::Mac,
        "windows" => OsHint::Win,
        _ => OsHint::Linux,
    }
}

/// The weight of [`WEIGHTS`] nearest to `weight` (a CSS weight such as 800 has no face of its own).
fn get_nearest_weight(weight: u16) -> u16 {
    // The list is never empty, so the fallback is only for the type
    WEIGHTS
        .iter()
        .copied()
        .min_by_key(|w| w.abs_diff(weight))
        .unwrap_or(400)
}

/// Name of the family of a weight in the egui registry.
fn get_family_name(weight: u16) -> String {
    format!("sx-w{weight}")
}

/// The font of `size` points at `weight` (a CSS `font: <weight> <size>` pair).
pub fn font(size: f32, weight: u16) -> egui::FontId {
    egui::FontId::new(size, weight_family(weight))
}

/// The family that draws text at `weight`: the UI face at that `wght`, then the script fallbacks and egui's own faces.
pub fn weight_family(weight: u16) -> FontFamily {
    FontFamily::Name(Arc::from(get_family_name(get_nearest_weight(weight))))
}

/// The UI face at one weight: the shared bytes and the axis values CSS would set for `font-weight` (`font-optical-sizing:
/// auto` for the system face).
fn get_ui_face(bytes: &Blob, weight: u16, system: bool) -> FontData {
    let mut coords = VariationCoords::new([(b"wght", f32::from(weight))]);
    // SF Pro's optical size axis defaults to the display master; UI text wants the text master
    if system {
        coords.push(b"opsz", SYSTEM_OPTICAL_SIZE);
    }
    FontData::from_blob(bytes.clone(), 0).tweak(FontTweak {
        coords,
        ..FontTweak::default()
    })
}

/// The system UI font as the mapper gives it (a mapping of the file, not a copy: the 7.9 MB stay out of the footprint);
/// `None` when the OS has none we can use (everything but macOS) or it cannot be mapped. The mapping lives as long as the
/// definitions that hold it, so dropping them releases it.
fn get_system_ui_font(mapper: &dyn FileMapper) -> Option<Blob> {
    // Only macOS has a variable system UI font at a fixed path
    if OsHint::current() != OsHint::Mac {
        return None;
    }
    mapper.map(Path::new(MAC_SYSTEM_UI_FONT)).ok()
}

/// egui's default fonts with the bundled set added: the UI face per weight first in the proportional family, the script
/// faces after it, egui's own faces (emoji, symbols) last; the same set trails the monospace family.
///
/// This is the deterministic set (the bundled UI face): tests use it. The app uses [`definitions_for_app`].
pub fn definitions() -> FontDefinitions {
    build_definitions(None)
}

/// [`definitions`] with the system UI font where the design's font stack reaches it (SF Pro on macOS), mapped by `mapper`.
pub fn definitions_for_app(mapper: &dyn FileMapper) -> FontDefinitions {
    build_definitions(get_system_ui_font(mapper))
}

/// The registry for a UI face: `system` is the OS face, `None` the bundled Inter.
fn build_definitions(system: Option<Blob>) -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    // Register every bundled script face under its name
    for face in &BUNDLED {
        fonts
            .font_data
            .insert(face.name.to_owned(), Arc::new(FontData::from_static(face.bytes)));
    }
    let scripts: Vec<String> = BUNDLED.iter().map(|f| f.name.to_owned()).collect();
    // One entry per weight: the same bytes with its own `wght`; the family lists it before the fallbacks
    let is_system = system.is_some();
    let bytes = system.unwrap_or_else(|| Arc::new(UI_FONT));
    // One font entry and one family per design weight
    for weight in WEIGHTS {
        let face = format!("sx-ui-w{weight}");
        fonts
            .font_data
            .insert(face.clone(), Arc::new(get_ui_face(&bytes, weight, is_system)));
        let mut stack = vec![face.clone()];
        stack.extend(scripts.iter().cloned());
        // egui's own faces come last (emoji, symbols)
        if let Some(egui_stack) = fonts.families.get(&FontFamily::Proportional) {
            stack.extend(egui_stack.iter().cloned());
        }
        fonts
            .families
            .insert(FontFamily::Name(Arc::from(get_family_name(weight))), stack);
        // The plain proportional family is the regular weight
        if let (400, Some(proportional)) = (weight, fonts.families.get_mut(&FontFamily::Proportional)) {
            proportional.insert(0, face);
            proportional.splice(1..1, scripts.iter().cloned());
        }
    }
    // Code keeps its monospace face first and falls back to the bundled scripts
    if let Some(stack) = fonts.families.get_mut(&FontFamily::Monospace) {
        stack.extend(scripts);
    }
    fonts
}

/// Key of the flag that says a context already has the kit's fonts.
const INSTALLED_KEY: &str = "sx-ui-kit-fonts-installed";

/// Records that the context has the kit's fonts, so [`ensure_installed`] leaves them alone.
fn mark_installed(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::unique(INSTALLED_KEY), true));
}

/// Installs [`definitions`] on the context (the bundled faces only: tests, and every OS without a system UI font we can use).
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(definitions());
    mark_installed(ctx);
}

/// Installs [`definitions_for_app`] on the context (call once at startup, before the theme is applied; takes effect next
/// pass).
pub fn install_for_app(ctx: &egui::Context, mapper: &dyn FileMapper) {
    ctx.set_fonts(definitions_for_app(mapper));
    mark_installed(ctx);
}

/// Installs the bundled faces unless the context already has the kit's fonts; [`crate::theme::Theme::apply`] calls it so that
/// no window can paint with a weight family that does not exist.
pub(crate) fn ensure_installed(ctx: &egui::Context) {
    // A context that was set up by `install` or `install_for_app` keeps its choice
    let done = ctx.data(|data| {
        data.get_temp::<bool>(egui::Id::unique(INSTALLED_KEY))
            .unwrap_or(false)
    });
    // Only a context without the kit's fonts gets the bundled ones
    if !done {
        install(ctx);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use egui::{Color32, FontId};
    use sx_platform::fs::ReadingFileMapper;

    /// Runs one empty pass and drops its texture deltas (nothing renders them).
    fn run_pass(ctx: &egui::Context) {
        let mut output = ctx.run_ui(egui::RawInput::default(), |_ui| {});
        output.textures_delta.clear();
    }

    /// A context with the fonts installed and one pass run so they are live.
    fn ready_context() -> egui::Context {
        let ctx = egui::Context::default();
        install(&ctx);
        run_pass(&ctx);
        ctx
    }

    /// Covers: [F-FONTS] the bundled set is exactly Latin, Arabic, Hebrew, Thai and Devanagari, and non-empty.
    #[test]
    fn bundled_set_is_the_adr_0013_set() {
        assert_eq!(BUNDLED.len(), 5);
        assert!(BUNDLED.iter().all(|f| f.bytes.len() > 10_000));
        // About 1.16 MB in total, as RS4 measured
        let total: usize = BUNDLED.iter().map(|f| f.bytes.len()).sum();
        assert!((1_000_000..1_300_000).contains(&total), "{total}");
    }

    /// Covers: [F-FONTS] the stacks: the UI face leads the proportional family, the script faces follow it and trail the
    /// monospace one; every weight family is its own UI face first, then the same fallbacks.
    #[test]
    fn stacks_put_bundled_faces_in_the_right_place() {
        let defs = definitions();
        let proportional = &defs.families[&FontFamily::Proportional];
        let monospace = &defs.families[&FontFamily::Monospace];
        assert_eq!(proportional.first().map(String::as_str), Some("sx-ui-w400"));
        assert_eq!(
            proportional[1..6].iter().map(String::as_str).collect::<Vec<_>>(),
            BUNDLED.map(|f| f.name)
        );
        // egui's own faces are still there as fallbacks
        assert!(proportional.len() > 6);
        assert_ne!(monospace.first().map(String::as_str), Some("sx-noto-sans"));
        assert_eq!(
            monospace.last().map(String::as_str),
            Some("sx-noto-sans-devanagari")
        );
        // Each weight has its own family: its UI face, the scripts, then egui's faces
        for weight in WEIGHTS {
            let stack = &defs.families[&weight_family(weight)];
            assert_eq!(
                stack.first().map(String::as_str),
                Some(format!("sx-ui-w{weight}").as_str())
            );
            assert_eq!(stack[1], "sx-noto-sans");
        }
    }

    /// Covers: [F-WEIGHT] a weight that has no face (CSS 800, 300) maps to the nearest one.
    #[test]
    fn a_weight_without_a_face_maps_to_the_nearest() {
        assert_eq!(weight_family(300), weight_family(400));
        assert_eq!(weight_family(800), weight_family(700));
        assert_eq!(weight_family(560), weight_family(600));
        assert_eq!(weight_family(449), weight_family(450));
    }

    /// Covers: [F-WEIGHT] the face the app uses on macOS (SF Pro, what Electron's `system-ui` resolves to) also draws the
    /// four weights; skipped where the file does not exist.
    #[test]
    fn the_system_face_draws_the_weights_too() {
        // Only macOS has the file
        if !std::path::Path::new(MAC_SYSTEM_UI_FONT).exists() {
            eprintln!("NOT VERIFIED: {MAC_SYSTEM_UI_FONT} missing on this OS");
            return;
        }
        let ctx = egui::Context::default();
        ctx.set_fonts(definitions_for_app(&ReadingFileMapper));
        run_pass(&ctx);
        let width = |weight: u16| {
            ctx.fonts_mut(|f| {
                f.layout_no_wrap(
                    "Save changes and close".to_owned(),
                    FontId::new(13.0, weight_family(weight)),
                    Color32::WHITE,
                )
                .rect
                .width()
            })
        };
        assert!(width(500) > width(400), "{} vs {}", width(500), width(400));
        assert!(width(700) > width(600), "{} vs {}", width(700), width(600));
        // The system face is the one in use, not the bundled Inter
        let defs = definitions_for_app(&ReadingFileMapper);
        assert!(defs.font_data["sx-ui-w400"].bytes().len() > 5_000_000);
    }

    /// Covers: [F-FONTS] every script of ADR 0013 can be drawn: no missing glyph in any sample.
    #[test]
    fn every_script_has_glyphs() {
        let ctx = ready_context();
        let font = FontId::proportional(13.0);
        // Each face's sample, plus a Vietnamese line with stacked marks
        for face in &BUNDLED {
            let ok = ctx.fonts_mut(|f| f.has_glyphs(&font, face.sample));
            assert!(ok, "{} lacks glyphs for {}", face.name, face.sample);
        }
        // Mono text can draw them too, through the fallback
        let mono = FontId::monospace(12.0);
        assert!(ctx.fonts_mut(|f| f.has_glyphs(&mono, "שלום مرحبا")));
    }

    /// Covers: [F-FONTS] without the bundle, Arabic would be tofu: the check above is not vacuous.
    #[test]
    fn default_egui_fonts_lack_arabic() {
        let ctx = egui::Context::default();
        run_pass(&ctx);
        let font = FontId::proportional(13.0);
        assert!(!ctx.fonts_mut(|f| f.has_glyphs(&font, "مرحبا")));
    }

    /// Covers: [F-FONTS] shaping runs: Arabic text gets a width, and joining makes it narrower than isolated forms.
    #[test]
    fn arabic_text_is_shaped_not_just_mapped() {
        let ctx = ready_context();
        let font = FontId::proportional(20.0);
        let width = |text: &str| {
            ctx.fonts_mut(|f| {
                f.layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
                    .rect
                    .width()
            })
        };
        // Joined word versus the same letters separated by spaces
        let joined = width("مرحبا");
        let spaced = width("م ر ح ب ا");
        assert!(joined > 10.0);
        assert!(joined < spaced);
        // Empty text has no width
        assert_eq!(width(""), 0.0);
    }

    /// Covers: [F-WEIGHT] design `--sx-weight-*`: the same text is wider at 600 than at 400 and wider at 700 than at 600, so the
    /// four weights of the design are really drawn (before F-1 every weight drew the one Regular face).
    #[test]
    fn heavier_weights_draw_wider_text() {
        // One width per weight, measured with the same text at the same size
        // The weights are compared in pairs below
        let ctx = ready_context();
        let width = |weight: u16| {
            ctx.fonts_mut(|f| {
                f.layout_no_wrap(
                    "Save changes and close".to_owned(),
                    FontId::new(13.0, weight_family(weight)),
                    Color32::WHITE,
                )
                .rect
                .width()
            })
        };
        let (w400, w500, w600, w700) = (width(400), width(500), width(600), width(700));
        assert!(w500 > w400, "500 {w500} vs 400 {w400}");
        assert!(w600 > w500, "600 {w600} vs 500 {w500}");
        assert!(w700 > w600, "700 {w700} vs 600 {w600}");
    }

    /// Covers: [F-FONTS] the OS hint maps names, defaults to Linux, and the modifier label follows it.
    #[test]
    fn os_hint_and_modifier_labels() {
        assert_eq!(get_os_hint("macos"), OsHint::Mac);
        assert_eq!(get_os_hint("windows"), OsHint::Win);
        assert_eq!(get_os_hint("linux"), OsHint::Linux);
        assert_eq!(get_os_hint("freebsd"), OsHint::Linux);
        assert_eq!(get_os_hint(""), OsHint::Linux);
        assert_eq!(OsHint::Mac.modifier_label(), "⌘");
        assert_eq!(OsHint::Win.modifier_label(), "Ctrl");
        // The current OS is one of the three
        assert_eq!(OsHint::current(), get_os_hint(std::env::consts::OS));
    }
}
