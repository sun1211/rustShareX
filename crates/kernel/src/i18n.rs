//! Translations: Fluent bundles per feature, English fallback, missing-key report and live language switch
//! (architect §15, convention §16).
//!
//! Original: none (new architecture). Ported from: `$TS packages/i18n/src/index.ts` (fallback order, humanized
//! code names, caller-supplied defaults). Keys are the dotted keys of `Message`; Fluent ids cannot contain a dot,
//! so `error.rateLimit` is the id `error-rateLimit` in the `.ftl` files.

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError, RwLock};
use sx_contracts::message::{Message, MessageArg};
use unic_langid::LanguageIdentifier;

/// The language every other one falls back to.
pub const DEFAULT_LANGUAGE: &str = "en";

/// The kernel's own English strings (errors, command labels it needs).
pub const KERNEL_EN: &str = include_str!("../i18n/en.ftl");

/// Key families whose last part is a code name; a missing entry reads as the humanized name.
const HUMANIZED_PREFIXES: &[&str] = &[
    "job.",
    "afterCapture.",
    "afterUpload.",
    "toastAction.",
    "taskMenu.",
    "editor.tool.",
    "editor.fx.item.",
];

/// A catalog could not be added.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum I18nError {
    /// The language code is not a valid BCP 47 tag.
    #[error("invalid language code `{0}`")]
    Language(String),
    /// The `.ftl` text has syntax errors.
    #[error("{feature} ({language}): {count} syntax error(s) in the catalog")]
    Parse {
        /// The feature that owns the catalog.
        feature: String,
        /// The language.
        language: String,
        /// How many entries failed to parse.
        count: usize,
    },
    /// A message id is defined twice in one language (two features, or twice in one file).
    #[error("{feature} ({language}): duplicate message id `{id}`")]
    Duplicate {
        /// The feature whose catalog repeated the id.
        feature: String,
        /// The language.
        language: String,
        /// The Fluent id.
        id: String,
    },
}

/// `ClipboardUploadWithContentViewer` → `Clipboard upload with content viewer`.
pub fn humanize(name: &str) -> String {
    let mut words = String::new();
    let mut previous: Option<char> = None;
    // A space goes between a lower-case letter or digit and an upper-case letter; underscores are spaces.
    for c in name.chars() {
        // An underscore separates words.
        if c == '_' {
            words.push(' ');
        } else {
            // A capital after a lower-case letter or digit starts a new word.
            if c.is_uppercase() && previous.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit()) {
                words.push(' ');
            }
            words.extend(c.to_lowercase());
        }
        previous = Some(c);
    }
    let mut chars = words.chars();
    // Capitalise the first letter only.
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// What a missing key shows: the caller's default, the humanized code name for the families above, else the key.
pub fn fallback_text(key: &str, default: Option<&str>) -> String {
    // A caller-supplied English default wins over the humanized key.
    if let Some(text) = default.filter(|d| !d.is_empty()) {
        return text.to_owned();
    }
    // Other keys stay visible as they are, so a missing string is noticed.
    match HUMANIZED_PREFIXES.iter().find(|p| key.starts_with(**p)) {
        Some(prefix) => humanize(&key[prefix.len()..]),
        None => key.to_owned(),
    }
}

/// The Fluent id of a dotted key.
pub fn id_of(key: &str) -> String {
    key.replace('.', "-")
}

type Bundle = FluentBundle<FluentResource>;

/// A catalog added with [`I18n::add_lazy_resource`] and not parsed yet.
struct Pending {
    language: String,
    feature: String,
    ftl: &'static str,
}

/// Whether the `.ftl` text defines the message `id`. The text is scanned, not parsed: a Fluent message starts at the first column as
/// `id`, spaces, `=`; a comment (`#`), a term (`-`), an indented line and a longer id that starts with the same letters are not it.
fn defines(ftl: &str, id: &str) -> bool {
    // One line at a time: the id, then only spaces, then `=`
    ftl.lines().any(|line| {
        line.strip_prefix(id)
            .is_some_and(|rest| rest.trim_start_matches([' ', '\t']).starts_with('='))
    })
}

/// All catalogs and the current language.
pub struct I18n {
    bundles: RwLock<HashMap<String, Bundle>>,
    /// Catalogs kept as text until a key they define is asked for (row K7-03: parsed Fluent resources are the one
    /// start-up heap owner over 1 MB, and tray mode needs only a few of them).
    pending: Mutex<Vec<Pending>>,
    language: String,
    missing: Mutex<BTreeSet<String>>,
}

