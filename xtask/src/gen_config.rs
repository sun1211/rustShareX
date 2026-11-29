//! `cargo xtask gen-config [--check]`: writes `libs/config/src/generated.rs` (the schema tables of every settings class)
//! from `docs/review/sharex-settings-reference.md` and `libs/config/data/enums.toml` (card R2-02).
//!
//! Original: none. Ported from: `$TS tools/gen_schemas.py` (the same reference tables, the same type and default rules).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

/// The settings reference the schemas are generated from.
const REFERENCE: &str = "docs/review/sharex-settings-reference.md";
/// The enum members and values of the original.
const ENUMS: &str = "libs/config/data/enums.toml";
/// The generated file.
const OUTPUT: &str = "libs/config/src/generated.rs";
/// The generated typed structs.
const TYPED_OUTPUT: &str = "libs/config/src/typed_generated.rs";

/// Types whose JSON shape is not fixed (`System.Drawing` values, gradients, fonts): kept untouched.
const OPAQUE: &[&str] = &[
    "Color",
    "Point",
    "Size",
    "Rectangle",
    "GradientInfo",
    "ImageMargins",
    "ImageFont",
    "TimeZoneInfo",
    "SizeF",
    "PointF",
];
/// Numeric C# types that are written as floating-point numbers.
const FLOATS: &[&str] = &["float", "double", "decimal"];
/// Numeric C# types that are written as integers.
const INTS: &[&str] = &["int", "long", "byte", "short", "uint", "ulong", "ushort", "sbyte"];
/// Sections of `TaskSettings` the original's `Cleanup()` nulls when they use the defaults.
const CLEANABLE: &[&str] = &[
    "GeneralSettings",
    "ImageSettings",
    "CaptureSettings",
    "UploadSettings",
    "ExternalPrograms",
    "ToolsSettings",
    "AdvancedSettings",
];

/// Resource strings of the original's `Localization.Strings` (English text).
const RESOURCES: &[(&str, &str)] = &[
    (
        "Localization.Strings.OAuthInfo_New_account",
        "Def::Str(\"New account\")",
    ),
    (
        "Localization.Strings.ImageEffectDefault_Text",
        "Def::Str(\"Text\")",
    ),
    (
        "Localization.Strings.ImageEffectDefault_Text_watermark",
        "Def::Str(\"Text watermark\")",
    ),
    (
        "Localization.Strings.AIOptions_What_is_in_this_image",
        "Def::Str(\"What is in this image?\")",
    ),
];

