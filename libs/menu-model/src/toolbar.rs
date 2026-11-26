//! The actions toolbar and the quick task menu editor: the lists they edit, the jobs they can hold, and the text shown.
//!
//! Original: `ActionsToolbarWindow`, `QuickTaskMenuEditorWindow`. Ported from: `$TS features/tools/actions-toolbar.ts`.

use sx_contracts::flags::{
    AFTER_CAPTURE_NAMES, AFTER_UPLOAD_NAMES, AfterCaptureTasks as C, AfterUploadTasks,
};
use sx_contracts::jobs::JobKind;

/// "RectangleRegion" -> "Rectangle region": the readable name of a job or task.
pub fn job_title(job: &str) -> String {
    let chars: Vec<char> = job.chars().collect();
    let mut spaced = String::new();
    // Break camel case: before an upper-case letter that follows a lower-case letter or digit,
    // and before the last capital of an acronym run that is followed by a lower-case letter
    for (index, current) in chars.iter().copied().enumerate() {
        let before = index.checked_sub(1).and_then(|i| chars.get(i)).copied();
        let after = chars.get(index + 1).copied();
        let after_word = before.is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && current.is_ascii_uppercase();
        let ends_acronym = before.is_some_and(|b| b.is_ascii_uppercase())
            && current.is_ascii_uppercase()
            && after.is_some_and(|a| a.is_ascii_lowercase());
        // A boundary gets one space
        if after_word || ends_acronym {
            spaced.push(' ');
        }
        spaced.push(current);
    }
    // First letter stays, the rest is lower case
    let mut lowered = String::new();
    // Walk the characters once to lower everything after the first
    for (index, current) in spaced.chars().enumerate() {
        // The first character keeps its case
        if index == 0 {
            lowered.push(current);
        } else {
            lowered.extend(current.to_lowercase());
        }
    }
    restore_acronyms(&lowered)
}

/// Upper-case the whole words `ocr`, `qr`, `gif` and `url` (any case), as `\b(ocr|qr|gif|url)\b` would.
fn restore_acronyms(text: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    // Split into runs of word characters and everything else
    for current in text.chars() {
        // A word character extends the current word
        if current.is_ascii_alphanumeric() || current == '_' {
            word.push(current);
        } else {
            flush_word(&mut out, &mut word);
            out.push(current);
        }
    }
    flush_word(&mut out, &mut word);
    out
}

/// Append a finished word, upper-cased when it is one of the acronyms.
fn flush_word(out: &mut String, word: &mut String) {
    // The acronym words stay in capitals
    if matches!(word.to_ascii_lowercase().as_str(), "ocr" | "qr" | "gif" | "url") {
        out.push_str(&word.to_ascii_uppercase());
    } else {
        out.push_str(word);
    }
    word.clear();
}

/// Jobs the toolbar can hold: everything but the exit and window-bookkeeping ones; `None` is the separator.
pub fn toolbar_job_choices() -> Vec<JobKind> {
    JobKind::ALL
        .iter()
        .copied()
        .filter(|job| !matches!(job, JobKind::None | JobKind::ExitShareX | JobKind::DisableHotkeys))
        .collect()
}

/// One entry of the editor's Add button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolbarChoice {
    /// The job (`None` is the separator).
    pub job: JobKind,
    /// Its readable name.
    pub label: String,
}

/// The jobs menu of the editor's Add button: the separator first, then the jobs.
pub fn toolbar_add_choices() -> Vec<ToolbarChoice> {
    let mut choices = vec![ToolbarChoice {
        job: JobKind::None,
        label: "Separator".to_owned(),
    }];
    choices.extend(toolbar_job_choices().into_iter().map(|job| ToolbarChoice {
        job,
        label: job_title(job.row().name),
    }));
    choices
}

/// The `None` job is the separator.
pub fn is_toolbar_separator(job: &str) -> bool {
    job == "None"
}

/// Add after the selected row (or at the end).
pub fn add_toolbar_job(list: &[String], job: &str, after_index: Option<usize>) -> Vec<String> {
    // No selection, or one past the end, appends
    let at = after_index.map_or(list.len(), |index| (index + 1).min(list.len()));
    let mut next = list.to_vec();
    next.insert(at, job.to_owned());
    next
}

/// Remove one row; an index outside the list changes nothing.
pub fn remove_toolbar_job<T: Clone>(list: &[T], index: i64) -> Vec<T> {
    // A negative or too large index is not a row
    let Some(at) = usize::try_from(index).ok().filter(|at| *at < list.len()) else {
        // Nothing to remove
        return list.to_vec();
    };
    let mut next = list.to_vec();
    next.remove(at);
    next
}

/// Move one row up (`-1`) or down (`1`); off either end nothing moves.
pub fn move_toolbar_job<T: Clone>(list: &[T], index: i64, delta: i64) -> Vec<T> {
    let target = index.saturating_add(delta);
    // Both the row and its target must be inside the list
    let (Some(from), Some(to)) = (
        usize::try_from(index).ok().filter(|at| *at < list.len()),
        usize::try_from(target).ok().filter(|at| *at < list.len()),
    ) else {
        // Out of the list or off either end: nothing to swap
        return list.to_vec();
    };
    let mut next = list.to_vec();
    next.swap(from, to);
    next
}

