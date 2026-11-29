//! Translation validation and the language table behind `cargo xtask i18n` (card R9-08, F-L10N-02).
//!
//! Original: `Scripts/ValidateTranslations.ps1` + `TranslationEnglishAllowlist.txt`.
//! Ported from: `$TS packages/i18n/src/validate.ts` and `packages/i18n/test/validate.test.ts`.
//! Differences: texts are Fluent (`{ $name }` is read as a placeholder next to the `$TS` styles) and a language
//! may leave keys out (ADR 0012: the English text is the fallback), so `missing` is only reported on request.

use std::collections::{BTreeMap, BTreeSet};

/// The 29 languages of the original: enum name, BCP-47 code, right to left.
pub const LANGUAGES: &[(&str, &str, bool)] = &[
    ("Arabic", "ar", true),
    ("Czech", "cs", false),
    ("Danish", "da", false),
    ("Dutch", "nl", false),
    ("English", "en", false),
    ("French", "fr", false),
    ("German", "de", false),
    ("Hebrew", "he", true),
    ("Hindi", "hi", false),
    ("Hungarian", "hu", false),
    ("Indonesian", "id", false),
    ("Italian", "it", false),
    ("Japanese", "ja", false),
    ("Korean", "ko", false),
    ("MexicanSpanish", "es-MX", false),
    ("Persian", "fa", true),
    ("Polish", "pl", false),
    ("Portuguese", "pt", false),
    ("PortugueseBrazil", "pt-BR", false),
    ("Romanian", "ro", false),
    ("Russian", "ru", false),
    ("SimplifiedChinese", "zh-CN", false),
    ("Spanish", "es", false),
    ("Swedish", "sv", false),
    ("Thai", "th", false),
    ("TraditionalChinese", "zh-TW", false),
    ("Turkish", "tr", false),
    ("Ukrainian", "uk", false),
    ("Vietnamese", "vi", false),
];

/// One approved English-equivalent translation: brands, protocols, acronyms, same-spelling cognates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnglishApproval {
    /// The message key.
    pub key: String,
    /// The English text that was approved; a changed source makes the approval stale.
    pub english: String,
    /// The language codes the approval covers.
    pub languages: Vec<String>,
}

/// What is wrong with a translation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueKind {
    /// The catalog is for a language ShareX does not offer.
    UnknownLanguage,
    /// English has the key, the language does not.
    Missing,
    /// The language has a key English lacks.
    Unexpected,
    /// The text is blank.
    Empty,
    /// The placeholders differ from English.
    Placeholders,
    /// The text still equals English and no approval covers it.
    Untranslated,
    /// An approval nothing needs any more.
    StaleApproval,
}

/// One finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    /// The language code of the catalog.
    pub language: String,
    /// The kind of finding.
    pub kind: IssueKind,
    /// The key, when the finding is about one.
    pub key: Option<String>,
    /// The line shown to the user.
    pub message: String,
}

/// Everything the validation reads.
pub struct Input<'a> {
    /// The English catalog (the source of truth): key to text.
    pub source: &'a BTreeMap<String, String>,
    /// Catalogs by language code.
    pub catalogs: &'a BTreeMap<String, BTreeMap<String, String>>,
    /// The English-equal approvals.
    pub approvals: &'a [EnglishApproval],
    /// The codes a catalog may have; `None` accepts any.
    pub languages: Option<&'a [&'a str]>,
    /// Report keys a catalog lacks (the `$TS` rule); Fluent catalogs fall back to English instead.
    pub report_missing: bool,
}

/// Matches `ident` of the single-brace `{name}` style: `[A-Za-z_][A-Za-z0-9_]*`.
fn is_identifier(text: &[char]) -> bool {
    // A name starts with a letter or an underscore and continues with word characters.
    let Some((first, rest)) = text.split_first() else {
        return false;
    };
    (first.is_ascii_alphabetic() || *first == '_')
        && rest.iter().all(|c| c.is_ascii_alphanumeric() || *c == '_')
}

