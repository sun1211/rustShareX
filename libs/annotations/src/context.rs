//! What the annotation renderers need from the host, and the caches of live editing.
//!
//! Original: none (the original draws with Avalonia controls). Ported from: `$TS .../editor/render/context.ts` and
//! `font-faces.ts`. The typeface resolver and the text measurer are host supplied; the [`RenderCache`] keeps the work that
//! repeated region renders of one picture would otherwise redo (the uploaded picture, whole-picture blurs and
//! per-annotation effect bitmaps).

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use sx_geometry::{Image as ImageSpace, Rect};
use sx_raster::{Image, RasterError, RgbaImage, Surface, Typeface};

use crate::types::{Annotation, TextMeasurer};

/// Finds the typeface of a text annotation; the stored family is never rewritten, the resolver falls back as it sees fit.
pub trait TypefaceResolver {
    /// The typeface for the family and style, or `None` when nothing usable is installed.
    fn resolve(&self, family: &str, bold: bool, italic: bool) -> Option<Typeface>;
}

/// What a render needs from the host.
#[derive(Default, Clone, Copy)]
pub struct RenderContext<'a> {
    /// Font lookup; without one, text is skipped but the shapes still draw.
    pub typefaces: Option<&'a dyn TypefaceResolver>,
    /// Default-typeface measurer of the step number radius; geometry and drawing should use the same one.
    pub text: Option<&'a dyn TextMeasurer>,
    /// Caches kept between the renders of one picture.
    pub cache: Option<&'a RenderCache>,
}

/// Identity of a picture for the caches: its size and a hash of sampled bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fingerprint {
    width: u32,
    height: u32,
    hash: u64,
}

/// How many bytes of a picture the fingerprint samples at most.
const FINGERPRINT_SAMPLES: usize = 4096;

impl Fingerprint {
    /// The fingerprint of `picture`.
    pub(crate) fn of(picture: &RgbaImage) -> Self {
        let data = picture.data();
        let mut hasher = DefaultHasher::new();
        // A stride that visits at most FINGERPRINT_SAMPLES bytes spread over the whole buffer
        let step = (data.len() / FINGERPRINT_SAMPLES).max(1);
        // Hash the sampled bytes together with the length
        for byte in data.iter().step_by(step) {
            byte.hash(&mut hasher);
        }
        data.len().hash(&mut hasher);
        Self {
            width: picture.width(),
            height: picture.height(),
            hash: hasher.finish(),
        }
    }
}

/// An effect bitmap with what it was computed from.
pub(crate) struct CachedBitmap {
    pub(crate) source: Fingerprint,
    pub(crate) annotation: Annotation,
    pub(crate) bitmap: Option<Rc<RgbaImage>>,
}

/// The cached state; every part is keyed by the picture it was computed from.
#[derive(Default)]
pub(crate) struct CacheState {
    /// The uploaded base picture.
    pub(crate) picture: Option<(Fingerprint, Rc<Image>)>,
    /// Whole-picture results (blur, pixelate, highlight) by key.
    pub(crate) whole: Vec<(Fingerprint, String, Rc<RgbaImage>)>,
    /// Effect bitmaps per annotation id.
    pub(crate) bitmaps: HashMap<String, CachedBitmap>,
}

/// Caches kept between the renders of one picture (live editing renders many regions of it).
///
/// The picture is recognised by its size and a hash of sampled bytes; call [`RenderCache::invalidate`] after editing a few
/// pixels of the same picture in place.
#[derive(Default)]
pub struct RenderCache {
    pub(crate) state: RefCell<CacheState>,
}

impl RenderCache {
    /// An empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops everything (a new picture or an in-place edit of it).
    pub fn invalidate(&self) {
        // A poisoned borrow cannot happen single-threaded; try_borrow_mut keeps the no-panic rule
        if let Ok(mut state) = self.state.try_borrow_mut() {
            *state = CacheState::default();
        }
    }
}

/// An image-space rectangle.
pub(crate) fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect<ImageSpace> {
    Rect::new(x, y, width, height)
}

/// Runs `draw` with the surface rotated by `angle` degrees around (cx, cy); angle 0 draws directly.
pub(crate) fn with_rotation(
    surface: &mut Surface,
    angle: f64,
    cx: f64,
    cy: f64,
    draw: impl FnOnce(&mut Surface) -> Result<(), RasterError>,
) -> Result<(), RasterError> {
    // No rotation: nothing to set up
    if angle == 0.0 {
        return draw(surface);
    }
    surface.save();
    // Rotate about the centre: move it to the origin, turn, move back
    let setup = surface
        .translate(cx, cy)
        .and_then(|()| surface.rotate(angle))
        .and_then(|()| surface.translate(-cx, -cy));
    let result = setup.and_then(|()| draw(surface));
    // The transform is restored on every path
    surface.restore();
    result
}

/// An installed font face as the host lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFaceInfo {
    /// Family name.
    pub family: String,
    /// Style name of the face: "Regular", "Bold", "Italic", "Bold Italic", "Semibold", ...
    pub style: String,
}

/// Families tried, in order, when the requested one is not installed: Windows, macOS, then Linux defaults.
pub const FALLBACK_FONT_FAMILIES: [&str; 8] = [
    "Segoe UI",
    "Arial",
    "Helvetica Neue",
    "Helvetica",
    "Liberation Sans",
    "DejaVu Sans",
    "Noto Sans",
    "Ubuntu",
];

/// How far a face's style is from the bold/italic asked for (0 = exact); lower is better.
fn style_distance(style: &str, bold: bool, italic: bool) -> u32 {
    let name = style.to_lowercase();
    // Weights drawn as bold (Bold, Semibold, Heavy, Black...)
    let is_bold = ["bold", "heavy", "black"].iter().any(|w| name.contains(w));
    // Slanted faces (Italic, Oblique)
    let is_italic = ["italic", "oblique"].iter().any(|w| name.contains(w));
    // Extra words (Condensed, Light...) cost a little
    let extra = u32::from(
        [
            "condensed",
            "narrow",
            "light",
            "thin",
            "medium",
            "semi",
            "demi",
            "extra",
            "ultra",
        ]
        .iter()
        .any(|w| name.contains(w)),
    );
    // A wrong slant reads worse than a wrong weight, so it costs more
    (if is_italic == italic { 0 } else { 4 }) + (if is_bold == bold { 0 } else { 2 }) + extra
}

/// The index of the best face of the first installed family among `family` and the fallbacks; the first face when none of
/// them is installed; `None` for an empty list.
pub fn pick_font_face(faces: &[FontFaceInfo], family: &str, bold: bool, italic: bool) -> Option<usize> {
    let requested = family.trim();
    let wanted = std::iter::once(requested)
        .chain(FALLBACK_FONT_FAMILIES)
        .filter(|name| !name.is_empty())
        .map(str::to_lowercase);
    // 1. The first wanted family that has at least one face
    for name in wanted {
        let mut best: Option<(usize, u32)> = None;
        // 2. Its face closest to the requested weight and slant (the first one on a tie, the host's order)
        for (index, face) in faces.iter().enumerate() {
            // Another family
            if face.family.to_lowercase() != name {
                continue;
            }
            let distance = style_distance(&face.style, bold, italic);
            // Only a strictly closer face replaces the best so far
            if best.is_none_or(|(_, d)| distance < d) {
                best = Some((index, distance));
            }
        }
        // Not installed: try the next fallback
        if let Some((index, _)) = best {
            return Some(index);
        }
    }
    // 3. None of them installed: any face, so the text still shows
    (!faces.is_empty()).then_some(0)
}
