//! `ArgumentBuilder` and the user-argument tokenizer.
//!
//! Original: the FFmpeg argument string of `ScreenRecordingOptions.GetFFmpegArgs` (a string there; an array here).
//! Ported from: `$TS packages/core/src/formats/ffmpeg/argument-builder.ts`.

use std::fmt::Display;

/// Collects argv elements. Nothing is ever joined into a string and split again, so a path with spaces stays one
/// element (convention §0.2).
#[derive(Clone, Debug, Default)]
pub struct ArgumentBuilder {
    /// The elements in order.
    parts: Vec<String>,
}

impl ArgumentBuilder {
    /// An empty builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends literal elements.
    pub fn add<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: ToString,
    {
        // Every element is stored as its own string, never concatenated
        self.parts.extend(args.into_iter().map(|a| a.to_string()));
        self
    }

    /// Appends the elements only when `condition` holds.
    pub fn add_if<I, S>(&mut self, condition: bool, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: ToString,
    {
        // A false condition leaves the argv untouched
        if condition {
            self.add(args);
        }
        self
    }

    /// `-flag value` as two elements.
    pub fn add_pair(&mut self, flag: &str, value: impl Display) -> &mut Self {
        self.parts.push(flag.to_owned());
        self.parts.push(value.to_string());
        self
    }

    /// Appends the row of `table` whose key equals `value` (a one-of group); an unknown key adds nothing.
    pub fn add_one_of(&mut self, value: &str, table: &[(&str, &[&str])]) -> &mut Self {
        // The first row with a matching key wins; no match means the option is not applicable
        if let Some((_, args)) = table.iter().find(|(key, _)| *key == value) {
            self.add(args.iter().copied());
        }
        self
    }

    /// A copy of the elements (the builder stays usable).
    pub fn build(&self) -> Vec<String> {
        self.parts.clone()
    }
}

/// Splits a user-provided argument string into elements.
///
/// Rules (documented, Windows style): whitespace separates; "double quotes" group (including spaces) and are
/// dropped; there are no backslash escapes; an unterminated quote runs to the end of the text.
pub fn split_user_args(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    // `started` tells an empty quoted argument ("") from the gap between arguments
    let mut started = false;
    // Walk the characters, tracking whether we are inside quotes
    for ch in text.chars() {
        // A double quote toggles the quoted state; the quote itself is dropped
        if ch == '"' {
            // A quote toggles grouping and is dropped; it also makes the argument exist even if empty
            quoted = !quoted;
            started = true;
        } else if !quoted && ch.is_whitespace() {
            // Whitespace outside quotes ends the current argument
            if started {
                out.push(std::mem::take(&mut current));
            }
            started = false;
        } else {
            current.push(ch);
            started = true;
        }
    }
    // The last argument has no trailing whitespace
    if started {
        out.push(current);
    }
    out
}

/// The `cmd.exe` argv for a `.bat`/`.cmd` program: `/d /s /c "<line>"` with every element double-quoted.
///
/// Inside quotes `& | < > ^ ( )` are literal, but cmd cannot escape a quote, a percent sign, a `!` or a line break, so
/// an element holding one is refused (`None`) instead of risking injection (review RF-19). The caller passes the line
/// verbatim; no shell option is ever used.
pub fn for_cmd(program: &str, argv: &[&str]) -> Option<Vec<String>> {
    // Characters cmd.exe interprets even inside quotes: refuse the whole command
    let refused = |e: &str| {
        e.chars()
            .any(|c| matches!(c, '"' | '%' | '!' | '\r' | '\n' | '\0'))
    };
    let elements: Vec<&str> = std::iter::once(program).chain(argv.iter().copied()).collect();
    // A refused element (shell-looking or option-like per the rule above) cancels the whole command
    if elements.iter().any(|e| refused(e)) {
        // Cancelled: no argv at all
        return None;
    }
    // A trailing run of backslashes would escape the closing quote, so each backslash of it is doubled
    let quote = |e: &str| {
        let trailing = e.len() - e.trim_end_matches('\\').len();
        format!("\"{e}{}\"", "\\".repeat(trailing))
    };
    let line = elements.iter().map(|e| quote(e)).collect::<Vec<_>>().join(" ");
    Some(vec!["/d".into(), "/s".into(), "/c".into(), format!("\"{line}\"")])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [FS-11]
    #[test]
    fn builds_argv_without_splitting() {
        // Ported: args.test.ts "builds argv without splitting"
        let mut b = ArgumentBuilder::new();
        b.add(["-i", "a b.mp4"])
            .add_if(false, ["-x"])
            .add_if(true, ["-y"]);
        b.add_pair("-r", 30).add_one_of("a", &[("a", &["-A"])]);
        assert_eq!(b.build(), ["-i", "a b.mp4", "-y", "-r", "30", "-A"]);
        // An unknown one-of key adds nothing
        b.add_one_of("zzz", &[("a", &["-A"])]);
        assert_eq!(b.build().len(), 6);
    }

    /// Covers: [FS-11]
    #[test]
    fn splits_user_arguments_with_documented_quoting() {
        // Ported: args.test.ts "splits user arguments with documented quoting"
        assert_eq!(
            split_user_args(r#"-vf "scale=640:-1" -metadata title="My Clip""#),
            ["-vf", "scale=640:-1", "-metadata", "title=My Clip"]
        );
        assert!(split_user_args("  ").is_empty());
        assert_eq!(split_user_args(r#"-a "" -b"#), ["-a", "", "-b"]);
        assert_eq!(split_user_args("a b c"), ["a", "b", "c"]);
        assert_eq!(split_user_args("\"unterminated"), ["unterminated"]);
    }

    /// Covers: [FS-11]
    #[test]
    fn oracle_split_user_args_equal() {
        // Oracle: all five cases of fixtures/oracle/ffmpeg/split-user-args.json
        let text = include_str!("../../../fixtures/oracle/ffmpeg/split-user-args.json");
        let cases: serde_json::Value = serde_json::from_str(text).unwrap();
        let cases = cases.as_array().unwrap();
        assert_eq!(cases.len(), 5);
        // Every oracle case must reproduce its argv
        for case in cases {
            let expected: Vec<String> = case["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect();
            assert_eq!(split_user_args(case["text"].as_str().unwrap()), expected);
        }
    }

    /// Covers: [F-ACT-04]
    #[test]
    fn batch_files_run_through_cmd_with_a_safe_command_line() {
        // Ported: args.test.ts "[F-ACT-04] batch files run through cmd.exe with a safe command line (RF-19)"
        assert_eq!(
            for_cmd("C:\\Tools\\a b.bat", &["x&y", "C:\\dir\\"]).unwrap(),
            [
                "/d",
                "/s",
                "/c",
                "\"\"C:\\Tools\\a b.bat\" \"x&y\" \"C:\\dir\\\\\"\""
            ]
        );
        // Quote, percent, bang and line breaks cannot be escaped for cmd, so the command is refused
        for bad in ["a\"b", "%PATH%", "hi!", "a\nb"] {
            assert_eq!(for_cmd("run.cmd", &[bad]), None);
        }
    }
}
