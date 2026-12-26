//! `OcrEngine` (architect §7.11). Original: `OCRHelper` with `Windows.Media.Ocr`.
//! Ported from: `$TS packages/core/src/interfaces/ml.ts`.

use crate::error::PlatformResult;
use sx_contracts::cancel::Cancel;
use sx_contracts::image::EncodedImage;

/// A language the engine can read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OcrLanguage {
    /// BCP-47 code.
    pub code: String,
    /// Name shown to the user.
    pub name: String,
}

/// How to recognise.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OcrOptions {
    /// Language code from [`OcrEngine::languages`].
    pub language: String,
    /// Scale applied to the picture before recognising.
    pub scale_factor: Option<f64>,
    /// The picture holds one line of text.
    pub single_line: bool,
    /// Where downloaded language packs (`<code>.traineddata`) are, for an engine that reads them.
    pub data_folder: Option<std::path::PathBuf>,
}

/// What was read.
#[derive(Clone, Debug, PartialEq)]
pub struct OcrResult {
    /// The text.
    pub text: String,
    /// Engine confidence in 0..=1, when it reports one.
    pub confidence: Option<f64>,
}

/// Text recognition.
pub trait OcrEngine: Send + Sync {
    /// Languages the engine has data for.
    fn languages(&self) -> PlatformResult<Vec<OcrLanguage>>;
    /// Reads `image`; an unknown language is `Invalid`, a set `cancel` is `Cancelled`.
    fn recognize(
        &self,
        image: &EncodedImage,
        options: &OcrOptions,
        cancel: &dyn Cancel,
    ) -> PlatformResult<OcrResult>;
}
