//! Page layout of one image on a printed page (port of `$TS` `layout.ts`).

/// Page width of the preview in points.
pub const DEFAULT_PAGE_W: f64 = 850.0;
/// Page height of the preview in points.
pub const DEFAULT_PAGE_H: f64 = 1100.0;

/// The layout options of a print job.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutSettings {
    /// Page margin on every side.
    pub margin: f64,
    /// Rotate the image when its orientation differs from the page.
    pub auto_rotate: bool,
    /// Scale the image to fit the page.
    pub auto_scale: bool,
    /// Let the scaling enlarge small images.
    pub allow_enlarge: bool,
    /// Center the image in the clip.
    pub center: bool,
}

/// A destination rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

/// Where and how the image is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageLayout {
    /// Page width.
    pub page_w: f64,
    /// Page height.
    pub page_h: f64,
    /// The clip (page inset by the margin).
    pub clip: Rect,
    /// The image rectangle, `None` when nothing fits.
    pub dest: Option<Rect>,
    /// Whether the image is drawn rotated by a quarter turn.
    pub rotate: bool,
}

/// Lays out an image of `source` size on a page of `page` size.
pub fn layout_image_page(source: (f64, f64), page: (f64, f64), s: &LayoutSettings) -> PageLayout {
    // The clip is the page inset by the margin on every side
    let clip = Rect {
        x: s.margin,
        y: s.margin,
        w: page.0 - 2.0 * s.margin,
        h: page.1 - 2.0 * s.margin,
    };
    // An empty clip leaves the page blank
    if clip.w <= 0.0 || clip.h <= 0.0 {
        return PageLayout {
            page_w: page.0,
            page_h: page.1,
            clip,
            dest: None,
            rotate: false,
        };
    }
    // A quarter turn when the clip and the image have opposite strict orientations (a square never turns)
    let rotate = s.auto_rotate
        && ((clip.w > clip.h && source.0 < source.1) || (clip.w < clip.h && source.0 > source.1));
    let (w, h) = if rotate { (source.1, source.0) } else { source }; // a rotated page swaps the image sides
    // Without auto scale the image keeps its size at the clip corner
    if !s.auto_scale {
        return PageLayout {
            page_w: page.0,
            page_h: page.1,
            clip,
            dest: Some(Rect {
                x: clip.x,
                y: clip.y,
                w,
                h,
            }),
            rotate,
        };
    }
    // The fit factor, capped at 1 unless enlarging is allowed
    let fit = (clip.w / w).min(clip.h / h);
    let scale = if s.allow_enlarge { fit } else { fit.min(1.0) }; // without enlarge the scale never exceeds 1
    let (dw, dh) = (w * scale, h * scale);
    // Centering adds half of the leftover space
    let (ox, oy) = if s.center {
        ((clip.w - dw) / 2.0, (clip.h - dh) / 2.0)
    } else {
        (0.0, 0.0)
    };
    PageLayout {
        page_w: page.0,
        page_h: page.1,
        clip,
        dest: Some(Rect {
            x: clip.x + ox,
            y: clip.y + oy,
            w: dw,
            h: dh,
        }),
        rotate,
    }
}

/// Reads the pixel size from a PNG header.
pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    // The signature and the IHDR size fields need 24 bytes
    if bytes.len() < 24 || bytes.get(..8)? != SIG {
        return None;
    }
    let be = |at: usize| -> Option<u32> {
        let b: [u8; 4] = bytes.get(at..at + 4)?.try_into().ok()?;
        Some(u32::from_be_bytes(b))
    };
    Some((be(16)?, be(20)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: (f64, f64) = (800.0, 1000.0);

    fn settings() -> LayoutSettings {
        LayoutSettings {
            margin: 10.0,
            auto_rotate: false,
            auto_scale: true,
            allow_enlarge: false,
            center: false,
        }
    }

    fn dest(l: &PageLayout) -> (f64, f64, f64, f64) {
        let d = l.dest.unwrap();
        (d.x, d.y, d.w, d.h)
    }

    /// Covers: [F-PRINT-01]
    #[test]
    fn small_image_keeps_its_size() {
        let l = layout_image_page((200.0, 300.0), PAGE, &settings());
        assert_eq!(dest(&l), (10.0, 10.0, 200.0, 300.0));
    }

    /// Covers: [F-PRINT-01]
    #[test]
    fn big_image_is_scaled_to_the_clip() {
        let l = layout_image_page((1600.0, 2000.0), PAGE, &settings());
        assert_eq!(dest(&l), (10.0, 10.0, 780.0, 975.0));
    }

    /// Covers: [F-PRINT-01]
    #[test]
    fn enlarge_and_center() {
        // A small image is enlarged and centred
        let s = LayoutSettings {
            allow_enlarge: true,
            ..settings()
        };
        let l = layout_image_page((300.0, 450.0), PAGE, &s);
        assert!((l.dest.unwrap().h - 980.0).abs() < 1e-9);
        assert!((l.dest.unwrap().w - 653.3333333333334).abs() < 1e-9);
        let c = LayoutSettings {
            center: true,
            ..settings()
        };
        assert_eq!(
            dest(&layout_image_page((200.0, 300.0), PAGE, &c)),
            (300.0, 350.0, 200.0, 300.0)
        );
    }

    /// Covers: [F-PRINT-01]
    #[test]
    fn without_auto_scale_the_image_is_not_resized() {
        let s = LayoutSettings {
            margin: 5.0,
            auto_scale: false,
            ..settings()
        };
        assert_eq!(
            dest(&layout_image_page((2000.0, 100.0), PAGE, &s)),
            (5.0, 5.0, 2000.0, 100.0)
        );
    }

    /// Covers: [F-PRINT-01]
    #[test]
    fn landscape_image_rotates_on_a_portrait_page() {
        let s = LayoutSettings {
            auto_rotate: true,
            ..settings()
        };
        let l = layout_image_page((400.0, 100.0), PAGE, &s);
        assert!(l.rotate);
        let d = l.dest.unwrap();
        assert_eq!((d.w, d.h), (100.0, 400.0));
        // Off, the reverse orientation and a square
        assert!(!layout_image_page((400.0, 100.0), PAGE, &settings()).rotate);
        assert!(layout_image_page((100.0, 400.0), (1000.0, 800.0), &s).rotate);
        assert!(!layout_image_page((100.0, 100.0), PAGE, &s).rotate);
    }

    /// Covers: [F-PRINT-01]
    #[test]
    fn oversized_margin_leaves_the_page_blank() {
        let s = LayoutSettings {
            margin: 600.0,
            ..settings()
        };
        let l = layout_image_page((200.0, 300.0), PAGE, &s);
        assert!(l.dest.is_none() && !l.rotate);
    }

    /// Covers: [F-PRINT-02]
    #[test]
    fn png_size_reads_the_header() {
        // A PNG header carries the size
        let mut b = vec![
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
        ];
        b.extend_from_slice(&7u32.to_be_bytes());
        b.extend_from_slice(&9u32.to_be_bytes());
        assert_eq!(png_size(&b), Some((7, 9)));
        assert_eq!(png_size(&b[..20]), None);
        assert_eq!(png_size(&[0u8; 30]), None);
    }
}
