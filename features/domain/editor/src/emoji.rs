//! The emoji catalog of the picker (S-ED-06). Ported from `$TS packages/ui-dom/src/editor/pickers/emoji-data.ts`.

use resvg::{tiny_skia, usvg};
use std::collections::HashMap;
use std::sync::OnceLock;
use sx_raster::RgbaImage;

/// One catalog entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emoji {
    /// CLDR name.
    pub name: &'static str,
    /// Group name.
    pub group: &'static str,
    /// Code points, as in the file (`1f600` or `1f468-200d-1f4bb`).
    pub sequence: &'static str,
    /// Search keywords.
    pub keywords: &'static str,
}

/// How many emojis the catalog holds.
pub const EMOJI_COUNT: usize = 1595;

/// Tab separated rows: name, group, code points, keywords.
const DATA: &str = include_str!("../data/emoji.tsv");

/// The whole catalog, parsed once.
fn catalog() -> &'static [Emoji] {
    static CATALOG: OnceLock<Vec<Emoji>> = OnceLock::new();
    // Parse the rows on first use; a row with fewer than three fields is dropped
    CATALOG.get_or_init(|| {
        DATA.lines()
            .filter_map(|line| {
                let mut f = line.split('\t');
                Some(Emoji {
                    name: f.next()?,
                    group: f.next()?,
                    sequence: f.next()?,
                    keywords: f.next().unwrap_or(""),
                })
            })
            .collect()
    })
}

/// The groups in catalog order.
#[must_use]
pub fn groups() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    // Keep the first appearance of each group
    for e in catalog() {
        // Skip groups already seen
        if !out.contains(&e.group) {
            out.push(e.group);
        }
    }
    out
}

/// The text of an emoji: its code points joined.
#[must_use]
pub fn emoji_text(emoji: &Emoji) -> String {
    emoji
        .sequence
        .split([' ', '-'])
        .filter_map(|cp| u32::from_str_radix(cp, 16).ok().and_then(char::from_u32))
        .collect()
}

/// Emojis of `group` (`All` for every group) whose name or keywords contain `query`, ignoring case.
#[must_use]
pub fn search_emoji(query: &str, group: &str) -> Vec<Emoji> {
    let needle = query.trim().to_lowercase();
    catalog()
        .iter()
        // Group filter, then the text filter over name and keywords
        .filter(|e| group == "All" || e.group == group)
        .filter(|e| {
            needle.is_empty()
                || e.name.to_lowercase().contains(&needle)
                || e.keywords.to_lowercase().contains(&needle)
        })
        .cloned()
        .collect()
}

/// The line above the grid.
#[must_use]
pub fn emoji_summary(query: &str, group: &str, count: usize) -> String {
    // A query wins over the group
    if !query.trim().is_empty() {
        format!("Search results • {count} matches")
    } else if group != "All" {
        format!("{group} • {count} emojis")
    } else {
        "Browse emojis".to_owned()
    }
}

/// The colour pictures: `sequence<TAB>svg` rows, one per catalog entry (Noto Emoji, `data/LICENSE-noto-emoji.txt`).
const PICTURES: &str = include_str!("../data/emoji-noto.tsv");

/// The side of the picture an emoji annotation holds (`$TS` `canvasEmojiPainter(text, 160)`).
pub const PICTURE_SIDE: u32 = 160;

/// The glyph's share of that square (`$TS` draws the glyph with a font 0.8 of the side).
const GLYPH_SHARE: f32 = 0.8;
/// How far below the middle the glyph sits, as a share of the side (`$TS` `fillText(text, size / 2, size / 2 + size * 0.05)`).
const GLYPH_DROP: f32 = 0.05;

/// The SVG of an emoji's colour picture; none for a sequence outside the catalog.
#[must_use]
pub fn emoji_svg(sequence: &str) -> Option<&'static str> {
    static INDEX: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    // Indexed on first use
    let index = INDEX.get_or_init(|| {
        PICTURES
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .collect()
    });
    index.get(sequence).copied()
}

/// The colour picture of an emoji in a `side` square with a clear surround, straight alpha; none when the sequence is unknown
/// or the side is 0.
#[must_use]
pub fn render_emoji_image(sequence: &str, side: u32) -> Option<RgbaImage> {
    let tree = usvg::Tree::from_str(emoji_svg(sequence)?, &usvg::Options::default()).ok()?;
    let mut canvas = tiny_skia::Pixmap::new(side, side)?;
    // Fit the picture into the glyph's square, centred, then drop it a little
    let (width, height) = (tree.size().width(), tree.size().height());
    let scale = side as f32 * GLYPH_SHARE / width.max(height);
    let left = (side as f32 - width * scale) / 2.0;
    let top = (side as f32 - height * scale) / 2.0 + side as f32 * GLYPH_DROP;
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(left, top);
    resvg::render(&tree, transform, &mut canvas.as_mut());
    // The canvas holds premultiplied colours, the image straight ones
    let data: Vec<u8> = canvas
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let straight = pixel.demultiply();
            [
                straight.red(),
                straight.green(),
                straight.blue(),
                straight.alpha(),
            ]
        })
        .collect();
    RgbaImage::new(side, side, data).ok()
}
