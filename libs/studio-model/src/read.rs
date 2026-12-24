//! Reading JSON without ever refusing a file: a field that is missing or has the wrong type keeps its default.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

/// `T::default()` with every key of `source` that fits laid over it. Keys that `T` does not have are ignored.
pub(crate) fn overlay<T: Default + Serialize + DeserializeOwned>(source: &Value) -> T {
    let fallback = T::default();
    // The default as an object says which keys exist; a type that is not an object has nothing to lay over
    let (Some(source), Ok(Value::Object(mut fields))) = (source.as_object(), serde_json::to_value(&fallback))
    else {
        // Not an object: the whole group is missing
        return fallback;
    };
    // The usual file is sound: take all its values in one go
    let mut whole = fields.clone();
    copy_known(source, &mut whole);
    // Only a file with a bad value needs the slow way below
    if let Ok(value) = serde_json::from_value(Value::Object(whole)) {
        return value;
    }
    let keys: Vec<String> = fields.keys().cloned().collect();
    // Key by key, so that one bad value costs only its own field
    for key in keys {
        // A key the file does not have keeps the default
        let Some(value) = source.get(&key) else { continue };
        let before = fields.insert(key.clone(), value.clone());
        let fits = serde_json::from_value::<T>(Value::Object(fields.clone())).is_ok();
        // A value of the wrong type or an unknown name is put back to the default
        if let (false, Some(before)) = (fits, before) {
            fields.insert(key, before);
        }
    }
    serde_json::from_value(Value::Object(fields)).unwrap_or(fallback)
}

/// Copies the values of the keys that `target` already has.
fn copy_known(source: &Map<String, Value>, target: &mut Map<String, Value>) {
    // Unknown keys stay out: they belong to another group or to a newer version
    for (key, slot) in target.iter_mut() {
        // A missing key keeps the default
        if let Some(value) = source.get(key) {
            *slot = value.clone();
        }
    }
}

/// Something with a place on the timeline.
pub(crate) trait Span {
    /// The start and the end.
    fn span_mut(&mut self) -> (&mut i64, &mut i64);
    /// The start and the end.
    fn span(&self) -> (i64, i64);
    /// The unique name.
    fn id(&self) -> &str;
    /// The unique name.
    fn id_mut(&mut self) -> &mut String;
    /// The row on the timeline; most kinds have one row.
    fn track(&self) -> u32 {
        0
    }
    /// Changes the row, where there is more than one.
    fn set_track(&mut self, _track: u32) {}
}

/// Gives a type its place and its name.
macro_rules! span {
    ($($name:ty $(, $track:ident)?);+) => {$(
        impl crate::read::Span for $name {
            fn span_mut(&mut self) -> (&mut i64, &mut i64) {
                (&mut self.start_ms, &mut self.end_ms)
            }
            fn span(&self) -> (i64, i64) {
                (self.start_ms, self.end_ms)
            }
            fn id(&self) -> &str {
                &self.id
            }
            fn id_mut(&mut self) -> &mut String {
                &mut self.id
            }
            $(
                fn track(&self) -> u32 {
                    self.$track
                }
                fn set_track(&mut self, track: u32) {
                    self.$track = track;
                }
            )?
        }
    )+};
}
pub(crate) use span;

/// The items of a list with sound times; an entry without a text `id` is dropped, any other bad field keeps its default.
pub(crate) fn items<T: Default + Serialize + DeserializeOwned + Span>(source: &Value, key: &str) -> Vec<T> {
    let list = source.get(key).and_then(Value::as_array);
    list.into_iter()
        .flatten()
        .filter(|item| item.get("id").is_some_and(Value::is_string))
        .map(|item| {
            let mut read: T = overlay(item);
            // A missing end is not the same as an end at zero
            let has_end = item.get("endMs").is_some_and(Value::is_number);
            let (start, end) = read.span_mut();
            (*start, *end) = sound_span(*start, has_end.then_some(*end));
            read
        })
        .collect()
}

/// Milliseconds are whole numbers here; a file may hold a fraction, which is rounded.
pub(crate) fn round_ms<'de, D: Deserializer<'de>>(input: D) -> Result<i64, D::Error> {
    // JSON has no NaN, and the cast saturates for numbers out of range
    f64::deserialize(input).map(|ms| ms.round() as i64)
}

/// [`round_ms`] for a field that may be missing or null.
pub(crate) fn round_optional_ms<'de, D: Deserializer<'de>>(input: D) -> Result<Option<i64>, D::Error> {
    Ok(Option::<f64>::deserialize(input)?.map(|ms| ms.round() as i64))
}

/// The start and end of a region made sound: not negative, in order, at least 1 ms long. A missing end is one
/// second after the start.
pub(crate) fn sound_span(start_ms: i64, end_ms: Option<i64>) -> (i64, i64) {
    let end = end_ms.unwrap_or(start_ms.saturating_add(1000));
    let start = start_ms.min(end).max(0);
    (start, end.max(start.saturating_add(1)))
}