/// Symbolic defaults (lists and constants built by static members) resolved by hand; the on-disk keys are used.
/// Source: the reference's Appendix B and the `$ORIG` members named in each row.
const SYMBOLS: &[(&str, &str)] = &[
    ("MinFileIDLength", "Def::Int(8)"),
    ("DefaultMultipartConcurrency", "Def::Int(4)"),
    (
        "NotificationActionButton.CreateDefaultButtons()",
        r##"Def::Json(r#"[{"Action":"CopyImageToClipboard","DismissNotification":true},{"Action":"AnnotateImage","DismissNotification":true},{"Action":"PinToScreen","DismissNotification":true},{"Action":"Upload","DismissNotification":true}]"#)"##,
    ),
    (
        "FileHelpers.ImageFileExtensions.ToList()",
        r##"Def::Json(r#"["jpg","jpeg","png","gif","bmp","ico"]"#)"##,
    ),
    (
        "FileHelpers.TextFileExtensions.ToList()",
        r##"Def::Json(r#"["txt","log","nfo","c","cpp","cc","cxx","h","hpp","hxx","cs","vb","html","htm","xhtml","xht","xml","css","js","php","bat","java","lua","py","pl","cfg","ini","dart","go","gohtml"]"#)"##,
    ),
    (
        "new List<string>(DefaultFavoriteEffects)",
        r##"Def::Json(r#"["resize_image","resize_canvas","crop_image","auto_crop_image","rotate_90_clockwise","rotate_90_counter_clockwise","rotate_180","flip_horizontal","flip_vertical"]"#)"##,
    ),
    (
        "DefaultServiceLinks",
        r##"Def::Json(r#"[{"Name":"Google Translate","Url":"https://translate.google.com/?sl=auto&tl=en&text={0}&op=translate"},{"Name":"Google Search","Url":"https://www.google.com/search?q={0}"},{"Name":"Google Images","Url":"https://www.google.com/search?q={0}&tbm=isch"},{"Name":"Bing","Url":"https://www.bing.com/search?q={0}"},{"Name":"DuckDuckGo","Url":"https://duckduckgo.com/?q={0}"},{"Name":"DeepL","Url":"https://www.deepl.com/translator#auto/en/{0}"}]"#)"##,
    ),
    (
        "QuickTaskInfo.DefaultPresets",
        r##"Def::Json(r#"[{"Name":"Save, Upload, Copy URL","AfterCaptureTasks":"SaveImageToFile, UploadImageToHost","AfterUploadTasks":"CopyURLToClipboard"},{"Name":"Save, Copy image","AfterCaptureTasks":"CopyImageToClipboard, SaveImageToFile","AfterUploadTasks":"None"},{"Name":"Save, Copy image file","AfterCaptureTasks":"SaveImageToFile, CopyFileToClipboard","AfterUploadTasks":"None"},{"Name":"Annotate, Save, Upload, Copy URL","AfterCaptureTasks":"AnnotateImage, SaveImageToFile, UploadImageToHost","AfterUploadTasks":"CopyURLToClipboard"},{"AfterCaptureTasks":"None","AfterUploadTasks":"None"},{"Name":"Upload, Copy URL","AfterCaptureTasks":"UploadImageToHost","AfterUploadTasks":"CopyURLToClipboard"},{"Name":"Save","AfterCaptureTasks":"SaveImageToFile","AfterUploadTasks":"None"},{"Name":"Copy image","AfterCaptureTasks":"CopyImageToClipboard","AfterUploadTasks":"None"},{"Name":"Annotate","AfterCaptureTasks":"AnnotateImage","AfterUploadTasks":"None"}]"#)"##,
    ),
    ("FFmpegCaptureDevice.GDIGrab.Value", "Def::Str(\"gdigrab\")"),
    ("FFmpegCaptureDevice.None.Value", "Def::Str(\"\")"),
    ("string.Empty", "Def::Str(\"\")"),
    ("Annotation.DefaultShadowColorHex", "Def::Str(\"#80000000\")"),
    // `$ORIG` Annotation.cs:54-58 (the `$TS` build used 2 / 0.6 / 1 / 1; parity follows the original, RD6)
    ("Annotation.DefaultShadowBlurRadius", "Def::Float(4.0)"),
    ("Annotation.DefaultShadowOpacity", "Def::Float(1.0)"),
    ("Annotation.DefaultShadowOffsetX", "Def::Float(3.0)"),
    ("Annotation.DefaultShadowOffsetY", "Def::Float(3.0)"),
    (
        "OneDrive.RootFolder",
        r##"Def::Json(r#"{"id":"","name":"Root folder"}"#)"##,
    ),
    (
        "GoogleDrive.MyDrive",
        r##"Def::Json(r#"{"id":"","name":"My drive"}"#)"##,
    ),
    (
        "Box.RootFolder",
        r##"Def::Json(r#"{"type":"folder","id":"0","name":"Root folder"}"#)"##,
    ),
    // `$ORIG` Mega.cs `MegaFolderInfo`: the properties are `ID` and `Name` (upper case, unlike the OneDrive/Box DTOs)
    ("Mega.RootFolder", r##"Def::Json(r#"{"ID":"","Name":""}"#)"##),
    // Original: ImageEffectPreset.GetDefaultPreset() (Canvas margin 0,0,0,30 and a gradient DrawText); the stored form
    // of `$TS` legacy/index.ts (`getDefaultPreset`). The effects' remaining properties are not written (NOT VERIFIED).
    (
        "new List<ImageEffectPreset>() { ImageEffectPreset.GetDefaultPreset() }",
        r##"Def::Json(r#"[{"Name":"","Effects":[{"$type":"ShareX.ImageEffectsLib.Canvas, ShareX.ImageEffectsLib","Margin":"0, 0, 0, 30"},{"$type":"ShareX.ImageEffectsLib.DrawText, ShareX.ImageEffectsLib","Offset":"0, 0","UseGradient":true,"Gradient":{"Type":"Vertical","Colors":[{"Color":"68, 120, 194","Location":0},{"Color":"13, 58, 122","Location":50},{"Color":"6, 36, 78","Location":50},{"Color":"23, 89, 174","Location":100}]}}]}]"#)"##,
    ),
    // The workflows feature (R2-04) fills the per-OS default hotkey list
    ("HotkeyManager.GetDefaultHotkeyList()", "Def::Json(\"[]\")"),
    ("ColorToHex(PrimaryColor)", "Def::Str(\"#FFF23C3C\")"),
    ("ColorToHex(SecondaryColor)", "Def::Str(\"#FFFAFAFA\")"),
    ("ColorToHex(Colors.Transparent)", "Def::Str(\"#00FFFFFF\")"),
    ("ColorToHex(Colors.Yellow)", "Def::Str(\"#FFFFFF00\")"),
];

/// A parsed C# type.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ty {
    Bool,
    Int,
    Float,
    Str,
    Opaque,
    Enum(String),
    Flags(String),
    Object(String),
    List(Box<Ty>),
    Dict(Box<Ty>),
}

/// One row of a class table.
struct Row {
    key: String,
    ty: Ty,
    nullable: bool,
    default: String,
    secret: bool,
    kind: String,
    platform: String,
}

/// One enum of `enums.toml`.
struct EnumInfo {
    flags: bool,
    members: Vec<String>,
    values: Vec<i64>,
}

/// A class: its group (file) and rows.
struct Class {
    group: String,
    rows: Vec<Row>,
}

/// Runs the sub-command; `--check` compares instead of writing.
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    // 1. Generate in memory from the two inputs
    let (text, typed) = generate()?;
    // 2. `--check` fails on any difference between the committed files and a fresh generation
    if args.iter().any(|arg| arg == "--check") {
        // Both outputs are compared
        for (path, fresh) in [(OUTPUT, &text), (TYPED_OUTPUT, &typed)] {
            let current = std::fs::read_to_string(path).unwrap_or_default();
            // A stale file is the failure the check exists for
            if &current != fresh {
                return Err(format!("{path} is out of date: run `cargo xtask gen-config`"));
            }
        }
        println!("xtask gen-config --check: {OUTPUT} and {TYPED_OUTPUT} are up to date");
        // Nothing is written in check mode
        return Ok(());
    }
    // 3. Otherwise write both files
    std::fs::write(TYPED_OUTPUT, typed).map_err(|error| format!("cannot write {TYPED_OUTPUT}: {error}"))?;
    std::fs::write(OUTPUT, text).map_err(|error| format!("cannot write {OUTPUT}: {error}"))?;
    println!("xtask gen-config: wrote {OUTPUT}");
    Ok(())
}

