//! The drawing surface: a CPU raster canvas with transforms, clips and draw calls.

use crate::image::rgba_info;
use crate::{
    Font, Image, Paint, Path, RasterError, RgbaImage, Sampling, checked_size, f32_of, skia_point, skia_rect,
};
use skia_safe::{ClipOp, Matrix, surfaces};
use std::cell::RefCell;
use sx_color::Rgba;
use sx_geometry::{Image as ImageSpace, Point, Rect};

/// A transparent premultiplied raster surface plus the canvas state (transform and clip stack) that draws on it.
pub struct Surface {
    // Reads (`snapshot`, `read_rgba`) need the engine's `&mut`; the cell lets them take `&self` like a pixel getter
    inner: RefCell<skia_safe::Surface>,
    width: u32,
    height: u32,
}

impl Surface {
    /// A transparent surface; zero or huge sizes are refused before anything is allocated.
    pub fn new(width: u32, height: u32) -> Result<Self, RasterError> {
        let (w, h) = checked_size(width, height)?;
        let inner = surfaces::raster_n32_premul((w, h)).ok_or(RasterError::Engine("surface allocation"))?;
        Ok(Self {
            inner: RefCell::new(inner),
            width,
            height,
        })
    }

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// An immutable copy of the current pixels.
    pub fn snapshot(&self) -> Image {
        Image::from_engine(self.inner.borrow_mut().image_snapshot(), self.width, self.height)
    }

    /// The pixels as straight RGBA (the engine un-premultiplies with its own rounding).
    pub fn read_rgba(&self) -> Result<RgbaImage, RasterError> {
        let (w, h) = checked_size(self.width, self.height)?;
        let mut data = vec![0u8; self.width as usize * self.height as usize * 4];
        // Read the whole surface at the origin into the tightly packed buffer
        let ok = self.inner.borrow_mut().canvas().read_pixels(
            &rgba_info(w, h),
            &mut data,
            self.width as usize * 4,
            (0, 0),
        );
        // A failed read leaves zeros that must not look like a picture
        if !ok {
            return Err(RasterError::Engine("surface read"));
        }
        RgbaImage::new(self.width, self.height, data)
    }

    /// Pushes the transform and clip.
    pub fn save(&mut self) {
        self.inner.get_mut().canvas().save();
    }

    /// Pops to the last `save`; with nothing saved it does nothing.
    pub fn restore(&mut self) {
        self.inner.get_mut().canvas().restore();
    }

    /// Moves later drawing by `(dx, dy)`.
    pub fn translate(&mut self, dx: f64, dy: f64) -> Result<(), RasterError> {
        let (dx, dy) = (f32_of("dx", dx)?, f32_of("dy", dy)?);
        self.inner.get_mut().canvas().translate((dx, dy));
        Ok(())
    }

    /// Scales later drawing.
    pub fn scale(&mut self, sx: f64, sy: f64) -> Result<(), RasterError> {
        let (sx, sy) = (f32_of("sx", sx)?, f32_of("sy", sy)?);
        self.inner.get_mut().canvas().scale((sx, sy));
        Ok(())
    }

    /// Rotates later drawing by `degrees` clockwise about the origin.
    pub fn rotate(&mut self, degrees: f64) -> Result<(), RasterError> {
        let degrees = f32_of("degrees", degrees)?;
        self.inner.get_mut().canvas().rotate(degrees, None);
        Ok(())
    }

    /// Multiplies the transform by the affine `[sx, kx, tx, ky, sy, ty]` (row-major 2x3).
    pub fn concat(&mut self, m: [f64; 6]) -> Result<(), RasterError> {
        let mut v = [0.0f32; 6];
        // Check and narrow every entry
        for (slot, value) in v.iter_mut().zip(m) {
            *slot = f32_of("matrix entry", value)?;
        }
        let matrix = Matrix::new_all(v[0], v[1], v[2], v[3], v[4], v[5], 0.0, 0.0, 1.0);
        self.inner.get_mut().canvas().concat(&matrix);
        Ok(())
    }

    /// Limits later drawing to the rectangle (intersected with the current clip) until `restore`.
    pub fn clip_rect(&mut self, rect: Rect<ImageSpace>, anti_alias: bool) -> Result<(), RasterError> {
        let rect = skia_rect(&rect)?;
        self.inner
            .get_mut()
            .canvas()
            .clip_rect(rect, ClipOp::Intersect, anti_alias);
        Ok(())
    }

    /// Limits later drawing to the path until `restore`.
    pub fn clip_path(&mut self, path: &Path, anti_alias: bool) -> Result<(), RasterError> {
        let path = path.to_skia()?;
        self.inner
            .get_mut()
            .canvas()
            .clip_path(&path, ClipOp::Intersect, anti_alias);
        Ok(())
    }

