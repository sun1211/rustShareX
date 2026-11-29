//! Contract suites for the OCR engine and the ML runtime.

use crate::error::PlatformError;
use crate::ml::{MlDevice, MlRuntime, ModelSource, Tensor};
use crate::ocr::{OcrEngine, OcrOptions};
use std::collections::BTreeSet;
use sx_contracts::cancel::{CancelSource, CancelToken};
use sx_contracts::image::EncodedImage;

/// `image` is a picture the engine can read and `language` one it lists.
///
/// Covers: [F-OCR-CONTRACT] languages, a result in range, an unknown language, a cancelled run.
pub fn ocr_engine(e: &dyn OcrEngine, image: &EncodedImage, language: &str) {
    // codes are not empty and not repeated, and the wanted language is offered
    let languages = e.languages().unwrap();
    let codes: BTreeSet<_> = languages.iter().map(|l| l.code.clone()).collect();
    assert_eq!(codes.len(), languages.len(), "language codes repeat");
    assert!(codes.iter().all(|c| !c.is_empty()));
    assert!(codes.contains(language), "{language} is not offered");
    let options = OcrOptions {
        language: language.into(),
        ..OcrOptions::default()
    };
    // a known language gives a result; a reported confidence is within 0..=1
    let result = e.recognize(image, &options, &CancelToken::default()).unwrap();
    // Confidence is optional; an engine that reports one reports a probability
    if let Some(confidence) = result.confidence {
        assert!((0.0..=1.0).contains(&confidence), "{confidence}");
    }
    // an unknown language is the caller's mistake
    let unknown = OcrOptions {
        language: "xx-contract".into(),
        ..OcrOptions::default()
    };
    assert!(matches!(
        e.recognize(image, &unknown, &CancelToken::default()),
        Err(PlatformError::Invalid(_))
    ));
    // a cancelled run does no work
    let cancel = CancelToken::default();
    cancel.cancel();
    assert_eq!(
        e.recognize(image, &options, &cancel).unwrap_err(),
        PlatformError::Cancelled
    );
}

/// `good` loads; `missing` names a model that does not exist; `bad_checksum` (when the runtime checks) names a
/// model with a wrong SHA-256.
///
/// Covers: [F-ML-CONTRACT] load, input description, run, a tensor whose dims do not match, NotFound, bad checksum.
pub fn ml_runtime(
    r: &dyn MlRuntime,
    good: &ModelSource,
    missing: &ModelSource,
    bad_checksum: Option<&ModelSource>,
) {
    // a missing model is NotFound
    assert!(matches!(
        r.load(missing, MlDevice::Cpu),
        Err(PlatformError::NotFound(_))
    ));
    // a checksum that differs is Invalid
    if let Some(bad) = bad_checksum {
        assert!(matches!(
            r.load(bad, MlDevice::Cpu),
            Err(PlatformError::Invalid(_))
        ));
    }
    let mut session = r.load(good, MlDevice::Cpu).unwrap();
    // the first input is described; a dynamic dimension (0) is given size 1
    let input = session.input().expect("the runtime describes its input");
    let dims: Vec<usize> = input.dimensions.iter().map(|d| (*d).max(1)).collect();
    let count: usize = dims.iter().product();
    let tensor = Tensor {
        data: vec![0.5; count],
        dims: dims.clone(),
    };
    // a matching tensor runs
    session.run(&[(input.name.clone(), tensor)]).unwrap();
    // a tensor whose data does not fill its dims is Invalid
    let short = Tensor {
        data: vec![0.5; count + 1],
        dims,
    };
    assert!(matches!(
        session.run(&[(input.name, short)]),
        Err(PlatformError::Invalid(_))
    ));
}