/// Builds the text of `generated.rs`.
fn generate() -> Result<(String, String), String> {
    let enums = load_enums(Path::new(ENUMS))?;
    let (class_names, tables) = load_reference_tables()?;
    let mut classes: Vec<(String, Class)> = Vec::new();
    let mut unresolved: Vec<String> = Vec::new();
    // Parse every class table with the types resolved against the class and enum names
    for (name, group, lines) in &tables {
        let mut rows = Vec::new();
        // Each table line is one persisted key
        for cells in lines {
            rows.push(parse_row(name, cells, &class_names, &enums));
        }
        classes.push((
            name.clone(),
            Class {
                group: group.clone(),
                rows,
            },
        ));
    }
    let mut out = String::new();
    emit_header(&mut out);
    emit_enums(&mut out, &enums);
    emit_classes(&mut out, &classes, &enums, &mut unresolved)?;
    // An unresolved default is a hole in the symbol table: fail instead of guessing
    if !unresolved.is_empty() {
        return Err(format!(
            "unresolved defaults (add them to SYMBOLS):\n  {}",
            unresolved.join("\n  ")
        ));
    }
    let typed = emit_typed(&classes, &enums)?;
    Ok((out, typed))
}

/// Reads `enums.toml` into name → members and values.
fn load_enums(path: &Path) -> Result<BTreeMap<String, EnumInfo>, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let table: toml::Table = text
        .parse()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let mut enums = BTreeMap::new();
    // Each top-level table is one enum
    for (name, value) in &table {
        let members = string_array(value, "members", name)?;
        let numbers = value
            .get("values")
            .and_then(toml::Value::as_array)
            .ok_or_else(|| format!("{name}: missing values"))?;
        let values: Vec<i64> = numbers.iter().filter_map(toml::Value::as_integer).collect();
        // Members and values are parallel arrays
        if values.len() != members.len() {
            return Err(format!("{name}: members and values differ in length"));
        }
        let flags = value.get("flags").and_then(toml::Value::as_bool).unwrap_or(false);
        enums.insert(
            name.clone(),
            EnumInfo {
                flags,
                members,
                values,
            },
        );
    }
    Ok(enums)
}

/// A TOML array of strings.
fn string_array(value: &toml::Value, key: &str, owner: &str) -> Result<Vec<String>, String> {
    let array = value
        .get(key)
        .and_then(toml::Value::as_array)
        .ok_or_else(|| format!("{owner}: missing {key}"))?;
    Ok(array
        .iter()
        .filter_map(toml::Value::as_str)
        .map(str::to_owned)
        .collect())
}

/// One table: class name, group and the cells of each field row.
type Table = (String, String, Vec<Vec<String>>);

/// Splits the settings reference into class tables (everything before Appendix A).
fn load_reference_tables() -> Result<(BTreeSet<String>, Vec<Table>), String> {
    let text =
        std::fs::read_to_string(REFERENCE).map_err(|error| format!("cannot read {REFERENCE}: {error}"))?;
    let mut tables: Vec<Table> = Vec::new();
    let mut group = String::new();
    let mut open = false;
    // Walk the document line by line, tracking the current file section and class
    for line in text.lines() {
        // Legacy effects belong to R2-15
        if line.starts_with("## Appendix A") {
            break;
        }
        // A `## X.json` heading starts a file section
        if let Some(rest) = line.strip_prefix("## ") {
            open = false;
            group = file_group(rest);
            continue;
        }
        // A `### Name` heading starts a class table
        if let Some(name) = line.strip_prefix("### ") {
            open = true;
            tables.push((name.trim().to_owned(), group.clone(), Vec::new()));
            continue;
        }
        // Rows are only read under a class heading
        if !open || !line.starts_with('|') || line.starts_with("|---") {
            continue;
        }
        let cells = split_row(line);
        // The header row and malformed rows carry no field
        if cells.len() < 7 || cells.first().is_some_and(|cell| cell == "Section") {
            continue;
        }
        // A row belongs to the table opened last
        if let Some(table) = tables.last_mut() {
            table.2.push(cells);
        }
    }
    let names = tables.iter().map(|table| table.0.clone()).collect();
    Ok((names, tables))
}

/// The file a `## …` heading names.
fn file_group(heading: &str) -> String {
    // The three settings files, then history and custom uploaders
    for name in ["ApplicationConfig", "HotkeysConfig", "UploadersConfig"] {
        // The heading starts with its file name
        if heading.starts_with(name) {
            return name.to_owned();
        }
    }
    // Each settings file has its own heading prefix
    if heading.starts_with("History item") {
        // The history items
        return "History".to_owned();
    }
    // The custom uploader file
    if heading.starts_with("Custom uploader") {
        // The custom uploaders
        return "Sxcu".to_owned();
    }
    heading.trim().to_owned()
}