    /// Replaces every pixel with the colour (straight alpha).
    pub fn clear(&mut self, color: Rgba) {
        self.inner
            .get_mut()
            .canvas()
            .clear(skia_safe::Color::from_argb(color.a, color.r, color.g, color.b));
    }

    /// Draws a rectangle.
    pub fn draw_rect(&mut self, rect: Rect<ImageSpace>, paint: &Paint) -> Result<(), RasterError> {
        let (rect, paint) = (skia_rect(&rect)?, paint.to_skia()?);
        self.inner.get_mut().canvas().draw_rect(rect, &paint);
        Ok(())
    }

    /// Draws a rounded rectangle with elliptical corners.
    pub fn draw_round_rect(
        &mut self,
        rect: Rect<ImageSpace>,
        rx: f64,
        ry: f64,
        paint: &Paint,
    ) -> Result<(), RasterError> {
        let (rect, paint) = (skia_rect(&rect)?, paint.to_skia()?);
        let (rx, ry) = (f32_of("rx", rx)?, f32_of("ry", ry)?);
        self.inner
            .get_mut()
            .canvas()
            .draw_round_rect(rect, rx, ry, &paint);
        Ok(())
    }

    /// Draws an oval inscribed in the rectangle.
    pub fn draw_oval(&mut self, rect: Rect<ImageSpace>, paint: &Paint) -> Result<(), RasterError> {
        let (rect, paint) = (skia_rect(&rect)?, paint.to_skia()?);
        self.inner.get_mut().canvas().draw_oval(rect, &paint);
        Ok(())
    }

    /// Draws a line segment (stroke width, caps and joins come from the paint).
    pub fn draw_line(
        &mut self,
        from: Point<ImageSpace>,
        to: Point<ImageSpace>,
        paint: &Paint,
    ) -> Result<(), RasterError> {
        let (a, b, paint) = (skia_point(&from)?, skia_point(&to)?, paint.to_skia()?);
        self.inner.get_mut().canvas().draw_line(a, b, &paint);
        Ok(())
    }

    /// Draws a path.
    pub fn draw_path(&mut self, path: &Path, paint: &Paint) -> Result<(), RasterError> {
        let (path, paint) = (path.to_skia()?, paint.to_skia()?);
        self.inner.get_mut().canvas().draw_path(&path, &paint);
        Ok(())
    }

    /// Draws the image with its top-left corner at `(x, y)`; the paint (optional) supplies filters and blending.
    pub fn draw_image(
        &mut self,
        image: &Image,
        x: f64,
        y: f64,
        paint: Option<&Paint>,
    ) -> Result<(), RasterError> {
        let (x, y) = (f32_of("x", x)?, f32_of("y", y)?);
        // No paint means plain source-over drawing
        let paint = paint.map(Paint::to_skia).transpose()?;
        self.inner
            .get_mut()
            .canvas()
            .draw_image(&image.inner, (x, y), paint.as_ref());
        Ok(())
    }

    /// Draws the `src` part of the image scaled into `dst` with the given sampling.
    pub fn draw_image_rect(
        &mut self,
        image: &Image,
        src: Rect<ImageSpace>,
        dst: Rect<ImageSpace>,
        sampling: Sampling,
        paint: Option<&Paint>,
    ) -> Result<(), RasterError> {
        let (src, dst) = (skia_rect(&src)?, skia_rect(&dst)?);
        // An empty source has nothing to scale
        if src.is_empty() {
            return Err(RasterError::InvalidArgument("source rectangle is empty"));
        }
        // No paint means the engine default (opaque black fill)
        let paint = match paint {
            Some(p) => p.to_skia()?,
            None => skia_safe::Paint::default(),
        };
        self.inner
            .get_mut()
            .canvas()
            .draw_image_rect_with_sampling_options(
                &image.inner,
                Some((&src, skia_safe::canvas::SrcRectConstraint::Strict)),
                dst,
                sampling.to_skia(),
                &paint,
            );
        Ok(())
    }

    /// Draws `text` with its baseline origin at `(x, y)`.
    pub fn draw_text(
        &mut self,
        text: &str,
        x: f64,
        y: f64,
        font: &Font,
        paint: &Paint,
    ) -> Result<(), RasterError> {
        let (x, y, paint) = (f32_of("x", x)?, f32_of("y", y)?, paint.to_skia()?);
        self.inner
            .get_mut()
            .canvas()
            .draw_str(text, (x, y), &font.inner, &paint);
        Ok(())
    }
}
