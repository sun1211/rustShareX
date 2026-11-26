//! Named limits of the reader and the writer (convention §7 "Bounded data").

/// Largest accepted JSON text; a settings file beyond this is refused before it is parsed.
pub const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;

/// Deepest nesting of arrays and objects (Newtonsoft's default `MaxDepth` is 64; one more level of headroom is kept
/// for the `$type` wrappers of effect presets).
pub const MAX_DEPTH: usize = 128;

/// Longest single string (property names included).
pub const MAX_STRING_BYTES: usize = 16 * 1024 * 1024;
