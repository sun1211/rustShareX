//! Fakes for the secret store, the history database, OCR and the ML runtime.
//!
//! Original: none. Ported from: `$TS packages/core/src/testing/fakes/memory-stores.ts` and the OCR/ML fakes of
//! `misc-fakes.ts`.

use super::lock;
use crate::error::{PlatformError, PlatformResult};
use crate::history_db::{HistoryDb, HistoryFilter, HistoryItem, HistoryRecord, apply_filter};
use crate::ml::{MlDevice, MlInput, MlRuntime, MlSession, ModelSource, Tensor};
use crate::ocr::{OcrEngine, OcrLanguage, OcrOptions, OcrResult};
use crate::secure_store::SecureStore;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use sx_contracts::cancel::Cancel;
use sx_contracts::image::EncodedImage;

/// Secrets in memory, counting what it is asked (a settings save should cost few calls).
#[derive(Clone, Default)]
pub struct MemorySecureStore {
    data: Arc<Mutex<BTreeMap<String, String>>>,
    calls: Arc<Mutex<StoreCalls>>,
}

/// How often each operation ran.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StoreCalls {
    /// `get` calls.
    pub gets: u32,
    /// `set` calls.
    pub sets: u32,
    /// `delete` calls.
    pub deletes: u32,
}

impl MemorySecureStore {
    /// Empty.
    pub fn new() -> Self {
        Self::default()
    }

    /// The operation counts so far.
    pub fn calls(&self) -> StoreCalls {
        *lock(&self.calls)
    }

    /// The stored keys; values are never exposed here so a test cannot leak them into a message.
    pub fn keys(&self) -> Vec<String> {
        lock(&self.data).keys().cloned().collect()
    }
}

