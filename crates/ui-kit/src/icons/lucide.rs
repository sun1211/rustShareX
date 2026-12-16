//! The Lucide glyphs a screen names by string (the effect catalog's icon keys) that are not in the design system's set: the
//! old app looks a name up in its design set first and then in these (`$TS primitives/icon.tsx:35`,
//! `primitives/generated/lucide-icon-paths.ts`). The SVGs are in `assets/lucide`.

use super::Icon;
use egui::Vec2;

/// The bundled names and their files, from one list.
macro_rules! lucide {
    ($($name:literal,)*) => {
        /// The SVG of a bundled extra glyph; `None` for a name that is not bundled.
        fn get_lucide_svg(name: &str) -> Option<&'static str> {
            match name {
                $($name => Some(include_str!(concat!("../../assets/lucide/", $name, ".svg"))),)*
                _ => None,
            }
        }

        /// The bundled extra names.
        #[cfg(test)]
        pub(super) const LUCIDE_NAMES: &[&str] = &[$($name,)*];
    };
}

lucide!(
    "aperture",
    "arrow-down-wide-narrow",
    "axe",
    "binary",
    "blinds",
    "box",
    "brick-wall",
    "brush",
    "candy-cane",
    "circle-fading-plus",
    "circle-gauge",
    "circuit-board",
    "cloud-moon",
    "cloud-rain",
    "cloud-snow",
    "clover",
    "coffee",
    "crown",
    "cylinder",
    "diamond",
    "drafting-compass",
    "droplets",
    "eclipse",
    "expand",
    "fence",
    "flame",
    "flashlight",
    "flip-horizontal-2",
    "flip-vertical",
    "flip-vertical-2",
    "flower",
    "focus",
    "frame",
    "gauge",
    "gem",
    "ghost",
    "glass-water",
    "glasses",
    "grid-2x2-check",
    "grid-3x3",
    "haze",
    "hexagon",
    "layers-3",
    "loader-pinwheel",
    "map",
    "move-diagonal",
    "move-up-right",
    "newspaper",
    "orbit",
    "paint-bucket",
    "paint-roller",
    "paintbrush-vertical",
    "party-popper",
    "pen-line",
    "pencil-line",
    "rainbow",
    "refresh-ccw-dot",
    "replace",
    "rotate-cw-square",
    "scaling",
    "scan-face",
    "scissors-line-dashed",
    "scroll",
    "shuffle",
    "sigma",
    "slice",
    "sliders-vertical",
    "snowflake",
    "sparkle",
    "split",
    "spray-can",
    "square-terminal",
    "sticker",
    "sun-medium",
    "sun-moon",
    "sunrise",
    "sunset",
    "swatch-book",
    "sword",
    "thermometer",
    "thermometer-sun",
    "triangle",
    "trophy",
    "tv",
    "underline",
    "videotape",
    "wand",
    "waves",
    "waypoints",
    "wind",
);

/// The image of the glyph called `name` (`_` reads as `-`), `size` points, to be tinted: the design set first, then the
/// extras. `None` for a name neither set has.
pub fn named_icon(name: &str, size: f32) -> Option<egui::Image<'static>> {
    let key = name.replace('_', "-");
    // A design glyph keeps its own cache entry
    if let Some(icon) = Icon::ALL.iter().find(|icon| icon.name() == key) {
        return Some(icon.image(size));
    }
    // White strokes, so the tint is the final colour
    let svg = get_lucide_svg(&key)?.replace("currentColor", "#FFFFFF");
    let uri = format!("bytes://sx-lucide-{key}.svg");
    Some(egui::Image::from_bytes(uri, svg.into_bytes()).fit_to_exact_size(Vec2::splat(size)))
}
