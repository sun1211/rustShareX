//! Bundled fonts and the fallback chain (ADR 0013, RS4).
//!
//! egui shapes with harfrust, which gets Arabic joining, Devanagari conjuncts, Thai marks and bidi ordering right
//! when the face has the glyphs. Noto Sans plus the Arabic, Hebrew, Thai and Devanagari faces are bundled (≈1.16 MB);
//! CJK is an optional downloadable pack and the OS face is the fallback. System-only fonts are not the default.

use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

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

/// egui's default fonts with the bundled set added: first in the proportional stack, last in the monospace one.
pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    // Register every bundled face under its name
    for face in &BUNDLED {
        fonts
            .font_data
            .insert(face.name.to_owned(), Arc::new(FontData::from_static(face.bytes)));
    }
    let names: Vec<String> = BUNDLED.iter().map(|f| f.name.to_owned()).collect();
    // Proportional text prefers the bundled faces, then egui's (emoji, symbols)
    if let Some(stack) = fonts.families.get_mut(&FontFamily::Proportional) {
        stack.splice(0..0, names.iter().cloned());
    }
    // Code keeps its monospace face first and falls back to the bundled scripts
    if let Some(stack) = fonts.families.get_mut(&FontFamily::Monospace) {
        stack.extend(names);
    }
    fonts
}

/// Installs [`definitions`] on the context (call once at startup; takes effect next pass).
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(definitions());
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use egui::{Color32, FontId};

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

    /// Covers: [F-FONTS] the stacks: bundled faces lead the proportional family and trail the monospace one.
    #[test]
    fn stacks_put_bundled_faces_in_the_right_place() {
        let defs = definitions();
        let proportional = &defs.families[&FontFamily::Proportional];
        let monospace = &defs.families[&FontFamily::Monospace];
        assert_eq!(proportional.first().map(String::as_str), Some("sx-noto-sans"));
        assert_eq!(
            proportional[..5].iter().map(String::as_str).collect::<Vec<_>>(),
            BUNDLED.map(|f| f.name)
        );
        // egui's own faces are still there as fallbacks
        assert!(proportional.len() > 5);
        assert_ne!(monospace.first().map(String::as_str), Some("sx-noto-sans"));
        assert_eq!(
            monospace.last().map(String::as_str),
            Some("sx-noto-sans-devanagari")
        );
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
