//! Shared pieces of the tool windows that work on a list of files (original: the Add / Remove / Move handlers and the
//! output-path code of the tool view models). Paths are plain strings that may use either separator style.

use crate::geometry::Size;

/// The larger side of a tool preview is capped here (shared with the watermark preview).
pub const MAX_PREVIEW_DIMENSION: u32 = 1600;

/// Byte index of the last path separator of either style.
fn last_separator(path: &str) -> Option<usize> {
    // The later of the two separators wins
    match (path.rfind('/'), path.rfind('\\')) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

/// `Path.GetFileNameWithoutExtension` for either separator style.
pub fn file_name_without_extension(path: &str) -> String {
    // The name is everything after the last separator
    let name = last_separator(path).map_or(path, |i| path.get(i + 1..).unwrap_or(""));
    // A leading dot (".hidden") is part of the name, not an extension
    match name.rfind('.') {
        Some(dot) if dot > 0 => name.get(..dot).unwrap_or(name).to_owned(),
        Some(_) | None => name.to_owned(),
    }
}

/// `Path.GetDirectoryName` for either separator style; empty when the path has no directory part.
pub fn directory_of(path: &str) -> String {
    match last_separator(path) {
        // A separator after the first character: the folder is everything before it
        Some(i) if i > 0 => path.get(..i).unwrap_or("").to_owned(),
        // A separator first ("/photo.png"): the root
        Some(_) => path.get(..1).unwrap_or("").to_owned(),
        // No separator: no directory part
        None => String::new(),
    }
}

/// True for `C:\x`, `/x` and `\x`.
fn is_rooted(path: &str) -> bool {
    let mut chars = path.chars();
    // Look at the first character to classify the path
    match chars.next() {
        // A separator first
        Some('/' | '\\') => true,
        // A drive letter followed by a colon and a separator
        Some(letter) if letter.is_ascii_alphabetic() => {
            chars.next() == Some(':') && matches!(chars.next(), Some('/' | '\\'))
        }
        Some(_) | None => false,
    }
}

/// `Path.Combine`: a rooted second part replaces the first; the separator style of the first part is kept.
pub fn combine_path(folder: &str, name: &str) -> String {
    // An absolute second part wins, an empty first part leaves the second
    if folder.is_empty() || is_rooted(name) {
        return name.to_owned();
    }
    // Backslash only when the folder uses nothing but backslashes
    let separator = if folder.contains('\\') && !folder.contains('/') {
        '\\'
    } else {
        '/'
    };
    // A folder that already ends with a separator needs none added
    if folder.ends_with(['/', '\\']) {
        format!("{folder}{name}")
    } else {
        format!("{folder}{separator}{name}")
    }
}

/// `Path.ChangeExtension` (the extension is given with or without the dot).
pub fn with_extension(path: &str, extension: &str) -> String {
    // A dot inside a folder name is not an extension
    let base = match (path.rfind('.'), last_separator(path)) {
        (Some(dot), Some(separator)) if dot > separator => path.get(..dot).unwrap_or(path),
        (Some(dot), None) => path.get(..dot).unwrap_or(path),
        (Some(_) | None, _) => path,
    };
    format!("{base}.{}", extension.strip_prefix('.').unwrap_or(extension))
}

/// Original: the output path of the resizer, converter and thumbnailer: every `$filename` (ordinal, case sensitive)
/// replaced by the source's name, placed in the output folder, with the extension of the chosen format.
pub fn batch_output_path(
    output_folder: &str,
    output_file_name: &str,
    source_path: &str,
    extension: &str,
) -> String {
    let name = output_file_name.replace("$filename", &file_name_without_extension(source_path));
    with_extension(&combine_path(output_folder, &name), extension)
}

/// Original: `files.Where(File.Exists)`: only existing files are added, in order, duplicates allowed.
pub fn add_existing_files(
    list: &[String],
    files: Option<&[String]>,
    exists: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let mut out = list.to_vec();
    // Keep the files the host says exist
    for file in files.unwrap_or(&[]) {
        // Skip files that vanished
        if exists(file) {
            out.push(file.clone());
        }
    }
    out
}

/// Original: Remove: the multi-selection if any, otherwise the focused item; removes by path.
pub fn remove_selected(list: &[String], selection: &[String], focused: Option<&str>) -> Vec<String> {
    // The selection decides; the focused item only counts without one
    let targets: Vec<&str> = if selection.is_empty() {
        focused.into_iter().collect()
    } else {
        selection.iter().map(String::as_str).collect()
    };
    list.iter()
        .filter(|file| !targets.contains(&file.as_str()))
        .cloned()
        .collect()
}

/// Original: MoveUp / MoveDown: swaps with the neighbour; out of range changes nothing.
pub fn move_item(list: &[String], item: Option<&str>, delta: i32) -> Vec<String> {
    let mut out = list.to_vec();
    // The item must be in the list
    let Some(index) = item.and_then(|i| list.iter().position(|f| f == i)) else {
        // Unknown item: unchanged
        return out;
    };
    // The target must stay inside the list (already at the edge changes nothing)
    let target = i64::try_from(index).unwrap_or(i64::MAX) + i64::from(delta);
    // Negative targets cannot convert
    let Ok(target) = usize::try_from(target) else {
        // Before the first row: unchanged
        return out;
    };
    // Past the last row: unchanged
    if target >= out.len() {
        // Nothing to move
        return out;
    }
    // Remove and reinsert at the neighbour's place
    let moved = out.remove(index);
    out.insert(target, moved);
    out
}

/// Original: GetPreviewSize: the larger side is capped at 1600.
pub fn tool_preview_size(width: u32, height: u32) -> Size {
    let largest = width.max(height);
    // Small sizes are previewed as they are
    if largest <= MAX_PREVIEW_DIMENSION {
        return Size { width, height };
    }
    // Scale both sides by the same factor, never below one pixel
    let scale = f64::from(MAX_PREVIEW_DIMENSION) / f64::from(largest);
    let scaled = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    Size {
        width: scaled(width),
        height: scaled(height),
    }
}