impl SecureStore for MemorySecureStore {
    fn get(&self, key: &str) -> PlatformResult<Option<String>> {
        lock(&self.calls).gets += 1;
        Ok(lock(&self.data).get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> PlatformResult<()> {
        lock(&self.calls).sets += 1;
        lock(&self.data).insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    fn delete(&self, key: &str) -> PlatformResult<()> {
        lock(&self.calls).deletes += 1;
        lock(&self.data).remove(key);
        Ok(())
    }
}

/// The history table in memory with the semantics of the original SQLite schema.
#[derive(Clone, Default)]
pub struct MemoryHistoryDb {
    rows: Arc<Mutex<Vec<HistoryRecord>>>,
    next_id: Arc<Mutex<i64>>,
}

impl MemoryHistoryDb {
    /// Empty; the first id is 1.
    pub fn new() -> Self {
        Self::default()
    }

    fn take_id(&self) -> i64 {
        let mut next = lock(&self.next_id);
        *next += 1;
        *next
    }
}

/// Rows count as the same import when path, URL and time are equal.
fn dup_key(item: &HistoryItem) -> (String, String, String) {
    (item.file_path.clone(), item.url.clone(), item.date_time.clone())
}

impl HistoryDb for MemoryHistoryDb {
    fn add(&self, item: &HistoryItem) -> PlatformResult<i64> {
        let id = self.take_id();
        lock(&self.rows).push(HistoryRecord {
            id,
            item: item.clone(),
        });
        Ok(id)
    }

    fn query(&self, filter: &HistoryFilter) -> PlatformResult<Vec<HistoryRecord>> {
        // Rows are appended, so reverse for newest first; the filter applies the cap last.
        let rows: Vec<HistoryRecord> = lock(&self.rows).iter().rev().cloned().collect();
        Ok(apply_filter(rows, filter))
    }

    fn by_ids(&self, ids: &[i64]) -> PlatformResult<Vec<HistoryRecord>> {
        let rows = lock(&self.rows);
        // The order of `ids`, unknown ids skipped.
        Ok(ids
            .iter()
            .filter_map(|id| rows.iter().find(|r| r.id == *id).cloned())
            .collect())
    }

    fn update(&self, record: &HistoryRecord) -> PlatformResult<()> {
        let mut rows = lock(&self.rows);
        // Updating a row that does not exist is an error.
        match rows.iter_mut().find(|r| r.id == record.id) {
            Some(slot) => {
                *slot = record.clone();
                Ok(())
            }
            None => Err(PlatformError::NotFound(format!("history row {}", record.id))),
        }
    }

    fn delete(&self, ids: &[i64]) -> PlatformResult<()> {
        lock(&self.rows).retain(|r| !ids.contains(&r.id));
        Ok(())
    }

    fn import_legacy(&self, items: &[HistoryItem]) -> PlatformResult<()> {
        let mut seen: Vec<_> = lock(&self.rows).iter().map(|r| dup_key(&r.item)).collect();
        // Keep the batch order.
        for item in items {
            // Already imported rows are skipped, also within the batch itself.
            if seen.contains(&dup_key(item)) {
                continue;
            }
            seen.push(dup_key(item));
            self.add(item)?;
        }
        Ok(())
    }
}

/// OCR that answers from a script: the text registered for an image's bytes, else `default_text`.
#[derive(Clone, Default)]
pub struct FakeOcr {
    languages: Vec<OcrLanguage>,
    script: Arc<Mutex<Vec<(Vec<u8>, String)>>>,
    default_text: String,
}

impl FakeOcr {
    /// Knows `languages` (code, name) and answers `default_text` for unscripted images.
    pub fn new(languages: &[(&str, &str)], default_text: &str) -> Self {
        Self {
            languages: languages
                .iter()
                .map(|(c, n)| OcrLanguage {
                    code: (*c).to_owned(),
                    name: (*n).to_owned(),
                })
                .collect(),
            script: Arc::default(),
            default_text: default_text.to_owned(),
        }
    }

    /// Answers `text` for an image with exactly these bytes.
    pub fn script(&self, bytes: &[u8], text: &str) {
        lock(&self.script).push((bytes.to_vec(), text.to_owned()));
    }
}

impl OcrEngine for FakeOcr {
    fn languages(&self) -> PlatformResult<Vec<OcrLanguage>> {
        Ok(self.languages.clone())
    }

    fn recognize(
        &self,
        image: &EncodedImage,
        options: &OcrOptions,
        cancel: &dyn Cancel,
    ) -> PlatformResult<OcrResult> {
        // A cancelled recognition does no work.
        if cancel.is_cancelled() {
            // Report cancellation.
            return Err(PlatformError::Cancelled);
        }
        // An unknown language is the caller's mistake.
        if !self.languages.iter().any(|l| l.code == options.language) {
            return Err(PlatformError::Invalid(format!("language {}", options.language)));
        }
        let text = lock(&self.script)
            .iter()
            .find(|(b, _)| b.as_slice() == &*image.bytes)
            .map_or_else(|| self.default_text.clone(), |(_, t)| t.clone());
        Ok(OcrResult {
            text,
            confidence: Some(1.0),
        })
    }
}

/// What a fake model computes from its inputs.
pub type ModelFn = Arc<dyn Fn(&[(String, Tensor)]) -> Vec<(String, Tensor)> + Send + Sync>;

/// ML runtime with registered models (id → checksum and behaviour).
#[derive(Clone, Default)]
pub struct FakeMl {
    models: Arc<Mutex<BTreeMap<String, (Option<String>, MlInput, ModelFn)>>>,
}

impl FakeMl {
    /// No models: every load is `NotFound`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a model.
    pub fn register(&self, id: &str, sha256: Option<&str>, input: MlInput, run: ModelFn) {
        lock(&self.models).insert(id.to_owned(), (sha256.map(str::to_owned), input, run));
    }
}

struct FakeSession {
    input: MlInput,
    run: ModelFn,
}

impl MlSession for FakeSession {
    fn input(&self) -> Option<MlInput> {
        Some(self.input.clone())
    }

    fn run(&mut self, inputs: &[(String, Tensor)]) -> PlatformResult<Vec<(String, Tensor)>> {
        // Every tensor must hold exactly the number of values its dimensions say.
        for (name, t) in inputs {
            let want = t.dims.iter().try_fold(1usize, |a, d| a.checked_mul(*d));
            // A size mismatch (or overflow) means the tensor is malformed.
            if want != Some(t.data.len()) {
                // Name the offending input.
                return Err(PlatformError::Invalid(format!(
                    "tensor {name}: dims do not match data"
                )));
            }
        }
        Ok((self.run)(inputs))
    }
}

impl MlRuntime for FakeMl {
    fn load(&self, model: &ModelSource, _device: MlDevice) -> PlatformResult<Box<dyn MlSession>> {
        let models = lock(&self.models);
        let (sha, input, run) = models
            .get(&model.id)
            .ok_or_else(|| PlatformError::NotFound(format!("model {}", model.id)))?;
        // A pinned checksum must match the file that was registered.
        if let (Some(want), Some(have)) = (&model.sha256, sha) {
            if want != have {
                return Err(PlatformError::Invalid(format!(
                    "checksum of model {} differs",
                    model.id
                )));
            }
        }
        Ok(Box::new(FakeSession {
            input: input.clone(),
            run: Arc::clone(run),
        }))
    }
}
