//! `OcrEngine` on Windows: `Windows.Media.Ocr` (ADR 0014).
//!
//! Original: `OCRHelper` over `Windows.Media.Ocr`. The languages are the ones whose recognizer is installed; Windows reports no
//! confidence.

use super::WindowsPlatform;
use super::support::{in_apartment, os_error};
use crate::error::{PlatformError, PlatformResult};
use crate::ocr::{OcrEngine, OcrLanguage, OcrOptions, OcrResult};
use sx_contracts::cancel::Cancel;
use sx_contracts::image::EncodedImage;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
    ColorManagementMode, ExifOrientationMode, SoftwareBitmap,
};
use windows::Media::Ocr::OcrEngine as Recognizer;
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};
use windows::Win32::System::Com::COINIT_MULTITHREADED;

/// The size the recognizer gets: `factor` times the picture, but no side above `max` (a larger one is refused).
fn scaled_size(width: u32, height: u32, factor: f64, max: u32) -> (u32, u32) {
    let longest = f64::from(width.max(height)).max(1.0);
    // A factor that is no positive number changes nothing
    let wanted = if factor.is_finite() && factor > 0.0 {
        factor
    } else {
        1.0
    };
    let factor = wanted.min(f64::from(max) / longest);
    let side = |pixels: u32| ((f64::from(pixels) * factor).round() as u32).clamp(1, max.max(1));
    (side(width), side(height))
}

/// Lines as one text; a picture that holds one line gives one line.
fn join_lines(lines: &[String], single_line: bool) -> String {
    // One line per line of the picture, or all of them in one
    lines.join(if single_line { " " } else { "\n" })
}

/// The installed recognizer languages.
fn installed() -> PlatformResult<Vec<Language>> {
    let list = Recognizer::AvailableRecognizerLanguages().map_err(|e| os_error("OCR languages", &e))?;
    Ok(list.into_iter().collect())
}

/// The picture decoded and scaled for the recognizer.
fn decode(bytes: &[u8], factor: f64) -> windows::core::Result<SoftwareBitmap> {
    // The decoder reads from a stream, so the bytes go into one first
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream)?;
    writer.WriteBytes(bytes)?;
    writer.StoreAsync()?.join()?;
    // The writer would close the stream with itself
    writer.DetachStream()?;
    stream.Seek(0)?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
    let (width, height) = scaled_size(
        decoder.PixelWidth()?,
        decoder.PixelHeight()?,
        factor,
        Recognizer::MaxImageDimension()?,
    );
    let transform = BitmapTransform::new()?;
    transform.SetScaledWidth(width)?;
    transform.SetScaledHeight(height)?;
    transform.SetInterpolationMode(BitmapInterpolationMode::Cubic)?;
    decoder
        .GetSoftwareBitmapTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &transform,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()
}

/// The lines Windows reads in the picture, top to bottom.
fn read(language: &Language, picture: &SoftwareBitmap) -> windows::core::Result<Vec<String>> {
    let result = Recognizer::TryCreateFromLanguage(language)?
        .RecognizeAsync(picture)?
        .join()?;
    result
        .Lines()?
        .into_iter()
        .map(|line| Ok(line.Text()?.to_string()))
        .collect()
}

impl OcrEngine for WindowsPlatform {
    fn languages(&self) -> PlatformResult<Vec<OcrLanguage>> {
        in_apartment(COINIT_MULTITHREADED, || {
            let failed = |e: windows::core::Error| os_error("OCR languages", &e);
            installed()?
                .iter()
                .map(|language| {
                    Ok(OcrLanguage {
                        code: language.LanguageTag().map_err(failed)?.to_string(),
                        name: language.DisplayName().map_err(failed)?.to_string(),
                    })
                })
                .collect()
        })
    }

    fn recognize(
        &self,
        image: &EncodedImage,
        options: &OcrOptions,
        cancel: &dyn Cancel,
    ) -> PlatformResult<OcrResult> {
        // 1. A cancelled run does no work
        if cancel.is_cancelled() {
            return Err(PlatformError::Cancelled);
        }
        in_apartment(COINIT_MULTITHREADED, || {
            // 2. The language must be an installed one (BCP-47 tags ignore case)
            let language = installed()?
                .into_iter()
                .find(|l| {
                    l.LanguageTag()
                        .is_ok_and(|tag| tag.to_string().eq_ignore_ascii_case(&options.language))
                })
                .ok_or_else(|| PlatformError::Invalid(format!("OCR language {}", options.language)))?;
            // 3. Bytes that are no picture fail in the decoder
            let picture = decode(&image.bytes, options.scale_factor.unwrap_or(1.0))
                .map_err(|e| PlatformError::Invalid(format!("the picture could not be read: {e}")))?;
            let lines = read(&language, &picture).map_err(|e| os_error("OCR", &e))?;
            Ok(OcrResult {
                text: join_lines(&lines, options.single_line),
                confidence: None,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-T-01] the pre-scale never passes the largest side the recognizer takes and keeps the proportions
    #[test]
    fn the_scale_stays_below_the_recognizer_limit() {
        assert_eq!(scaled_size(300, 100, 2.0, 2600), (600, 200));
        assert_eq!(scaled_size(2000, 1000, 2.0, 2600), (2600, 1300));
        assert_eq!(scaled_size(5200, 100, 1.0, 2600), (2600, 50));
        // A side never disappears, and a bad factor is no scale
        assert_eq!(scaled_size(5200, 1, 1.0, 2600), (2600, 1));
        assert_eq!(scaled_size(30, 10, f64::NAN, 2600), (30, 10));
        assert_eq!(scaled_size(30, 10, 0.0, 2600), (30, 10));
    }

    /// Covers: [F-T-01] single line joins what Windows split
    #[test]
    fn single_line_gives_one_line() {
        let lines = ["a b".to_owned(), "c".to_owned()];
        assert_eq!(join_lines(&lines, false), "a b\nc");
        assert_eq!(join_lines(&lines, true), "a b c");
        assert_eq!(join_lines(&[], false), "");
    }
}