/// Parses `ftl` and adds it to the bundle of `language` in `bundles` (what [`I18n::add_resource`] does).
fn insert_resource(
    bundles: &mut HashMap<String, Bundle>,
    language: &str,
    feature: &str,
    ftl: &str,
) -> Result<(), I18nError> {
    let langid: LanguageIdentifier = language
        .parse()
        .map_err(|_| I18nError::Language(language.to_owned()))?;
    let resource = FluentResource::try_new(ftl.to_owned()).map_err(|(_, errors)| I18nError::Parse {
        feature: feature.to_owned(),
        language: language.to_owned(),
        count: errors.len(),
    })?;
    let bundle = bundles.entry(language.to_owned()).or_insert_with(|| {
        let mut b = FluentBundle::new_concurrent(vec![langid]);
        // Isolation marks would show up in tests and in non-bidi UI text.
        b.set_use_isolating(false);
        b
    });
    // The bundle rejects the whole resource when an id already exists; report the first clash.
    bundle.add_resource(resource).map_err(|errors| {
        let id = errors
            .iter()
            // Only an overriding-id error names the clashing id.
            .find_map(|e| match e {
                fluent_bundle::FluentError::Overriding { id, .. } => Some(id.clone()),
                fluent_bundle::FluentError::ParserError(_) | fluent_bundle::FluentError::ResolverError(_) => {
                    None
                }
            })
            .unwrap_or_default();
        I18nError::Duplicate {
            feature: feature.to_owned(),
            language: language.to_owned(),
            id,
        }
    })
}

impl Default for I18n {
    fn default() -> Self {
        Self::new()
    }
}

impl I18n {
    /// No catalogs yet; the language is English.
    pub fn new() -> Self {
        Self {
            bundles: RwLock::default(),
            pending: Mutex::default(),
            language: DEFAULT_LANGUAGE.to_owned(),
            missing: Mutex::default(),
        }
    }

    /// Adds the `.ftl` text of `feature` for `language`. A syntax error or a duplicate id rejects the catalog and
    /// leaves the others as they were.
    pub fn add_resource(&mut self, language: &str, feature: &str, ftl: &str) -> Result<(), I18nError> {
        // `&mut self` means no reader is active, so the lock is not taken
        let bundles = self.bundles.get_mut().unwrap_or_else(PoisonError::into_inner);
        insert_resource(bundles, language, feature, ftl)
    }

