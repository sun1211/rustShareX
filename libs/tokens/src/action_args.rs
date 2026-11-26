//! External-program arguments. The original builds one command-line string (`CodeMenuEntryActions.Parse`); the
//! port builds an argv vector and never uses a shell (convention §11).

/// Characters that separate elements: Unicode white space plus U+FEFF, which JavaScript's `\s` (the `$TS` rule) counts.
fn is_separator(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// Split a template into argv elements (Windows-style rules):
/// white space separates, `"double quotes"` group characters (the quotes are dropped), a quote may start or end in
/// the middle of an element (`--out="a b"` → `--out=a b`), and there is no backslash escape (Windows paths).
pub fn tokenize_args(template: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut started = false;
    // Walk the characters, tracking quotes
    for ch in template.chars() {
        // Quotes toggle grouping
        if ch == '"' {
            // A quote toggles grouping; an empty pair `""` still yields an (empty) element
            in_quotes = !in_quotes;
            started = true;
        } else if !in_quotes && is_separator(ch) {
            // Unquoted white space ends the element, if one has started
            if started {
                out.push(std::mem::take(&mut current));
            }
            current.clear();
            started = false;
        } else {
            // Any other character (or white space inside quotes) belongs to the element
            current.push(ch);
            started = true;
        }
    }
    // The last element has no trailing white space
    if started {
        out.push(current);
    }
    out
}

/// The values an action's `%input` / `%output` tokens stand for.
#[derive(Debug, Clone, Copy)]
pub struct ActionArgsInput<'a> {
    /// The file the action works on.
    pub input: &'a str,
    /// The file the action writes, when its output extension is set; without one `%output` stays as written.
    pub output: Option<&'a str>,
}

/// The four placeholders a template may contain, with the value each one stands for.
fn placeholders<'a>(values: &ActionArgsInput<'a>) -> [(&'static str, Option<&'a str>); 4] {
    [
        ("%input", Some(values.input)),
        ("$input", Some(values.input)),
        ("%output", values.output),
        ("$output", values.output),
    ]
}

/// Substitute the placeholders of one element in a single left-to-right pass, so a substituted value is never
/// scanned again (a path that contains `$output` stays as it is).
fn substitute(element: &str, values: &ActionArgsInput<'_>) -> String {
    let table = placeholders(values);
    let mut out = String::with_capacity(element.len());
    let mut rest = element;
    // Consume the element piece by piece: either a known placeholder with a value, or one character
    while !rest.is_empty() {
        let hit = table.iter().find_map(|(token, value)| {
            value
                .filter(|_| rest.starts_with(token))
                .map(|v| (token.len(), v))
        });
        // A placeholder with a value is replaced as a whole
        if let Some((len, value)) = hit {
            out.push_str(value);
            rest = &rest[len..];
        } else if let Some(ch) = rest.chars().next() {
            // Anything else (including a placeholder without a value) is copied unchanged
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}

/// Build the argv for an action. `$input`/`%input` and `$output`/`%output` are substituted *after* tokenizing, so a
/// path with spaces always stays inside its element and never splits; the `%` forms (which the original quotes) are
/// equivalent to `$` because being one element implies quoting.
pub fn build_action_argv(template: &str, values: &ActionArgsInput<'_>) -> Vec<String> {
    // 1. Split first: values are substituted after, so they can never create or merge elements
    let elements = tokenize_args(template);
    // An empty template runs the program with just the input file (original: empty Args → the quoted input)
    if elements.is_empty() {
        return vec![values.input.to_string()];
    }
    // 2. Substitute inside each element
    elements
        .iter()
        .map(|element| substitute(element, values))
        .collect()
}

/// Output path when the action declares an output extension (original: `ExternalProgram.Run`): same folder and
/// stem as the input with the action's extension; no extension means the action works in place.
pub fn action_output_path(input_path: &str, output_extension: Option<&str>) -> String {
    // No (or blank) output extension → in place
    let ext = match output_extension {
        Some(ext) if !ext.trim().is_empty() => ext,
        _ => return input_path.to_string(),
    };
    // Split folder and file at the last separator of either kind (separators are 1 byte)
    let sep = input_path.rfind(['/', '\\']);
    // With a separator the folder keeps it; without one the whole text is the file
    let (dir, file) = match sep {
        Some(at) => (&input_path[..=at], &input_path[at + 1..]),
        None => ("", input_path),
    };
    // A dot after the first character starts the extension (".hid" is a stem)
    let stem = match file.rfind('.') {
        Some(dot) if dot > 0 => &file[..dot],
        _ => file,
    };
    // The extension may be given with or without its dot
    let dot = if ext.starts_with('.') { "" } else { "." };
    format!("{dir}{stem}{dot}{ext}")
}

/// Original: `ExternalProgram.CheckExtension`. An empty list matches everything; entries are separated by commas,
/// semicolons or white space and compared case-insensitively without their leading dot.
pub fn matches_action_extension(path: &str, extensions: Option<&str>) -> bool {
    // An empty list matches every file
    let list = match extensions {
        Some(list) if !list.trim().is_empty() => list,
        _ => return true,
    };
    // The file's extension: after the last dot, or the whole text when there is no dot (as in `$TS`)
    let ext = match path.rfind('.') {
        Some(dot) => &path[dot + 1..],
        None => path,
    }
    .to_lowercase();
    list.split(|c: char| c == ',' || c == ';' || is_separator(c))
        // Compare without the leading dot
        .map(|entry| {
            entry
                .trim()
                .strip_prefix('.')
                .unwrap_or_else(|| entry.trim())
                .to_lowercase()
        })
        // Empty entries (double separators) match nothing
        .filter(|entry| !entry.is_empty())
        .any(|entry| entry == ext)
}
