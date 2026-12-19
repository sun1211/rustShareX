//! Reads a property list file (XML or binary) without a child process, for the managed-preferences policies (plan v6 card S1).
//!
//! It replaces `plutil -convert json`, which cost one process per plist and read the policies several times at start-up.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};
use serde_json::{Map, Number, Value};
use std::path::Path;

/// The values of `keys` in the property list at `path`, as JSON: a number or a boolean becomes a whole number (a boolean is 0
/// or 1, as `plutil` printed it), a text stays a text, anything else is left out. `None` when the file is missing or is not a
/// property list whose top level is a dictionary.
pub fn read_keys(path: &Path, keys: &[&str]) -> Option<Map<String, Value>> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(path.to_str()?));
    // SAFETY: `dictionaryWithContentsOfURL:error:` takes a valid file URL and returns an error object instead of throwing
    let dict: Retained<NSDictionary<NSString, AnyObject>> =
        unsafe { NSDictionary::dictionaryWithContentsOfURL_error(&url) }.ok()?;
    let mut out = Map::new();
    // Each key that is in the file, with the kinds of value a policy has
    for key in keys {
        // A key that is not set is no policy of this name
        let Some(value) = dict.objectForKey(&NSString::from_str(key)) else {
            // Not set: no policy of this name
            continue;
        };
        // A number or boolean, then a text; other kinds are not policies
        if let Ok(number) = value.clone().downcast::<NSNumber>() {
            out.insert(
                (*key).to_owned(),
                Value::Number(Number::from(number.longLongValue())),
            );
        } else if let Ok(text) = value.downcast::<NSString>() {
            out.insert((*key).to_owned(), Value::String(text.to_string()));
        }
    }
    Some(out)
}
