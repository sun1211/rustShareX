//! `OcrEngine` on macOS: Apple Vision text recognition at the `accurate` level (D5, ADR 0014).
//!
//! Original: `OCRHelper` over `Windows.Media.Ocr`. Ported from: the RS6 spike (`vision` module, `VNRecognizeTextRequest`).
//! Vision reads on the device and needs no language pack; its `fast` level is never used (37 % on the RS6 fixtures).
//! The `scale_factor` and `single_line` options belong to the Tesseract engine (2x pre-scale, page segmentation mode):
//! Vision was measured without a pre-scale (RS6, 99.4 %) and has no single-line mode, so it ignores both.

use super::MacPlatform;
use crate::error::{PlatformError, PlatformResult};
use crate::ocr::{OcrEngine, OcrLanguage, OcrOptions, OcrResult};
use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSLocale, NSString};
use objc2_vision::{VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel};
use sx_contracts::cancel::Cancel;
use sx_contracts::image::EncodedImage;

/// A text request at the `accurate` level, the only level this engine uses.
fn accurate_request() -> Retained<VNRecognizeTextRequest> {
    let request = VNRecognizeTextRequest::new();
    // The level is set explicitly (it is also the default) so no OS default can move it to `fast`
    request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    request
}

/// The BCP-47 codes the `accurate` recognizer reads on this OS (`en-US`, `fr-FR`, `zh-Hans`, ...).
fn supported_codes() -> PlatformResult<Vec<String>> {
    let request = accurate_request();
    // SAFETY: the request is a live, fully initialised object and the call has no other preconditions.
    let list = unsafe { request.supportedRecognitionLanguagesAndReturnError() }
        .map_err(|e| PlatformError::Io(e.localizedDescription().to_string()))?;
    Ok(list.iter().map(|code| code.to_string()).collect())
}

/// Recognises `image` in the listed `code`; lines come back top to bottom joined by `\n`.
fn read(image: &EncodedImage, code: &str) -> PlatformResult<OcrResult> {
    let request = accurate_request();
    // Language correction improves the words of the chosen language
    request.setUsesLanguageCorrection(true);
    request.setRecognitionLanguages(&NSArray::from_retained_slice(&[NSString::from_str(code)]));
    // The handler reads any picture format Core Image knows (PNG, JPEG, ...) straight from its bytes
    let data = NSData::with_bytes(&image.bytes);
    let handler = VNImageRequestHandler::initWithData_options(
        VNImageRequestHandler::alloc(),
        &data,
        &NSDictionary::new(),
    );
    // The handler takes the base request type: up from text request to image-based request to request
    let as_request: Retained<VNRequest> = Retained::into_super(Retained::into_super(request.clone()));
    // Bytes that are no picture fail here, with the OS message
    handler
        .performRequests_error(&NSArray::from_retained_slice(&[as_request]))
        .map_err(|e| {
            PlatformError::Invalid(format!(
                "the picture could not be read: {}",
                e.localizedDescription()
            ))
        })?;
    // (top edge, text, confidence) of every recognised line
    let mut lines: Vec<(f64, String, f64)> = Vec::new();
    // The results exist only after the handler finished the request, which it just did
    if let Some(results) = request.results() {
        // One observation per recognised line
        for observation in results.iter() {
            // Candidates are sorted by decreasing confidence: the first is the answer
            if let Some(best) = observation.topCandidates(1).iter().next() {
                // SAFETY: `boundingBox` is a plain getter of a live observation.
                let bounds = unsafe { observation.boundingBox() };
                // Vision's origin is bottom-left: a larger top edge is higher on the page
                lines.push((
                    bounds.origin.y + bounds.size.height,
                    best.string().to_string(),
                    f64::from(best.confidence()),
                ));
            }
        }
    }
    // Highest line first; the sort is stable, so equal tops keep Vision's order
    lines.sort_by(|a, b| b.0.total_cmp(&a.0));
    // A picture without text gives empty text and no confidence, not an error
    let confidence = (!lines.is_empty()).then(|| {
        let sum: f64 = lines.iter().map(|l| l.2).sum();
        (sum / lines.len() as f64).clamp(0.0, 1.0)
    });
    let text = lines.into_iter().map(|l| l.1).collect::<Vec<_>>().join("\n");
    Ok(OcrResult { text, confidence })
}

impl OcrEngine for MacPlatform {
    fn languages(&self) -> PlatformResult<Vec<OcrLanguage>> {
        // Autoreleased Foundation objects of the calling thread are freed when this call ends
        autoreleasepool(|_| {
            let locale = NSLocale::currentLocale();
            Ok(supported_codes()?
                .into_iter()
                .map(|code| {
                    // The name is the OS's own, in the user's language ("English (United States)")
                    let name = locale
                        .localizedStringForLocaleIdentifier(&NSString::from_str(&code))
                        .to_string();
                    // The OS has no name for a few codes (`vi-VT`): the code itself is the name then
                    let name = if name.is_empty() { code.clone() } else { name };
                    OcrLanguage { code, name }
                })
                .collect())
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
        autoreleasepool(|_| {
            // 2. The language must be one Vision lists (BCP-47 tags ignore case); Vision gets the listed spelling
            let listed = supported_codes()?;
            // The listed code that spells the wanted language, if any
            let Some(code) = listed
                .iter()
                .find(|code| code.eq_ignore_ascii_case(&options.language))
            else {
                // An unlisted language is the caller's mistake
                return Err(PlatformError::Invalid(format!(
                    "OCR language {}",
                    options.language
                )));
            };
            // 3. Read the picture
            read(image, code)
        })
    }
}
