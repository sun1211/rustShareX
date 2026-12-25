//! K7-03: a catalog that tray mode does not need is added without being parsed, and read like any other once a key is missing
//! (plan v7 card K7-03; row L8 step 2: the Fluent resources were the one start-up heap owner over 1 MB).

// Helpers (not #[test] fns) unwrap and panic on purpose.
#![allow(clippy::unwrap_used, clippy::panic)]

use sx_kernel::i18n::{I18n, I18nError, KERNEL_EN};

/// A translator with the kernel strings, the one catalog every start needs.
fn with_kernel() -> I18n {
    let mut i = I18n::new();
    i.add_resource("en", "kernel", KERNEL_EN).unwrap();
    i
}

/// Covers: [K7-03] a lazy catalog costs nothing until a key misses: adding it parses nothing, and a key of an eager catalog is
/// found without touching it.
#[test]
fn a_lazy_catalog_is_not_parsed_until_a_key_is_missing() {
    let mut i = with_kernel();
    i.add_lazy_resource("en", "tool", "tool-open = Open the tool\n");
    // Added, not parsed
    assert_eq!(i.pending(), 1);
    // A key of the eager catalog is a hit: the lazy one stays as it is
    assert_ne!(i.tr("error.cancelled"), "error.cancelled");
    assert_eq!(i.pending(), 1);
}

/// Covers: [K7-03] the first missing key parses what is pending, and the text is the one an eager catalog gives.
#[test]
fn a_key_of_a_lazy_catalog_reads_like_an_eager_one() {
    let mut lazy = with_kernel();
    lazy.add_lazy_resource(
        "en",
        "tool",
        "tool-open = Open the tool\ntool-count = { $n } files\n",
    );
    let mut eager = with_kernel();
    eager
        .add_resource(
            "en",
            "tool",
            "tool-open = Open the tool\ntool-count = { $n } files\n",
        )
        .unwrap();
    // The lookup that misses the eager catalogs is what parses the lazy one
    assert_eq!(lazy.tr("tool.open"), eager.tr("tool.open"));
    assert_eq!(lazy.tr("tool.open"), "Open the tool");
    assert_eq!(lazy.pending(), 0);
    // Arguments work in a catalog that was parsed late
    let args = [("n", sx_contracts::message::MessageArg::Int(3))];
    assert_eq!(
        lazy.tr_args("tool.count", &args, None),
        eager.tr_args("tool.count", &args, None)
    );
}

/// Covers: [K7-03] a missing key parses the catalog that defines it and no other one: parsed, the catalogs of all windows are 2 MB
/// that stay after the first window has closed (T1e).
#[test]
fn a_missing_key_parses_only_the_catalog_that_defines_it() {
    let mut i = with_kernel();
    i.add_lazy_resource("en", "tool", "tool-open = Open the tool\n");
    i.add_lazy_resource("en", "studio", "studio-open = Open the studio\n");
    assert_eq!(i.tr("tool.open"), "Open the tool");
    // The other window was not opened
    assert_eq!(i.pending(), 1);
    // Its text is there when it is
    assert_eq!(i.tr("studio.open"), "Open the studio");
    assert_eq!(i.pending(), 0);
}

/// Covers: [K7-03] a key that no catalog has still shows its fallback and is reported as missing, and it does not parse the
/// pending catalogs: none of them defines it (tray mode asks for such keys at start and must stay cheap).
#[test]
fn a_key_nobody_has_falls_back_and_leaves_the_pending_catalogs_alone() {
    let mut i = with_kernel();
    i.add_lazy_resource("en", "tool", "tool-open = Open the tool\n");
    assert_eq!(i.tr_or("nobody.has.this", "Default text"), "Default text");
    assert_eq!(i.pending(), 1);
    // The miss is reported as before
    assert_eq!(i.take_missing(), vec!["nobody.has.this".to_owned()]);
}

/// Covers: [K7-03] only an id that a pending catalog defines as a message parses it: another id that starts with the same
/// letters, a term, a comment and a text inside a value do not.
#[test]
fn only_an_id_that_a_pending_catalog_defines_parses_it() {
    let mut i = with_kernel();
    i.add_lazy_resource(
        "en",
        "tool",
        "# tool-open is only named in this comment\n-tool-term = Term\ntool-open-more = More\ntool-text = say tool-open = please\n",
    );
    // `tool-open` is a prefix of a defined id, a comment, a text in a value and a term's neighbour, never a message
    assert_eq!(i.tr_or("tool.open", "Default"), "Default");
    assert_eq!(i.pending(), 1);
    // The id that is defined does parse it
    assert_eq!(i.tr("tool.open.more"), "More");
    assert_eq!(i.pending(), 0);
}

/// Covers: [K7-03] a catalog with a syntax error is reported when it is parsed, as `add_resource` reports it at once; the
/// other catalogs are untouched.
#[test]
fn a_broken_lazy_catalog_is_reported_when_it_is_parsed() {
    let mut i = with_kernel();
    // One catalog that cannot parse, then one that can
    i.add_lazy_resource("en", "broken", "broken-id = { \n");
    i.add_lazy_resource("en", "fine", "fine-id = Fine\n");
    let errors = i.parse_pending();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        matches!(&errors[0], I18nError::Parse { feature, .. } if feature == "broken"),
        "{errors:?}"
    );
    assert_eq!(i.pending(), 0);
    assert_eq!(i.tr("fine.id"), "Fine");
}

/// Covers: [K7-03] an id that a lazy catalog shares with an eager one is a duplicate, found when the lazy one is parsed.
#[test]
fn a_lazy_id_that_an_eager_catalog_has_is_a_duplicate() {
    let mut i = with_kernel();
    i.add_lazy_resource("en", "clash", "error-cancelled = Other text\n");
    let errors = i.parse_pending();
    assert!(
        errors
            .iter()
            .any(|e| matches!(e, I18nError::Duplicate { feature, id, .. } if feature == "clash" && id == "error-cancelled")),
        "{errors:?}"
    );
}

/// Covers: [K7-03] a language whose only catalog is still pending counts as available.
#[test]
fn a_language_with_a_pending_catalog_can_be_selected() {
    let mut i = with_kernel();
    i.add_lazy_resource(
        "de",
        "kernel",
        "error-cancelled = Der Vorgang wurde abgebrochen.\n",
    );
    assert!(i.set_language("de"));
    assert_eq!(i.tr("error.cancelled"), "Der Vorgang wurde abgebrochen.");
}
