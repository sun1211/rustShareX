//! PNG files to pixels and back, for the clipboard and the OCR pre-scale.

use crate::error::{PlatformError, PlatformResult};
use crate::native::frame::rgba_image;
use sx_contracts::image::RgbaImage;

/// The pixels of a PNG as 8-bit RGBA; bytes that are not a PNG are `Invalid`.
pub fn decode(png: &[u8]) -> PlatformResult<RgbaImage> {
    let invalid = |e: png::DecodingError| PlatformError::Invalid(format!("png: {e}"));
    let mut decoder = png::Decoder::new(png);
    // 16-bit channels, palettes and missing alpha all become 8-bit with alpha
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(invalid)?;
    let mut bytes = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut bytes).map_err(invalid)?;
    bytes.truncate(info.buffer_size());
    // Grey pictures come as grey and alpha: repeat the grey for the three colours
    if info.color_type == png::ColorType::GrayscaleAlpha {
        bytes = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|[grey, alpha]| [*grey, *grey, *grey, *alpha])
            .collect();
    }
    rgba_image(info.width, info.height, bytes)
        .ok_or_else(|| PlatformError::Invalid("png: not all pixels are there".into()))
}

/// The pixels (`width * height * 4` bytes) as a PNG file.
pub fn encode(width: u32, height: u32, rgba: &[u8]) -> PlatformResult<Vec<u8>> {
    // Eight bits per channel with alpha, the only layout the app holds
    let bad = |e: png::EncodingError| PlatformError::Io(format!("png: {e}"));
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(bad)?;
    writer.write_image_data(rgba).map_err(bad)?;
    writer.finish().map_err(bad)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-CLIPBOARD-CONTRACT] pixels survive the way to a PNG and back, a grey PNG gains colours and alpha, and bytes
    /// that are not a PNG are `Invalid`.
    #[test]
    fn png_and_pixels_convert_both_ways() {
        let pixels = [255, 0, 0, 255, 0, 10, 20, 128];
        let back = decode(&encode(2, 1, &pixels).unwrap()).unwrap();
        assert_eq!((back.width, back.height), (2, 1));
        assert_eq!(&*back.data, pixels);
        // One grey pixel of 8 bits
        let mut grey = Vec::new();
        let mut encoder = png::Encoder::new(&mut grey, 1, 1);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.write_header().unwrap().write_image_data(&[77]).unwrap();
        assert_eq!(&*decode(&grey).unwrap().data, [77, 77, 77, 255]);
        assert!(matches!(decode(b"not a png"), Err(PlatformError::Invalid(_))));
        assert!(matches!(decode(&[]), Err(PlatformError::Invalid(_))));
    }
}