/// Splits a markdown table row at unescaped pipes.
fn split_row(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    // A backslash-escaped pipe belongs to the cell
    for ch in inner.chars() {
        // Escape state and character decide the action
        match (escaped, ch) {
            // The pipe after a backslash is literal text
            (true, '|') => {
                current.push('|');
                escaped = false;
            }
            // Any other escaped character keeps its backslash
            (true, other) => {
                current.push('\\');
                current.push(other);
                escaped = false;
            }
            (false, '\\') => escaped = true,
            // An unescaped pipe ends the cell
            (false, '|') => cells.push(std::mem::take(&mut current).trim().to_owned()),
            (false, other) => current.push(other),
        }
    }
    cells.push(current.trim().to_owned());
    cells
}

/// Removes the surrounding backticks of a cell.
fn unquote(cell: &str) -> &str {
    cell.trim().trim_matches('`')
}

/// Builds a row from its cells: Section, Key, Type, Default, Secret, Kind, Platform, Notes.
fn parse_row(
    class: &str,
    cells: &[String],
    classes: &BTreeSet<String>,
    enums: &BTreeMap<String, EnumInfo>,
) -> Row {
    let key = unquote(&cells[1]).to_owned();
    let raw_type = unquote(&cells[2]);
    let (ty, mut nullable) = parse_type(raw_type, classes, enums);
    // `TaskSettings.Cleanup()` saves the sections that use the defaults as null
    if class == "TaskSettings" && CLEANABLE.contains(&key.as_str()) {
        nullable = true;
    }
    Row {
        key,
        ty,
        nullable,
        default: cells[3].clone(),
        secret: !cells[4].is_empty(),
        kind: cells[5].clone(),
        platform: cells[6].clone(),
    }
}

/// Maps a C# type to a schema type and whether it is nullable.
fn parse_type(raw: &str, classes: &BTreeSet<String>, enums: &BTreeMap<String, EnumInfo>) -> (Ty, bool) {
    let mut text = raw.trim();
    let nullable = text.ends_with('?');
    // `T?` is the same type, marked nullable
    if nullable {
        text = text.trim_end_matches('?');
    }
    // Collections: `List<T>` and friends, `T[]`, `Dictionary<K, V>`
    for prefix in ["List<", "IList<", "IEnumerable<", "ObservableCollection<"] {
        // A matching generic wrapper is a list of its argument
        if let Some(inner) = text.strip_prefix(prefix).and_then(|rest| rest.strip_suffix('>')) {
            // The element type decides
            return (Ty::List(Box::new(parse_type(inner, classes, enums).0)), nullable);
        }
    }
    // An array is a list too
    if let Some(inner) = text.strip_suffix("[]") {
        // The element type decides
        return (Ty::List(Box::new(parse_type(inner, classes, enums).0)), nullable);
    }
    // A dictionary is typed by its value
    if let Some(inner) = text
        .strip_prefix("Dictionary<")
        .and_then(|rest| rest.strip_suffix('>'))
    {
        // The value type follows the first top-level comma
        let value = split_top(inner, ',').into_iter().nth(1).unwrap_or_default();
        // The value type decides
        return (
            Ty::Dict(Box::new(parse_type(value.trim(), classes, enums).0)),
            nullable,
        );
    }
    // A namespace prefix does not change the type
    let base = text.rsplit('.').next().unwrap_or(text);
    // `string`, `bool` and the numeric types
    let ty = if base == "bool" {
        Ty::Bool
    } else if FLOATS.contains(&base) {
        Ty::Float
    } else if INTS.contains(&base) {
        Ty::Int
    } else if base == "string" || base == "DateTime" || base == "Guid" {
        Ty::Str
    } else if OPAQUE.contains(&base) {
        Ty::Opaque
    } else if classes.contains(base) {
        Ty::Object(base.to_owned())
    } else if let Some(info) = enums.get(base) {
        // `[Flags]` enums are stored as a list of names
        if info.flags {
            Ty::Flags(base.to_owned())
        } else {
            Ty::Enum(base.to_owned())
        }
    } else {
        // Unknown types are kept untouched, like the `$TS` generator
        Ty::Opaque
    };
    (ty, nullable)
}

/// Splits at top-level `sep`, ignoring separators inside quotes, brackets and parentheses.
fn split_top(text: &str, sep: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quoted = false;
    // Track quotes and nesting so a comma inside `new Size(1, 2)` does not split
    for ch in text.chars() {
        // Quotes, brackets and the separator are special
        match ch {
            '"' => {
                quoted = !quoted;
                current.push(ch);
            }
            '(' | '<' | '[' | '{' if !quoted => {
                depth += 1;
                current.push(ch);
            }
            ')' | '>' | ']' | '}' if !quoted => {
                depth -= 1;
                current.push(ch);
            }
            // A separator at depth zero ends the part
            c if c == sep && depth == 0 && !quoted => {
                parts.push(std::mem::take(&mut current));
            }
            other => current.push(other),
        }
    }
    parts.push(current);
    parts
}

/// The Rust expression of a type.
fn ty_expr(ty: &Ty) -> String {
    match ty {
        Ty::Bool => "Ty::Bool".to_owned(),
        Ty::Int => "Ty::Int".to_owned(),
        Ty::Float => "Ty::Float".to_owned(),
        Ty::Str => "Ty::Str".to_owned(),
        Ty::Opaque => "Ty::Opaque".to_owned(),
        Ty::Enum(name) => format!("Ty::Enum({name:?})"),
        Ty::Flags(name) => format!("Ty::Flags({name:?})"),
        Ty::Object(name) => format!("Ty::Object({name:?})"),
        Ty::List(inner) => format!("Ty::List(&{})", ty_expr(inner)),
        Ty::Dict(inner) => format!("Ty::Dict(&{})", ty_expr(inner)),
    }
}