    /// Keeps the `.ftl` text of `feature` for `language` without parsing it (row K7-03). The first key it
    /// defines and the parsed catalogs do not have parses it, so a window that needs its strings gets
    /// them with the same text an eager catalog would give; an app that never opens it never pays for the parse.
    pub fn add_lazy_resource(&mut self, language: &str, feature: &str, ftl: &'static str) {
        // Only the text is kept here
        self.pending
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Pending {
                language: language.to_owned(),
                feature: feature.to_owned(),
                ftl,
            });
    }

    /// How many catalogs were added lazily and are not parsed yet.
    pub fn pending(&self) -> usize {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    /// Parses the pending catalogs (of `language` when given) that define the message `id` and says whether there was one. The others
    /// stay text: parsed, a catalog takes 17 times the memory of its text, and it stays when its window has closed.
    ///
    /// A lookup has nobody to return the errors to: a rejected catalog is named in the log, and its keys then fall back like any
    /// missing key.
    fn parse_defining(&self, language: Option<&str>, id: &str) -> bool {
        let defining = self.take_pending(|p| language.is_none_or(|l| p.language == l) && defines(p.ftl, id));
        let found = !defining.is_empty();
        // Each rejected catalog is one log line
        for error in self.parse(defining) {
            tracing::warn!("i18n: a lazy catalog was rejected: {error}");
        }
        found
    }

    /// Parses every pending catalog now and returns what [`I18n::add_resource`] would have returned for each rejected one
    /// (a syntax error, or an id an earlier catalog already has); the other catalogs are added.
    pub fn parse_pending(&self) -> Vec<I18nError> {
        self.parse(self.take_pending(|_| true))
    }

    /// Takes the pending catalogs that `wanted` picks out of the list, in the order they were added.
    fn take_pending(&self, wanted: impl FnMut(&mut Pending) -> bool) -> Vec<Pending> {
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        pending.extract_if(.., wanted).collect()
    }

    /// Parses `catalogs`, which are no longer pending, so a lookup that runs meanwhile does not wait on this one.
    fn parse(&self, catalogs: Vec<Pending>) -> Vec<I18nError> {
        // Nothing to add: no write lock
        if catalogs.is_empty() {
            return Vec::new();
        }
        let mut bundles = self.bundles.write().unwrap_or_else(PoisonError::into_inner);
        let mut errors = Vec::new();
        // One catalog after the other, in the order they were added
        for item in catalogs {
            // A rejected catalog is reported and the rest go on
            if let Err(error) = insert_resource(&mut bundles, &item.language, &item.feature, item.ftl) {
                errors.push(error);
            }
        }
        errors
    }

    /// Switches the language; later lookups use it at once. False when no catalog exists for it (English is
    /// then what shows). A catalog that is still pending counts: the first lookup parses it.
    pub fn set_language(&mut self, language: &str) -> bool {
        language.clone_into(&mut self.language);
        let parsed = self
            .bundles
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(language);
        // A language that only has pending catalogs is available as well
        parsed
            || self
                .pending
                .get_mut()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .any(|p| p.language == language)
    }

    /// The current language code.
    pub fn language(&self) -> &str {
        &self.language
    }

    /// Looks `id` up in `language`'s bundle and formats it.
    fn lookup(&self, language: &str, id: &str, args: &FluentArgs<'_>) -> Option<String> {
        // Readers share the lock; only a late parse of a lazy catalog takes it alone
        let bundles = self.bundles.read().unwrap_or_else(PoisonError::into_inner);
        let bundle = bundles.get(language)?;
        let pattern = bundle.get_message(id)?.value()?;
        let mut errors = Vec::new();
        Some(
            bundle
                .format_pattern(pattern, Some(args), &mut errors)
                .into_owned(),
        )
    }

    /// Translates `key` with named arguments. Order: the current language, English, then the fallback text; a key
    /// found in neither catalog is recorded for the missing-key report.
    pub fn tr_args(&self, key: &str, args: &[(&str, MessageArg)], default: Option<&str>) -> String {
        let mut fluent = FluentArgs::new();
        // Arguments keep their declared names; integers stay numbers so plural rules can use them.
        for (name, value) in args {
            // Text stays text; whole numbers stay numbers for plural rules.
            match value {
                MessageArg::Text(text) => fluent.set(*name, FluentValue::from(text.clone())),
                MessageArg::Int(n) => fluent.set(*name, FluentValue::from(*n)),
            }
        }
        let id = id_of(key);
        let find = || {
            self.lookup(&self.language, &id, &fluent)
                .or_else(|| self.lookup(DEFAULT_LANGUAGE, &id, &fluent))
        };
        let mut found = self.lookup(&self.language, &id, &fluent);
        // A miss in the current language while one of its own pending catalogs defines the id: parse that one and look again before
        // English answers
        if found.is_none() && self.parse_defining(Some(&self.language), &id) {
            found = self.lookup(&self.language, &id, &fluent);
        }
        let mut found = found.or_else(|| self.lookup(DEFAULT_LANGUAGE, &id, &fluent));
        // A miss everywhere while a pending catalog defines the id: parse that one and look again (a window's strings are found the first
        // time it asks); an id nobody defines parses nothing
        if found.is_none() && self.parse_defining(None, &id) {
            found = find();
        }
        // Missing everywhere: remember it and show the fallback.
        found.unwrap_or_else(|| {
            self.missing
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(key.to_owned());
            fallback_text(key, default)
        })
    }

    /// Translates `key` without arguments.
    pub fn tr(&self, key: &str) -> String {
        self.tr_args(key, &[], None)
    }

    /// Translates `key`, showing `default` when no catalog has it.
    pub fn tr_or(&self, key: &str, default: &str) -> String {
        self.tr_args(key, &[], Some(default))
    }

    /// Translates a [`Message`] (error text, notification text).
    pub fn message(&self, message: &Message) -> String {
        let args: Vec<(&str, MessageArg)> = message
            .args
            .iter()
            .map(|(n, v)| (n.as_str(), v.clone()))
            .collect();
        self.tr_args(&message.key, &args, None)
    }

    /// The keys that were looked up and found nowhere, sorted, and forgets them.
    pub fn take_missing(&self) -> Vec<String> {
        let mut missing = self.missing.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *missing).into_iter().collect()
    }
}
