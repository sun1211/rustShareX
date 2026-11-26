//! RS6 spike: three OCR engines behind one function each, plus the accuracy metric.

use std::process::Command;

/// Character accuracy: 1 - edit distance / reference length, both sides without whitespace (CJK and Thai have no
/// spaces, and engines differ in where they put them).
pub fn accuracy(reference: &str, got: &str) -> f64 {
    let a: Vec<char> = reference.chars().filter(|c| !c.is_whitespace()).collect();
    let b: Vec<char> = got.chars().filter(|c| !c.is_whitespace()).collect();
    if a.is_empty() {
        return if b.is_empty() { 1.0 } else { 0.0 };
    }
    (1.0 - levenshtein(&a, &b) as f64 / a.len() as f64).max(0.0)
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    // Two-row dynamic programme.
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur.push((prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Tesseract 5 through its CLI (the same engine `libtesseract` links): `tessdata` holds the `.traineddata` packs.
pub fn tesseract(png: &std::path::Path, lang: &str, tessdata: &std::path::Path) -> Result<String, String> {
    let out = Command::new("tesseract")
        .arg(png)
        .arg("stdout")
        .args(["-l", lang, "--tessdata-dir"])
        .arg(tessdata)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&out.stderr).into_owned()) }
}

/// `ocrs` (pure Rust, `rten` runtime): detection + recognition models, Latin script.
pub struct Ocrs {
    engine: ocrs::OcrEngine,
}

impl Ocrs {
    /// Loads both models (the time of this call is the engine's cold start).
    pub fn load(dir: &std::path::Path) -> Result<Self, String> {
        let detection = rten::Model::load_file(dir.join("text-detection.onnx")).map_err(|e| e.to_string())?;
        let recognition = rten::Model::load_file(dir.join("text-recognition.onnx")).map_err(|e| e.to_string())?;
        let engine = ocrs::OcrEngine::new(ocrs::OcrEngineParams {
            detection_model: Some(detection),
            recognition_model: Some(recognition),
            ..Default::default()
        })
        .map_err(|e| e.to_string())?;
        Ok(Self { engine })
    }

    /// Recognises one image file.
    pub fn recognize(&self, png: &std::path::Path) -> Result<String, String> {
        let img = image::open(png).map_err(|e| e.to_string())?.into_rgb8();
        let source = ocrs::ImageSource::from_bytes(img.as_raw(), img.dimensions()).map_err(|e| e.to_string())?;
        let input = self.engine.prepare_input(source).map_err(|e| e.to_string())?;
        self.engine.get_text(&input).map_err(|e| e.to_string())
    }
}

/// Apple Vision `VNRecognizeTextRequest` through `objc2-vision`.
#[cfg(target_os = "macos")]
pub mod vision {
    use objc2::AnyThread;
    use objc2::rc::Retained;
    use objc2_foundation::{NSArray, NSData, NSDictionary, NSString};
    use objc2_vision::{VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel};

    /// The languages the accurate recognizer supports on this OS (BCP-47 tags such as `en-US`).
    pub fn supported_languages() -> Vec<String> {
        let request = unsafe { VNRecognizeTextRequest::new() };
        unsafe { request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate) };
        match unsafe { request.supportedRecognitionLanguagesAndReturnError() } {
            Ok(list) => list.iter().map(|s| s.to_string()).collect(),
            Err(_) => Vec::new(),
        }
    }

    /// Recognises PNG bytes; `languages` empty means automatic language detection. Lines are ordered top to bottom.
    pub fn recognize(png: &[u8], languages: &[&str], accurate: bool) -> Result<String, String> {
        unsafe {
            let request = VNRecognizeTextRequest::new();
            request.setRecognitionLevel(if accurate { VNRequestTextRecognitionLevel::Accurate } else { VNRequestTextRecognitionLevel::Fast });
            request.setUsesLanguageCorrection(true);
            if languages.is_empty() {
                request.setAutomaticallyDetectsLanguage(true);
            } else {
                let tags: Vec<Retained<NSString>> = languages.iter().map(|l| NSString::from_str(l)).collect();
                request.setRecognitionLanguages(&NSArray::from_retained_slice(&tags));
            }
            let data = NSData::with_bytes(png);
            let handler = VNImageRequestHandler::initWithData_options(VNImageRequestHandler::alloc(), &data, &NSDictionary::new());
            let as_request: Retained<VNRequest> = Retained::into_super(Retained::into_super(request.clone()));
            handler.performRequests_error(&NSArray::from_retained_slice(&[as_request])).map_err(|e| e.localizedDescription().to_string())?;
            let mut lines: Vec<(f64, String)> = Vec::new();
            if let Some(results) = request.results() {
                for observation in results.iter() {
                    // Candidates are sorted by confidence; the first is the answer.
                    if let Some(best) = observation.topCandidates(1).iter().next() {
                        let b = observation.boundingBox();
                        // Vision's origin is bottom-left: a larger top edge means higher on the page.
                        lines.push((b.origin.y + b.size.height, best.string().to_string()));
                    }
                }
            }
            lines.sort_by(|a, b| b.0.total_cmp(&a.0));
            Ok(lines.into_iter().map(|l| l.1).collect::<Vec<_>>().join("\n"))
        }
    }
}