/// The file header and imports.
fn emit_header(out: &mut String) {
    out.push_str(
        "// @generated by `cargo xtask gen-config` from docs/review/sharex-settings-reference.md and\n\
         // libs/config/data/enums.toml. Do not edit; run `cargo xtask gen-config` after changing either input.\n\
         //! The schema tables of every settings class (generated).\n\n\
         #![allow(missing_docs)]\n\n\
         use crate::schema::{Class, Def, EnumDef, Field, Ty};\n\n",
    );
}

/// The enum table.
fn emit_enums(out: &mut String, enums: &BTreeMap<String, EnumInfo>) {
    out.push_str("/// Every enum the settings use, sorted by name.\npub static ENUMS: &[EnumDef] = &[\n");
    // One entry per enum, members and values in declaration order
    for (name, info) in enums {
        let members: Vec<String> = info.members.iter().map(|m| format!("{m:?}")).collect();
        let values: Vec<String> = info.values.iter().map(i64::to_string).collect();
        let _ = writeln!(
            out,
            "    EnumDef {{ name: {name:?}, flags: {}, members: &[{}], values: &[{}] }},",
            info.flags,
            members.join(", "),
            values.join(", ")
        );
    }
    out.push_str("];\n\n");
}

/// The class table.
fn emit_classes(
    out: &mut String,
    classes: &[(String, Class)],
    enums: &BTreeMap<String, EnumInfo>,
    unresolved: &mut Vec<String>,
) -> Result<(), String> {
    out.push_str(
        "/// Every settings class in the order of the reference.\npub static CLASSES: &[Class] = &[\n",
    );
    // One entry per class, one line per field
    for (name, class) in classes {
        let _ = writeln!(
            out,
            "    Class {{\n        name: {name:?},\n        group: {:?},\n        fields: &[",
            class.group
        );
        let mut seen = BTreeSet::new();
        // Keys are unique per class (the on-disk name)
        for row in &class.rows {
            // A repeated key would silently overwrite its sibling
            if !seen.insert(row.key.clone()) {
                return Err(format!("{name}: duplicate key {}", row.key));
            }
            let default = translate_default(name, row, enums, unresolved);
            let requires = requires_of(&row.platform);
            let _ = writeln!(
                out,
                "            Field {{ key: {:?}, ty: {}, default: {}, nullable: {}, secret: {}, kind: {}, requires: {}, inert: {}, platform: {:?} }},",
                row.key,
                ty_expr(&row.ty),
                default,
                row.nullable,
                row.secret,
                option_str(&row.kind),
                requires.map_or("None".to_owned(), |text| format!("Some({text:?})")),
                row.platform.contains("inert"),
                row.platform
            );
        }
        out.push_str("        ],\n    },\n");
    }
    out.push_str("];\n");
    Ok(())
}

/// `Some("x")` for a non-empty string, `None` otherwise.
fn option_str(text: &str) -> String {
    // An empty cell means "not set"
    if text.is_empty() {
        "None".to_owned()
    } else {
        format!("Some({text:?})")
    }
}

/// The capability named by a platform cell that starts with "requires `x`".
fn requires_of(platform: &str) -> Option<String> {
    let rest = platform.strip_prefix("requires `")?;
    let end = rest.find('`')?;
    Some(rest[..end].to_owned())
}

/// Removes a trailing `(ctor)`, `(attr)`, `(attr, applied in ctor)` or `(number)` marker.
fn strip_marker(text: &str) -> &str {
    let trimmed = text.trim();
    // Only a parenthesised suffix of the known shapes is a marker
    if let Some(open) = trimmed.rfind(" (") {
        let inner = &trimmed[open + 2..];
        // The marker must close the text
        if let Some(inner) = inner.strip_suffix(')') {
            let known = inner == "ctor"
                || inner == "attr"
                || inner == "attr, applied in ctor"
                || (!inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()));
            // An unknown parenthesised suffix is part of the value
            if known {
                // The value without its marker
                return trimmed[..open].trim();
            }
        }
    }
    trimmed
}

/// Whether the text is a C# numeric literal (`-1`, `0.5`, `3f`).
fn number_literal(text: &str) -> Option<&str> {
    let body = text.trim_end_matches(['f', 'd', 'm', 'L', 'u', 'U']);
    let digits = body.strip_prefix('-').unwrap_or(body);
    // Digits with at most one dot
    let valid = !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
        && digits.matches('.').count() <= 1
        && digits.chars().any(|c| c.is_ascii_digit());
    valid.then_some(body)
}

/// The `Def` expression of a row's default; unresolved defaults are collected.
fn translate_default(
    class: &str,
    row: &Row,
    enums: &BTreeMap<String, EnumInfo>,
    unresolved: &mut Vec<String>,
) -> String {
    // The cell text without backticks and without the "(ctor)" style marker
    let cell = row.default.replace("\\|", "|");
    let cleaned = unquote(strip_marker(&cell)).to_owned();
    // A default is either resolved or reported
    match default_expr(&cleaned, &row.ty, enums) {
        Some(expr) => expr,
        None => {
            unresolved.push(format!("{class}.{} = {}", row.key, row.default));
            "Def::Absent".to_owned()
        }
    }
}

