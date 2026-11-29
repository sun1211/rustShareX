//! A scripted OCR edge shared by the host, kernel and window tests (Ported from: the `setup` of `$TS ocr-host.test.ts`).
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use sx_feature_tools_data::ocr::io::{OcrIo, PackOutcome};
use sx_tools_data::ocr::{
    OCR_LANGUAGE_PACKS, OcrLanguageChoice, OcrLanguagePack, OcrOptions, OcrOverrides, OcrPackState,
    OcrPackStatus, OcrRunResult,
};

/// What the test decides.
pub struct Script {
    /// Silent mode of the saved options.
    pub silent: bool,
    /// The region the selector returns.
    pub region: Option<Vec<u8>>,
    /// The file the picker returns.
    pub picked: Option<String>,
    /// What every file converts to (`None`: not a picture).
    pub png: Option<Vec<u8>>,
    /// The recognition result.
    pub result: OcrRunResult,
    /// Codes of installed packs.
    pub installed: Vec<&'static str>,
    /// When set, `ensure_pack` blocks until the gate holds a verdict (`true` = ok).
    pub gate: Option<Arc<(Mutex<Option<bool>>, Condvar)>>,
    /// The verdict of a download without a gate.
    pub ensure_ok: bool,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            silent: false,
            region: None,
            picked: None,
            png: Some(vec![7]),
            result: OcrRunResult::Text("txt".to_owned()),
            installed: vec!["eng"],
            gate: None,
            ensure_ok: true,
        }
    }
}

/// The recording fake.
pub struct FakeIo {
    pub script: Mutex<Script>,
    pub calls: Mutex<Vec<String>>,
    pub files: Mutex<HashMap<String, String>>,
    pub options: Mutex<OcrOptions>,
    pub gate_started: Mutex<bool>,
}

impl FakeIo {
    /// A fake over `script`.
    pub fn new(script: Script) -> Arc<Self> {
        let options = OcrOptions {
            silent: script.silent,
            ..OcrOptions::default()
        };
        Arc::new(Self {
            script: Mutex::new(script),
            calls: Mutex::new(Vec::new()),
            files: Mutex::new(HashMap::new()),
            options: Mutex::new(options),
            gate_started: Mutex::new(false),
        })
    }

    /// The recorded calls so far.
    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    fn note(&self, line: String) {
        self.calls.lock().unwrap().push(line);
    }
}

impl OcrIo for FakeIo {
    fn options(&self) -> OcrOptions {
        self.options.lock().unwrap().clone()
    }

    fn set_options(&self, options: OcrOptions) {
        *self.options.lock().unwrap() = options;
        self.note("set-options".to_owned());
    }

    fn languages(&self) -> Vec<OcrLanguageChoice> {
        let installed = self.script.lock().unwrap().installed.clone();
        vec![
            OcrLanguageChoice {
                code: "en",
                name: "English",
                installed: installed.contains(&"eng"),
            },
            OcrLanguageChoice {
                code: "fr",
                name: "French",
                installed: installed.contains(&"fra"),
            },
        ]
    }

    fn recognize(
        &self,
        png: &[u8],
        overrides: &OcrOverrides,
        on_progress: &mut dyn FnMut(u64, u64),
    ) -> OcrRunResult {
        self.note(format!(
            "recognize {} {:?} {:?} {:?}",
            png.len(),
            overrides.language,
            overrides.scale_factor,
            overrides.single_line
        ));
        on_progress(1, 2);
        self.script.lock().unwrap().result.clone()
    }

    fn run_silent(&self, png: &[u8], file_path: Option<&str>) -> OcrRunResult {
        self.note(format!("silent {} {}", png.len(), file_path.unwrap_or("-")));
        self.script.lock().unwrap().result.clone()
    }

    fn service_url(&self, index: usize, text: &str) -> Option<String> {
        (index == 0).then(|| format!("https://x.y/?q={text}"))
    }

    fn region_png(&self) -> Option<Vec<u8>> {
        self.script.lock().unwrap().region.clone()
    }

    fn pick_image(&self) -> Option<String> {
        self.script.lock().unwrap().picked.clone()
    }

    fn read_file(&self, _path: &str) -> Option<Vec<u8>> {
        Some(vec![9, 9, 9])
    }

    fn write_text(&self, path: &str, text: &str) {
        self.files
            .lock()
            .unwrap()
            .insert(path.to_owned(), text.to_owned());
    }

    fn to_png(&self, _bytes: &[u8]) -> Option<Vec<u8>> {
        self.script.lock().unwrap().png.clone()
    }

    fn open_url(&self, url: &str) {
        self.note(format!("url {url}"));
    }

    fn message(&self, text: &str) {
        self.note(format!("say {text}"));
    }

    fn copy(&self, text: &str) {
        self.note(format!("copy {text}"));
    }

    fn packs(&self) -> Vec<OcrPackState> {
        let installed = self.script.lock().unwrap().installed.clone();
        OCR_LANGUAGE_PACKS
            .iter()
            .map(|p| OcrPackState {
                code: p.tesseract,
                tag: p.tag,
                name: p.name,
                size: p.size,
                installed: installed.contains(&p.tesseract),
            })
            .collect()
    }

    fn ensure_pack(&self, pack: &OcrLanguagePack, on_progress: &mut dyn FnMut(u64, u64)) -> OcrPackStatus {
        // The download reports progress, then waits for the verdict of the test
        self.note(format!("ensure {}", pack.tesseract));
        on_progress(5, 10);
        *self.gate_started.lock().unwrap() = true;
        let gate = self.script.lock().unwrap().gate.clone();
        // A gate makes the download wait for the test's verdict
        let ok = match gate {
            Some(gate) => {
                let (verdict, cv) = &*gate;
                let mut v = verdict.lock().unwrap();
                // Wait until the test gives the verdict
                while v.is_none() {
                    v = cv.wait(v).unwrap();
                }
                v.take().unwrap()
            }
            None => self.script.lock().unwrap().ensure_ok,
        };
        // A successful download leaves the pack installed
        if ok {
            self.script.lock().unwrap().installed.push(pack.tesseract);
            OcrPackStatus::Ready {
                folder: "/t".to_owned(),
            }
        } else {
            OcrPackStatus::Failed {
                message: "corrupted".to_owned(),
            }
        }
    }

    fn remove_pack(&self, pack: &OcrLanguagePack) {
        self.note(format!("remove {}", pack.tesseract));
        self.script
            .lock()
            .unwrap()
            .installed
            .retain(|c| *c != pack.tesseract);
    }

    fn open_help(&self) {
        self.note("help".to_owned());
    }
}

/// Opens a gate with a verdict.
pub fn release(gate: &Arc<(Mutex<Option<bool>>, Condvar)>, ok: bool) {
    *gate.0.lock().unwrap() = Some(ok);
    gate.1.notify_all();
}

/// Unused outcome helper for assertions.
pub fn done() -> PackOutcome {
    PackOutcome::Done
}