/// The placeholders of a text, sorted and unique (Original: Get-FormatPlaceholders + Get-CommandPlaceholders):
/// `{{name}}` (the format after a comma is ignored), `$t(key)` nesting, `{0}` / `{0:N2}` / `{name}`, `$command$`
/// and the Fluent `{ $name }`.
pub fn placeholders_of(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = BTreeSet::new();
    let mut i = 0usize;
    // One pass over the characters; each style starts with its own opener.
    while let Some(&c) = chars.get(i) {
        let next = chars.get(i + 1).copied();
        let prev = i.checked_sub(1).and_then(|p| chars.get(p)).copied();
        // Which opener starts here decides the style.
        if c == '{' && next == Some('{') {
            // `{{name}}` or `{{name, format}}`: the name runs to a comma, a space or the closing braces.
            let close = (i + 2..chars.len()).find(|&k| chars.get(k) == Some(&'}'));
            // Both closing braces must be there.
            if let Some(close) = close
                && chars.get(close + 1) == Some(&'}')
            {
                let inner: String = chars.get(i + 2..close).unwrap_or(&[]).iter().collect();
                let name = inner.trim().split([',', ' ', '\t']).next().unwrap_or("");
                // A blank name is not a placeholder.
                if !name.is_empty() {
                    found.insert(format!("{{{{{name}}}}}"));
                }
            }
        } else if c == '{' && prev != Some('{') {
            // Single brace: `{0}`, `{0:N2}`, `{name}` or the Fluent `{ $name }`.
            let close = (i + 1..chars.len()).find(|&k| chars.get(k) == Some(&'}'));
            // An unclosed brace is plain text.
            if let Some(close) = close {
                let inner = chars.get(i + 1..close).unwrap_or(&[]);
                let not_doubled = chars.get(close + 1) != Some(&'}');
                let head: String = inner.iter().collect::<String>().trim().to_owned();
                let indexed = inner.first().is_some_and(char::is_ascii_digit);
                // A Fluent variable: `$name` possibly followed by a selector.
                if let Some(var) = head.strip_prefix('$') {
                    let name: String = var
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                        .collect();
                    // `{ $ }` names nothing.
                    if !name.is_empty() {
                        found.insert(format!("{{${name}}}"));
                    }
                } else if not_doubled && (indexed || is_identifier(inner)) {
                    found.insert(format!("{{{}}}", inner.iter().collect::<String>()));
                }
            }
        } else if c == '$' && next == Some('t') && chars.get(i + 2) == Some(&'(') {
            // `$t(key)` nesting.
            let close = (i + 3..chars.len()).find(|&k| chars.get(k) == Some(&')'));
            // An unclosed `$t(` is plain text.
            if let Some(close) = close {
                let key: String = chars.get(i + 3..close).unwrap_or(&[]).iter().collect();
                found.insert(format!("$t({key})"));
            }
        } else if c == '$' {
            // `$command$`: lower-case letters and underscores between two dollars.
            let word: String = chars
                .get(i + 1..)
                .unwrap_or(&[])
                .iter()
                .take_while(|c| c.is_ascii_lowercase() || **c == '_')
                .collect();
            let end = i + 1 + word.chars().count();
            // Both dollars and at least one letter are required.
            if !word.is_empty() && chars.get(end) == Some(&'$') {
                found.insert(format!("${word}$"));
            }
        }
        i += 1;
    }
    found.into_iter().collect()
}