/// Translates one cleaned default; `None` when it needs an entry in the symbol table.
fn default_expr(text: &str, ty: &Ty, enums: &BTreeMap<String, EnumInfo>) -> Option<String> {
    // Opaque values have no default: they are written only when the file has them
    if *ty == Ty::Opaque {
        return Some("Def::Absent".to_owned());
    }
    // Hand-resolved symbolic defaults come first
    if let Some((_, expr)) = SYMBOLS.iter().find(|(name, _)| *name == text) {
        return Some((*expr).to_owned());
    }
    // The `Resources` strings
    if let Some((_, expr)) = RESOURCES.iter().find(|(name, _)| *name == text) {
        // The hand-resolved resource text
        return Some((*expr).to_owned());
    }
    // null, default(T), the current time and gradients have no stored default
    if text == "null"
        || text.starts_with("default(")
        || text == "DateTime.Now"
        || text.starts_with("AddDefaultGradient")
    {
        // Nothing is stored
        return Some("Def::Absent".to_owned());
    }
    // `ColorToHex(Color.FromArgb(a, r, g, b))` is the `#AARRGGBB` text
    if let Some(hex) = color_hex(text) {
        return Some(format!("Def::Str({hex:?})"));
    }
    // Boolean literals
    if text == "true" || text == "false" {
        return Some(format!("Def::Bool({text})"));
    }
    // Numbers become `Int` or `Float` according to the field type
    if let Some(number) = number_literal(text) {
        return number_def(number, ty);
    }
    // String literals keep their text
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') {
        return Some(format!("Def::Str({:?})", unescape(&text[1..text.len() - 1])));
    }
    // The external program's argument is the input placeholder in quotes
    if text.contains("ToPrefixString") {
        return Some("Def::Str(\"\\\"$input\\\"\")".to_owned());
    }
    // An enum member or a flag list
    if let Some(expr) = enum_default(text, ty, enums) {
        return Some(expr);
    }
    constructor_default(text, ty, enums)
}

/// The `#AARRGGBB` text of `ColorToHex(Color.FromArgb(a, r, g, b))`.
fn color_hex(text: &str) -> Option<String> {
    let args = text
        .strip_prefix("ColorToHex(Color.FromArgb(")?
        .strip_suffix("))")?;
    // Four channel numbers in 0..=255
    let channels: Vec<u8> = args
        .split(',')
        .filter_map(|part| part.trim().parse::<u8>().ok())
        .collect();
    // Anything else is not a four-channel colour
    let [a, r, g, b] = channels[..] else {
        // Not a colour
        return None;
    };
    Some(format!("#{a:02X}{r:02X}{g:02X}{b:02X}"))
}

