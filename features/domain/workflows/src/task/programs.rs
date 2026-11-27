//! The action list (S-SET-02a): validation of one entry and the review of programs a change would add.
//!
//! Original: `ExternalProgram`, `ActionsForm`. Ported from: `$TS ui-dom/settings/task/editors.tsx` (`validateProgram`,
//! `EMPTY_PROGRAM`) and `task-settings-editor.ts` (`changedPrograms`, review RF-24).

use sx_sharex_json::{Object, Value};

/// What is wrong with an entry; the name is checked before the path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramError {
    /// The name is empty.
    Name,
    /// The program path is empty.
    Path,
}

/// The text member of an object (empty when absent).
fn text_of<'a>(program: &'a Value, key: &str) -> &'a str {
    program
        .as_object()
        .and_then(|o| o.get(key))
        .and_then(Value::as_str)
        .unwrap_or("")
}

/// A fresh entry as the Add button starts it.
pub fn new_program() -> Value {
    let mut object = Object::new();
    // New entries are active, show their window and keep the input file
    object.insert("IsActive", Value::from(true));
    object.insert("Args", Value::from(""));
    object.insert("HiddenWindow", Value::from(false));
    object.insert("DeleteInputFile", Value::from(false));
    Value::Object(object)
}

/// The first problem of an entry: the name and the program path are required.
pub fn validate_program(program: &Value) -> Option<ProgramError> {
    // The name is checked first, then the path
    if text_of(program, "Name").trim().is_empty() {
        return Some(ProgramError::Name);
    }
    // Then the path
    if text_of(program, "Path").trim().is_empty() {
        // The path is missing
        return Some(ProgramError::Path);
    }
    None
}

/// The identity of an entry for the review: path and arguments.
fn program_key(program: &Value) -> (String, String) {
    (
        text_of(program, "Path").to_owned(),
        text_of(program, "Args").to_owned(),
    )
}

/// Entries of `next` whose program path or arguments do not appear unchanged in `previous`.
pub fn changed_programs(previous: &[Value], next: &[Value]) -> Vec<Value> {
    let known: Vec<(String, String)> = previous.iter().map(program_key).collect();
    next.iter()
        .filter(|program| !known.contains(&program_key(program)))
        .cloned()
        .collect()
}
