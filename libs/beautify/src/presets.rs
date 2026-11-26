//! The gradient presets of the editor's Background panel, in the original order.
//!
//! Original: `MainViewModel.BuildGradientPresets`. Ported from: `$TS packages/core/src/features/beautifier/gradient-presets.ts`.
//! Each preset is a two-colour gradient from the top-left to the bottom-right corner.

/// One named preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GradientPreset {
    /// Display name.
    pub name: &'static str,
    /// `#RRGGBB` of the first (top-left) colour.
    pub color1: &'static str,
    /// `#RRGGBB` of the second (bottom-right) colour.
    pub color2: &'static str,
}

const fn p(name: &'static str, color1: &'static str, color2: &'static str) -> GradientPreset {
    GradientPreset { name, color1, color2 }
}

/// The 60 presets of the panel.
pub const GRADIENT_PRESETS: [GradientPreset; 60] = [
    p("Sunset Glow", "#FF7E5F", "#FEB47B"),
    p("Ocean Breeze", "#2193B0", "#6DD5ED"),
    p("Skyline", "#00C6FF", "#0072FF"),
    p("Peach Bloom", "#ED4264", "#FFEDBC"),
    p("Mint Fresh", "#11998E", "#38EF7D"),
    p("Royal Blue", "#396AFC", "#2948FF"),
    p("Warm Flame", "#FF9A9E", "#FAD0C4"),
    p("Coral Candy", "#FF9966", "#FF5E62"),
    p("Mango", "#FFE259", "#FFA751"),
    p("Violet Dream", "#4776E6", "#8E54E9"),
    p("Ruby Fire", "#DD2476", "#FF512F"),
    p("Aqua Marine", "#1A2980", "#26D0CE"),
    p("Instagram", "#833AB4", "#FD1D1D"),
    p("Aurora Green", "#00F260", "#0575E6"),
    p("Citrus Pop", "#F7971E", "#FFD200"),
    p("Arctic Sky", "#74EBD5", "#9FACE6"),
    p("Cherry Rush", "#EB3349", "#F45C43"),
    p("Lavender Sky", "#E0C3FC", "#8EC5FC"),
    p("Midnight City", "#232526", "#414345"),
    p("Deep Space", "#000428", "#004E92"),
    p("Lagoon", "#43C6AC", "#191654"),
    p("Rose Gold", "#EECDA3", "#EF629F"),
    p("Emerald Water", "#348F50", "#56B4D3"),
    p("Lemon Lime", "#56AB2F", "#A8E063"),
    p("Pink Haze", "#EC008C", "#FC6767"),
    p("Slate", "#BDC3C7", "#2C3E50"),
    p("Carbon Steel", "#485563", "#29323C"),
    p("Purple Bliss", "#8E2DE2", "#4A00E0"),
    p("Ember", "#CB2D3E", "#EF473A"),
    p("Soft Lilac", "#C471F5", "#FA71CD"),
    p("Blue Hour", "#355C7D", "#6C5B7B"),
    p("Golden Hour", "#F3904F", "#FFD194"),
    p("Watermelon", "#FF5F6D", "#FFC371"),
    p("Sea Foam", "#4CB8C4", "#3CD3AD"),
    p("Twilight Plum", "#41295A", "#2F0743"),
    p("Candy Grape", "#B24592", "#F15F79"),
    p("Fresh Mint", "#76B852", "#8DC26F"),
    p("Polar Night", "#283048", "#859398"),
    p("Tropical Sun", "#F6D365", "#FDA085"),
    p("Blue Raspberry", "#00B4DB", "#0083B0"),
    p("Rosewater", "#E55D87", "#5FC3E4"),
    p("Copper Glow", "#B79891", "#94716B"),
    p("Aurora Violet", "#654EA3", "#EAAFC8"),
    p("Apple Mint", "#5A3F37", "#2C7744"),
    p("Sunrise Peach", "#F857A6", "#FF5858"),
    p("Iceberg", "#C9FFBF", "#FFAFBD"),
    p("Nightfall", "#141E30", "#243B55"),
    p("Electric Cyan", "#0575E6", "#00F260"),
    p("Velvet Rose", "#DA4453", "#89216B"),
    p("Desert Sand", "#BA8B02", "#181818"),
    p("Cosmic Fusion", "#FF00CC", "#333399"),
    p("Deep Ocean", "#360033", "#0B8793"),
    p("Northern Lights", "#43E97B", "#38F9D7"),
    p("Neon Glow", "#4FACFE", "#00F2FE"),
    p("Burning Orange", "#FF416C", "#FF4B2B"),
    p("Mystic Purple", "#9D50BB", "#6E48AA"),
    p("Golden Sunset", "#F12711", "#F5AF19"),
    p("Midnight Dark", "#2C3E50", "#3498DB"),
    p("Cool Sky", "#2980B9", "#6DD5FA"),
    p("Purple Love", "#CC2B5E", "#753A88"),
];