/// Resolves the backslash escapes of a C# string literal body.
fn unescape(body: &str) -> String {
    let mut out = String::new();
    let mut chars = body.chars();
    // `\"` and `\\` are the only escapes the reference uses
    while let Some(ch) = chars.next() {
        // A backslash takes the next character literally
        if ch == '\\' {
            // The escaped character
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// A numeric default for an integer or floating-point field.
fn number_def(number: &str, ty: &Ty) -> Option<String> {
    match ty {
        // Integers must be whole
        Ty::Int => number.parse::<i64>().ok().map(|n| format!("Def::Int({n})")),
        // Floats are written with a fraction so the literal is an `f64`
        Ty::Float => number.parse::<f64>().ok().map(|n| format!("Def::Float({n:?})")),
        // No other type has a numeric default
        Ty::Bool
        | Ty::Str
        | Ty::Opaque
        | Ty::Enum(_)
        | Ty::Flags(_)
        | Ty::Object(_)
        | Ty::List(_)
        | Ty::Dict(_) => None,
    }
}

/// An enum member or a `A | B` flag list.
fn enum_default(text: &str, ty: &Ty, enums: &BTreeMap<String, EnumInfo>) -> Option<String> {
    // Only enum and flags fields have member defaults
    let (Ty::Enum(name) | Ty::Flags(name)) = ty else {
        // Not an enum field
        return None;
    };
    let info = enums.get(name)?;
    let mut members: Vec<&str> = Vec::new();
    // Each `Enum.Member` (or bare member) must exist in the enum
    for part in text.split('|') {
        let member = part.trim().rsplit('.').next().unwrap_or("");
        // An unknown member means the default needs the symbol table
        if !info.members.iter().any(|candidate| candidate == member) {
            // Unresolved
            return None;
        }
        members.push(member);
    }
    // Flags are listed in ascending value order, like `Enum.ToString()`
    members.sort_by_key(|member| {
        info.members
            .iter()
            .position(|candidate| candidate == member)
            .and_then(|index| info.values.get(index).copied())
            .unwrap_or(i64::MAX)
    });
    members.dedup();
    Some(format!("Def::Str({:?})", members.join(", ")))
}

/// `new X()`, `new X() { K = v }`, `new XmlFont("Arial", 10)`, empty collections and enum lists.
fn constructor_default(text: &str, ty: &Ty, enums: &BTreeMap<String, EnumInfo>) -> Option<String> {
    // `new List<T>()` and `new Dictionary<K, V>()` are empty
    if text.starts_with("new List<") && text.ends_with(">()") {
        // An empty list
        return Some("Def::Json(\"[]\")".to_owned());
    }
    // An empty dictionary
    if text.starts_with("new Dictionary<") && text.ends_with(">()") {
        // An empty object
        return Some("Def::Json(\"{}\")".to_owned());
    }
    // `new List<Enum>() { A, B }` is a list of member names
    if let (Ty::List(inner), Some(open)) = (ty, text.find(">() { ")) {
        // Only list initialisers have a body
        if text.starts_with("new List<") && text.ends_with(" }") {
            let body = &text[open + 6..text.len() - 2];
            let items = split_top(body, ',')
                .iter()
                .map(|item| item.trim().rsplit('.').next().unwrap_or("").to_owned())
                .collect::<Vec<_>>();
            // The member names, checked against the enum
            return enum_list_json(&items, inner, enums);
        }
    }
    // `new XmlFont("Arial", 10)`
    if let Some(args) = text
        .strip_prefix("new XmlFont(\"")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let (family, size) = args.split_once("\", ")?;
        // The font family and size as an object with overrides
        return Some(format!(
            "Def::NewWith(\"XmlFont\", &[(\"FontFamily\", Def::Str({family:?})), (\"Size\", Def::Float({:?}))])",
            size.trim().parse::<f64>().ok()?
        ));
    }
    object_default(text, ty)
}

/// A JSON list of enum member names, each checked against the enum.
fn enum_list_json(items: &[String], inner: &Ty, enums: &BTreeMap<String, EnumInfo>) -> Option<String> {
    // Only enum lists can be written
    let (Ty::Enum(name) | Ty::Flags(name)) = inner else {
        // Not an enum list
        return None;
    };
    let info = enums.get(name)?;
    // Every item must be a member of the enum
    if !items
        .iter()
        .all(|item| info.members.iter().any(|member| member == item))
    {
        // A non-member item needs the symbol table
        return None;
    }
    let quoted: Vec<String> = items.iter().map(|item| format!("{item:?}")).collect();
    Some(format!("Def::Json(r#\"[{}]\"#)", quoted.join(",")))
}

/// `new Class()` and `new Class() { Key = value, … }` of a class field.
fn object_default(text: &str, ty: &Ty) -> Option<String> {
    // Only class fields have object defaults
    let Ty::Object(class) = ty else {
        // Not a class field
        return None;
    };
    let rest = text.strip_prefix("new ")?.strip_prefix(class.as_str())?;
    // Plain constructor
    if rest == "()" {
        // The class defaults
        return Some(format!("Def::New({class:?})"));
    }
    // Object initialiser: each `Key = value` replaces a default
    let body = rest.strip_prefix("() { ")?.strip_suffix(" }")?;
    let mut overrides = Vec::new();
    // One override per assignment
    for part in split_top(body, ',') {
        let (key, value) = part.split_once('=')?;
        let value = value.trim();
        // Only literal overrides are supported; anything else needs a symbol
        let expr = if value.starts_with('"') && value.ends_with('"') && value.len() >= 2 {
            format!("Def::Str({:?})", unescape(&value[1..value.len() - 1]))
        } else {
            // A non-literal override needs the symbol table
            return None;
        };
        overrides.push(format!("({:?}, {expr})", key.trim()));
    }
    Some(format!("Def::NewWith({class:?}, &[{}])", overrides.join(", ")))
}

/// Rust keywords a field name must not collide with.
const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if",
    "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "static",
    "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn",
    "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual",
    "yield", "try", "extra",
];

/// `PascalCase`/`camelCase`/`URLValue` to `snake_case` (an acronym stays one word).
fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    // Word breaks go before an upper-case letter that follows a lower-case letter or digit, or that ends an acronym
    for (index, &c) in chars.iter().enumerate() {
        // Anything that is not alphanumeric becomes a separator
        if !c.is_ascii_alphanumeric() {
            out.push('_');
            continue;
        }
        let prev = index.checked_sub(1).and_then(|i| chars.get(i)).copied();
        let next = chars.get(index + 1).copied();
        // The break rule described above
        let breaks = c.is_ascii_uppercase()
            && prev.is_some_and(|p| {
                p.is_ascii_lowercase()
                    || p.is_ascii_digit()
                    || (p.is_ascii_uppercase() && next.is_some_and(|n| n.is_ascii_lowercase()))
            });
        // A break adds one underscore (never two in a row)
        if breaks && !out.ends_with('_') {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    // A leading digit is not an identifier
    if out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        out.insert(0, 'n');
    }
    out
}

/// A unique Rust identifier for `name`, remembering it in `used`.
fn unique_ident(base: String, used: &mut BTreeSet<String>) -> String {
    let mut candidate = base.clone();
    // Keywords and repeats get a trailing underscore
    while KEYWORDS.contains(&candidate.as_str()) || !used.insert(candidate.clone()) {
        candidate.push('_');
    }
    candidate
}

/// An enum member name as a Rust variant (lower-case and digit starts are legal: the module allows them).
fn variant_ident(member: &str, used: &mut BTreeSet<String>) -> String {
    // Replace every non-alphanumeric character so the name is an identifier
    let mut base: String = member
        .chars()
        // Letters and digits stay; every other character becomes an underscore
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    // A leading digit is not an identifier
    if base.chars().next().is_none_or(|c| c.is_ascii_digit()) {
        base.insert(0, 'V');
    }
    let mut candidate = base;
    // Members that differ only by punctuation or `Self` stay distinct
    while candidate == "Self" || !used.insert(candidate.clone()) {
        candidate.push('_');
    }
    candidate
}

/// The Rust type of a field and whether serde may default it when the key is missing.
fn rust_type(ty: &Ty, slot: bool) -> (String, bool) {
    // Map the schema type to its Rust type and whether serde may default it
    let (base, defaultable) = match ty {
        Ty::Bool => ("bool".to_owned(), true),
        Ty::Int => ("i64".to_owned(), true),
        Ty::Float => ("f64".to_owned(), true),
        Ty::Str | Ty::Flags(_) => ("String".to_owned(), true),
        Ty::Opaque => ("Value".to_owned(), true),
        Ty::Enum(name) => (format!("KnownOrRaw<enums::{name}>"), false),
        Ty::Object(name) => (name.clone(), false),
        Ty::List(inner) => (format!("Vec<{}>", rust_type(inner, false).0), true),
        Ty::Dict(inner) => (format!("Map<{}>", rust_type(inner, false).0), true),
    };
    // A nullable key, or one without a default, is a Slot: missing, null or a value (so nothing is lost or added)
    if slot {
        // An optional class may contain itself (a folder in a folder), so it is boxed
        let inner = if matches!(ty, Ty::Object(_)) {
            format!("Box<{base}>")
        } else {
            base
        };
        // A slot always has a default (missing), so the field is defaultable
        return (format!("Slot<{inner}>"), true);
    }
    (base, defaultable)
}

/// The typed structs and enums of every settings class (`libs/config/src/typed_generated.rs`).
fn emit_typed(classes: &[(String, Class)], enums: &BTreeMap<String, EnumInfo>) -> Result<String, String> {
    let mut out = String::from(
        "// @generated by `cargo xtask gen-config` from docs/review/sharex-settings-reference.md and\n\
         // libs/config/data/enums.toml. Do not edit; run `cargo xtask gen-config` after changing either input.\n\
         //! Typed serde structs of every settings class and the plain enums (generated).\n\n\
         #![allow(missing_docs, non_camel_case_types, unused_imports, clippy::all)]\n\n\
         use crate::typed::{Config, Map, Slot};\n\
         use serde::{Deserialize, Serialize};\n\
         use sx_sharex_json::{KnownOrRaw, NamedEnum, Value};\n\n\
         /// The plain enums of the settings (`[Flags]` enums stay names in a `String`).\n\
         pub mod enums {\n    use super::{NamedEnum};\n\n",
    );
    // One Rust enum per plain enum
    for (name, info) in enums.iter().filter(|(_, info)| !info.flags) {
        let mut used = BTreeSet::new();
        let variants: Vec<String> = info.members.iter().map(|m| variant_ident(m, &mut used)).collect();
        let _ = writeln!(
            out,
            "    #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n    pub enum {name} {{"
        );
        // One variant per member
        for variant in &variants {
            let _ = writeln!(out, "        {variant},");
        }
        let _ = writeln!(
            out,
            "    }}\n\n    impl NamedEnum for {name} {{\n        const MEMBERS: &'static [(&'static str, i64, Self)] = &["
        );
        // The member table: JSON name, numeric value, variant
        for ((member, value), variant) in info.members.iter().zip(&info.values).zip(&variants) {
            let _ = writeln!(out, "            ({member:?}, {value}, Self::{variant}),");
        }
        let _ = writeln!(
            out,
            "        ];\n\n        fn name(self) -> &'static str {{\n            match self {{"
        );
        // The reverse lookup
        for (member, variant) in info.members.iter().zip(&variants) {
            let _ = writeln!(out, "                Self::{variant} => {member:?},");
        }
        out.push_str("            }\n        }\n    }\n\n");
    }
    out.push_str("}\n\n");
    let mut checks = String::new();
    // One struct per class, fields in the order the original writes them
    for (name, class) in classes {
        let _ = writeln!(
            out,
            "#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]\npub struct {name} {{"
        );
        let mut used = BTreeSet::new();
        // One field per persisted key
        for row in &class.rows {
            let ident = unique_ident(snake_case(&row.key), &mut used);
            // A key without a default (null or no key) and a nullable key keep all three states
            let slot = row.nullable || translate_default(name, row, enums, &mut Vec::new()) == "Def::Absent";
            let (ty, defaultable) = rust_type(&row.ty, slot);
            // Fields with a schema default may be omitted from the input
            let mut default = if defaultable {
                ", default".to_owned()
            } else {
                String::new()
            };
            // A slot that is missing is not written
            if slot {
                default.push_str(", skip_serializing_if = \"Slot::is_missing\"");
            }
            let _ = writeln!(
                out,
                "    #[serde(rename = {:?}{default})]\n    pub {ident}: {ty},",
                row.key
            );
        }
        let _ = writeln!(
            out,
            "    #[serde(flatten)]\n    pub extra: Map<Value>,\n}}\n\nimpl Config for {name} {{\n    const CLASS: &'static str = {name:?};\n}}\n"
        );
        let _ = writeln!(checks, "        crate::typed::check_defaults::<{name}>(),");
    }
    let _ = write!(
        out,
        "/// For every class: the typed defaults written back equal the schema defaults; the classes that differ.\npub fn defaults_mismatches() -> Vec<&'static str> {{\n    [\n{checks}    ]\n    .into_iter()\n    .flatten()\n    .collect()\n}}\n"
    );
    Ok(out)
}