/// Original: Get-NormalizedTranslationValue: case, punctuation and spaces do not make a translation.
pub fn normalized(text: &str) -> String {
    // Letters and digits only, lower-cased.
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Validates every catalog; an empty list means the translations are fine.
pub fn validate(input: &Input<'_>) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut used: BTreeSet<(String, String)> = BTreeSet::new();
    // Each language on its own, in a stable order (the map is sorted).
    for (language, catalog) in input.catalogs {
        let mut add = |kind: IssueKind, key: Option<&str>, message: String| {
            issues.push(Issue {
                language: language.clone(),
                kind,
                key: key.map(str::to_owned),
                message: format!("{language}: {message}"),
            });
        };
        // 1. A catalog for a language ShareX does not offer.
        if input.languages.is_some_and(|l| !l.contains(&language.as_str())) {
            add(
                IssueKind::UnknownLanguage,
                None,
                "is not a supported language.".to_owned(),
            );
        }
        // 2. English keys the catalog lacks, and the ones it has, compared one by one.
        for (key, english) in input.source {
            // A key the catalog lacks falls back to English.
            let Some(value) = catalog.get(key) else {
                // A missing key shows English in the UI.
                if input.report_missing {
                    add(IssueKind::Missing, Some(key), format!("missing '{key}'."));
                }
                continue;
            };
            // Empty text shows nothing.
            if value.trim().is_empty() {
                add(IssueKind::Empty, Some(key), format!("'{key}' is empty."));
                continue;
            }
            let got = placeholders_of(value);
            let want = placeholders_of(english);
            // The placeholders must match, or the filled-in text loses or invents a value.
            if got != want {
                add(
                    IssueKind::Placeholders,
                    Some(key),
                    format!(
                        "'{key}' has different placeholders ({} instead of {}).",
                        if got.is_empty() {
                            "none".to_owned()
                        } else {
                            got.join(", ")
                        },
                        if want.is_empty() {
                            "none".to_owned()
                        } else {
                            want.join(", ")
                        }
                    ),
                );
            }
            // 3. Text still equal to English needs an approval for this exact English text and this language.
            if !normalized(english).is_empty() && normalized(value) == normalized(english) {
                let approved = input
                    .approvals
                    .iter()
                    .any(|a| a.key == *key && a.english == *english && a.languages.contains(language));
                // No approval: untranslated.
                if approved {
                    used.insert((key.clone(), language.clone()));
                } else {
                    add(
                        IssueKind::Untranslated,
                        Some(key),
                        format!("'{key}' still matches the English source without an approved invariant."),
                    );
                }
            }
        }
        // 4. Keys English does not have are never shown (a renamed or removed key).
        for key in catalog.keys().filter(|k| !input.source.contains_key(*k)) {
            add(IssueKind::Unexpected, Some(key), format!("unexpected '{key}'."));
        }
    }
    // 5. Approvals nothing needs any more: the English changed, the key is gone, or the language now translates it.
    for approval in input.approvals {
        for language in &approval.languages {
            // A language without a catalog is not checked (the catalog may come later).
            if !input.catalogs.contains_key(language)
                || used.contains(&(approval.key.clone(), language.clone()))
            {
                continue;
            }
            issues.push(Issue {
                language: language.clone(),
                kind: IssueKind::StaleApproval,
                key: Some(approval.key.clone()),
                message: format!("{language}: the English approval of '{}' is stale.", approval.key),
            });
        }
    }
    issues
}

/// The report the validation prints: one line per issue, then a count.
pub fn format_issues(issues: &[Issue]) -> String {
    // No issues: the one-line verdict.
    if issues.is_empty() {
        return "Translations are valid.\n".to_owned();
    }
    let lines: Vec<&str> = issues.iter().map(|i| i.message.as_str()).collect();
    format!("{}\n{} translation issue(s).\n", lines.join("\n"), issues.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    fn source() -> BTreeMap<String, String> {
        map(&[
            ("app.title", "ShareX - {{title}}"),
            ("app.upload", "Upload"),
            ("app.ok", "OK"),
            ("app.count", "{0} files in $folder$"),
        ])
    }

    fn approval(key: &str, english: &str, languages: &[&str]) -> EnglishApproval {
        EnglishApproval {
            key: key.to_owned(),
            english: english.to_owned(),
            languages: languages.iter().map(|l| (*l).to_owned()).collect(),
        }
    }

    fn summary(issues: &[Issue]) -> Vec<(IssueKind, Option<String>)> {
        issues.iter().map(|i| (i.kind, i.key.clone())).collect()
    }

    /// Covers: [F-L10N-02]
    #[test]
    fn finds_the_placeholders_of_every_style_ignoring_order_and_formats() {
        // Ported: i18next with a format, nesting, .NET index with a format, .NET name, command; `{{x}}` is not also `{x}`.
        let found = placeholders_of("{{n, number}} $t(a.b) {0:N2} {name} $cmd$ {{n}}");
        assert_eq!(found, ["$cmd$", "$t(a.b)", "{0:N2}", "{name}", "{{n}}"]);
        // Extension: the Fluent forms, with and without a selector.
        assert_eq!(
            placeholders_of("{ $count } files { $n -> }"),
            ["{$count}", "{$n}"]
        );
        // Edge: no placeholders, and braces that are not placeholders.
        assert!(placeholders_of("plain { } {} text").is_empty());
    }

    /// Covers: [F-L10N-02]
    #[test]
    fn accepts_a_complete_translation_with_an_approved_english_equal_text() {
        let de = map(&[
            ("app.title", "{{title}} – ShareX"),
            ("app.upload", "Hochladen"),
            ("app.ok", "ok."),
            ("app.count", "{0} Dateien in $folder$"),
        ]);
        let catalogs = BTreeMap::from([("de".to_owned(), de)]);
        let approvals = [approval("app.ok", "OK", &["de"])];
        let src = source();
        // Ported: "ok." normalizes to the English "OK"; the approval names this English text and German.
        let issues = validate(&Input {
            source: &src,
            catalogs: &catalogs,
            approvals: &approvals,
            languages: Some(&["de"]),
            report_missing: true,
        });
        assert_eq!(issues, []);
        assert_eq!(format_issues(&issues), "Translations are valid.\n");
    }

    /// Covers: [F-L10N-02]
    #[test]
    fn reports_missing_unexpected_empty_placeholder_and_untranslated_keys_and_an_unsupported_language() {
        let xx = map(&[
            ("app.title", "ShareX - {{name}}"),
            ("app.upload", " "),
            ("app.ok", "OK"),
            ("app.old", "Alt"),
        ]);
        let catalogs = BTreeMap::from([("xx".to_owned(), xx)]);
        let src = source();
        let issues = validate(&Input {
            source: &src,
            catalogs: &catalogs,
            approvals: &[],
            languages: Some(&["de"]),
            report_missing: true,
        });
        // Ported: one issue per problem; the Rust catalog is sorted by key, so source order is app.count, ok, title, upload.
        let want = [
            (IssueKind::UnknownLanguage, None),
            (IssueKind::Missing, Some("app.count".to_owned())),
            (IssueKind::Untranslated, Some("app.ok".to_owned())),
            (IssueKind::Placeholders, Some("app.title".to_owned())),
            (IssueKind::Empty, Some("app.upload".to_owned())),
            (IssueKind::Unexpected, Some("app.old".to_owned())),
        ];
        assert_eq!(summary(&issues), want);
        let report = format_issues(&issues);
        assert!(
            report.contains("xx: 'app.title' has different placeholders ({{name}} instead of {{title}}).\n")
        );
        assert!(report.ends_with("6 translation issue(s).\n"));
        // Edge: without `report_missing` the missing key is not reported (the English text is the fallback).
        let lenient = validate(&Input {
            source: &src,
            catalogs: &catalogs,
            approvals: &[],
            languages: Some(&["de"]),
            report_missing: false,
        });
        assert_eq!(lenient.len(), 5);
    }

    /// Covers: [F-L10N-02]
    #[test]
    fn an_approval_goes_stale_when_the_english_changes_or_the_language_translates_the_text() {
        let fr = map(&[
            ("app.title", "ShareX - {{title}}"),
            ("app.upload", "Téléverser"),
            ("app.ok", "D'accord"),
            ("app.count", "{0} fichiers dans $folder$"),
        ]);
        let catalogs = BTreeMap::from([("fr".to_owned(), fr.clone())]);
        // French keeps the brand title; German is approved too but has no catalog yet.
        let approvals = [
            approval("app.title", "ShareX - {{title}}", &["fr", "de"]),
            approval("app.ok", "OK", &["fr"]),
        ];
        let src = source();
        let issues = validate(&Input {
            source: &src,
            catalogs: &catalogs,
            approvals: &approvals,
            languages: None,
            report_missing: true,
        });
        // Ported: the title approval is in use; the OK one is stale because French translates it.
        assert_eq!(
            summary(&issues),
            [(IssueKind::StaleApproval, Some("app.ok".to_owned()))]
        );
        // A changed English text needs a new approval.
        let mut changed_source = src.clone();
        changed_source.insert("app.title".to_owned(), "ShareX: {{title}}".to_owned());
        let mut changed_fr = fr;
        changed_fr.insert("app.title".to_owned(), "ShareX: {{title}}".to_owned());
        let changed_catalogs = BTreeMap::from([("fr".to_owned(), changed_fr)]);
        let changed = validate(&Input {
            source: &changed_source,
            catalogs: &changed_catalogs,
            approvals: &approvals,
            languages: None,
            report_missing: true,
        });
        assert_eq!(
            summary(&changed),
            [
                (IssueKind::Untranslated, Some("app.title".to_owned())),
                (IssueKind::StaleApproval, Some("app.title".to_owned())),
                (IssueKind::StaleApproval, Some("app.ok".to_owned())),
            ]
        );
    }
}
