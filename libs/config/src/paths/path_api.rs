//! Platform path rules without touching the OS (Windows and POSIX flavours).
//!
//! Ported from: `$TS packages/core/src/features/settings/paths.ts`. Difference: on POSIX only `/` is a root; the `$TS`
//! version also treated a leading backslash as one.
use crate::platform::Platform;

/// Joins, normalizes and splits paths of one platform flavour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathApi {
    windows: bool,
}

impl PathApi {
    /// The path rules of a platform (macOS and Linux share the POSIX ones).
    pub fn new(platform: Platform) -> Self {
        Self {
            windows: platform == Platform::Windows,
        }
    }

    /// The separator of the flavour.
    pub fn sep(&self) -> char {
        // Windows uses a backslash
        if self.windows { '\\' } else { '/' }
    }

    /// The path with Windows slashes unified to backslashes (POSIX paths are unchanged).
    fn unify(&self, path: &str) -> String {
        // Only Windows accepts both separators
        if self.windows {
            path.replace('/', "\\")
        } else {
            path.to_owned()
        }
    }

    /// Splits a unified path into its root and the rest.
    fn split_root<'a>(&self, path: &'a str) -> (&'a str, &'a str) {
        let bytes = path.as_bytes();
        // POSIX: only a leading slash is a root
        if !self.windows {
            return if path.starts_with('/') {
                path.split_at(1)
            } else {
                ("", path)
            };
        }
        // Windows UNC: the double backslash is the root, the server and share are ordinary segments
        if path.starts_with("\\\\") {
            return path.split_at(2);
        }
        // Windows drive: `C:` plus an optional separator
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            let root_len = if bytes.get(2) == Some(&b'\\') { 3 } else { 2 };
            return path.split_at(root_len);
        }
        // A single leading backslash is the current drive's root
        if path.starts_with('\\') {
            return path.split_at(1);
        }
        ("", path)
    }

    /// Whether the path is absolute (a drive without a separator, `C:`, is not).
    pub fn is_absolute(&self, path: &str) -> bool {
        let unified = self.unify(path);
        let (root, _) = self.split_root(&unified);
        root.ends_with(self.sep())
    }

    /// Resolves `.` and `..` and unifies separators; `..` never climbs above a root; an empty result is `.`.
    pub fn normalize(&self, path: &str) -> String {
        let unified = self.unify(path);
        let (root, rest) = self.split_root(&unified);
        let mut segments: Vec<&str> = Vec::new();
        // One segment at a time
        for segment in rest.split(self.sep()) {
            // Dot segments are navigation, anything else is a name
            match segment {
                // Empty and `.` segments vanish
                "" | "." => {}
                // `..` pops a real segment, is dropped at a root and is kept in a relative path
                ".." => {
                    // Pop when there is a real segment to pop
                    if segments.last().is_some_and(|last| *last != "..") {
                        segments.pop();
                    } else if root.is_empty() {
                        segments.push("..");
                    }
                }
                other => segments.push(other),
            }
        }
        let joined = segments.join(&self.sep().to_string());
        // A root alone, a relative path or nothing at all
        match (root.is_empty(), joined.is_empty()) {
            (true, true) => ".".to_owned(),
            (_, true) => root.to_owned(),
            _ => format!("{root}{joined}"),
        }
    }

    /// Joins the parts with the separator and normalizes (empty parts are skipped).
    pub fn join(&self, parts: &[&str]) -> String {
        let non_empty: Vec<&str> = parts.iter().copied().filter(|part| !part.is_empty()).collect();
        // Nothing to join is the current folder
        if non_empty.is_empty() {
            return ".".to_owned();
        }
        self.normalize(&non_empty.join(&self.sep().to_string()))
    }

    /// The folder part of a path (the root for a top-level entry, `.` when there is none).
    pub fn dirname(&self, path: &str) -> String {
        let unified = self.unify(path);
        let (root, rest) = self.split_root(&unified);
        let trimmed = rest.trim_end_matches(self.sep());
        // The parent is everything before the last separator of the rest
        match trimmed.rfind(self.sep()) {
            Some(index) => format!("{root}{}", &trimmed[..index]),
            None if root.is_empty() => ".".to_owned(),
            None => root.to_owned(),
        }
    }

    /// The last segment of a path.
    pub fn basename(&self, path: &str) -> String {
        let unified = self.unify(path);
        let (_, rest) = self.split_root(&unified);
        let trimmed = rest.trim_end_matches(self.sep());
        // Everything after the last separator
        trimmed.rsplit(self.sep()).next().unwrap_or("").to_owned()
    }
}