/// The editor's row text: the job's title or "Separator".
pub fn toolbar_row_label(job: &str) -> String {
    // The separator has no title
    if is_toolbar_separator(job) {
        "Separator".to_owned()
    } else {
        job_title(job)
    }
}

/// An entry of the quick task menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickTask {
    /// The shown name; the task names are used without it.
    pub name: Option<String>,
    /// After-capture tasks it runs.
    pub after_capture: C,
    /// After-upload tasks it runs.
    pub after_upload: AfterUploadTasks,
}

/// A task without after-capture actions is a menu separator.
fn is_quick_task_separator(task: &QuickTask) -> bool {
    task.after_capture.is_empty()
}

/// The names of the set bits, in bit order.
fn flag_names(bits: u32, names: &[&'static str]) -> Vec<&'static str> {
    names
        .iter()
        .enumerate()
        .filter(|(bit, _)| bits & (1 << bit) != 0)
        .map(|(_, name)| *name)
        .collect()
}

/// The menu label: the name, or the after-capture task names when it has none.
pub fn quick_task_label(task: &QuickTask) -> String {
    // A non-empty name wins
    match task.name.as_deref().filter(|name| !name.is_empty()) {
        Some(name) => name.to_owned(),
        None => flag_names(task.after_capture.bits(), &AFTER_CAPTURE_NAMES).join(", "),
    }
}

/// "capture tasks • After upload: ...": the second line of a quick task row.
pub fn quick_task_summary(task: &QuickTask) -> String {
    // A task without after-capture actions is a separator
    if is_quick_task_separator(task) {
        return "Separator".to_owned();
    }
    let titles = |names: Vec<&str>| names.into_iter().map(job_title).collect::<Vec<_>>().join(", ");
    let capture = titles(flag_names(task.after_capture.bits(), &AFTER_CAPTURE_NAMES));
    let upload = titles(flag_names(task.after_upload.bits(), &AFTER_UPLOAD_NAMES));
    // Without upload tasks the summary is the capture list alone
    if upload.is_empty() {
        capture
    } else {
        format!("{capture} • After upload: {upload}")
    }
}

/// The row title: the label, or "Separator".
pub fn quick_task_row_title(task: &QuickTask) -> String {
    // A separator has no label
    if is_quick_task_separator(task) {
        "Separator".to_owned()
    } else {
        quick_task_label(task)
    }
}

/// Builds an item from the editor's text box and checkboxes; a blank name is left out.
pub fn build_quick_task(name: &str, after_capture: C, after_upload: AfterUploadTasks) -> QuickTask {
    let trimmed = name.trim();
    QuickTask {
        name: (!trimmed.is_empty()).then(|| trimmed.to_owned()),
        after_capture,
        after_upload,
    }
}

/// The after-capture tasks a quick task may run: not the ones that would open this very menu or a second window.
pub const QUICK_TASK_CAPTURE_CHOICES: [C; 20] = [
    C::BEAUTIFY_IMAGE,
    C::ADD_IMAGE_EFFECTS,
    C::ANNOTATE_IMAGE,
    C::COPY_IMAGE_TO_CLIPBOARD,
    C::PIN_TO_SCREEN,
    C::SEND_IMAGE_TO_PRINTER,
    C::SAVE_IMAGE_TO_FILE,
    C::SAVE_IMAGE_TO_FILE_WITH_DIALOG,
    C::SAVE_THUMBNAIL_IMAGE_TO_FILE,
    C::PERFORM_ACTIONS,
    C::COPY_FILE_TO_CLIPBOARD,
    C::COPY_FILE_PATH_TO_CLIPBOARD,
    C::COPY_FOLDER_PATH_TO_CLIPBOARD,
    C::SHOW_IN_EXPLORER,
    C::ANALYZE_IMAGE,
    C::SCAN_QR_CODE,
    C::DO_OCR,
    C::SHOW_BEFORE_UPLOAD_WINDOW,
    C::UPLOAD_IMAGE_TO_HOST,
    C::DELETE_FILE,
];

/// Replace the item at `index`; an index outside the list appends it.
pub fn replace_quick_task(list: &[QuickTask], index: i64, item: QuickTask) -> Vec<QuickTask> {
    let mut next = list.to_vec();
    // A valid index replaces in place, anything else appends
    match usize::try_from(index).ok().filter(|at| *at < next.len()) {
        Some(at) => next[at] = item,
        None => next.push(item),
    }
    next
}

/// Move one item up (`-1`) or down (`1`).
pub fn move_quick_task(list: &[QuickTask], index: i64, delta: i64) -> Vec<QuickTask> {
    move_toolbar_job(list, index, delta)
}

/// Remove one item.
pub fn remove_quick_task(list: &[QuickTask], index: i64) -> Vec<QuickTask> {
    remove_toolbar_job(list, index)
}
