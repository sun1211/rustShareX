//! Fluent probes: plurals, placeholders, isolating marks, fallback to English, live switch, thread-safety.
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use fluent_langneg::{NegotiationStrategy, negotiate_languages};
use unic_langid::LanguageIdentifier;

const LOCALES: &[(&str, &str)] = &[
    ("en", include_str!("../locales/en.ftl")),
    ("fr", include_str!("../locales/fr.ftl")),
    ("ru", include_str!("../locales/ru.ftl")),
    ("ar", include_str!("../locales/ar.ftl")),
    ("pl", include_str!("../locales/pl.ftl")),
];

fn bundle(tag: &str, isolating: bool) -> FluentBundle<FluentResource> {
    let src = LOCALES.iter().find(|(t, _)| *t == tag).unwrap().1;
    let id: LanguageIdentifier = tag.parse().unwrap();
    let mut b = FluentBundle::new_concurrent(vec![id]);
    b.set_use_isolating(isolating);
    b.add_resource(FluentResource::try_new(src.to_string()).unwrap()).unwrap();
    b
}

fn files(b: &FluentBundle<FluentResource>, n: i64) -> String {
    let mut args = FluentArgs::new();
    args.set("count", FluentValue::from(n));
    args.set("folder", "D:\\Shots");
    let mut errs = vec![];
    let msg = b.get_message("files-saved").unwrap();
    let v = b.format_pattern(msg.value().unwrap(), Some(&args), &mut errs).to_string();
    assert!(errs.is_empty(), "{errs:?}");
    v
}

#[test]
fn plurals_per_language() {
    let en = bundle("en", false);
    assert_eq!(files(&en, 1), "1 file saved to D:\\Shots");
    assert_eq!(files(&en, 3), "3 files saved to D:\\Shots");
    let ru = bundle("ru", false);
    // Russian: 1 one, 2-4 few, 5-20 many, 21 one, 22 few, 25 many.
    for (n, word) in [(1, "файл в"), (2, "файла"), (5, "файлов"), (11, "файлов"), (21, "файл в"), (22, "файла"), (25, "файлов")] {
        let s = files(&ru, n);
        println!("ru {n}: {s}");
        assert!(s.contains(word), "{n}: {s}");
    }
    let pl = bundle("pl", false);
    for (n, word) in [(1, "plik w"), (2, "pliki"), (5, "plików"), (12, "plików"), (22, "pliki")] {
        let s = files(&pl, n);
        println!("pl {n}: {s}");
        assert!(s.contains(word), "{n}: {s}");
    }
    let ar = bundle("ar", false);
    // Arabic has all six categories: 0 zero, 1 one, 2 two, 3-10 few, 11-99 many, 100 other.
    for (n, word) in [(0, "لم يُحفظ"), (1, "واحد"), (2, "ملفين"), (3, "ملفات"), (11, "ملفًا"), (100, "ملف في")] {
        let s = files(&ar, n);
        println!("ar {n}: {s}");
        assert!(s.contains(word), "{n}: {s}");
    }
}

#[test]
fn isolating_marks_are_inserted_by_default() {
    // Default Fluent wraps placeholders in U+2068 / U+2069; they must be disabled or stripped for egui.
    let with = files(&bundle("en", true), 3);
    assert!(with.contains('\u{2068}') && with.contains('\u{2069}'));
    let without = files(&bundle("en", false), 3);
    assert!(!without.contains('\u{2068}'));
    println!("isolating adds {} chars", with.chars().count() - without.chars().count());
}

#[test]
fn fallback_to_english_for_missing_key_and_language() {
    // Missing key in fr falls through to the English bundle (chain: fr, en).
    let chain = [bundle("fr", false), bundle("en", false)];
    let found = chain.iter().find_map(|b| b.get_message("only-in-en").map(|_| b)).unwrap();
    assert_eq!(found.locales[0].to_string(), "en");
    // Language negotiation: es-MX is not shipped, so English is chosen via the default.
    let available: Vec<LanguageIdentifier> = LOCALES.iter().map(|(t, _)| t.parse().unwrap()).collect();
    let requested: Vec<LanguageIdentifier> = vec!["es-MX".parse().unwrap()];
    let default: LanguageIdentifier = "en".parse().unwrap();
    let got = negotiate_languages(&requested, &available, Some(&default), NegotiationStrategy::Filtering);
    assert_eq!(got[0].to_string(), "en");
    // Regional request resolves to the shipped base language.
    let got = negotiate_languages(&["fr-CA".parse::<LanguageIdentifier>().unwrap()], &available, Some(&default), NegotiationStrategy::Filtering);
    assert_eq!(got[0].to_string(), "fr");
}

#[test]
fn live_language_switch_without_restart() {
    // Swapping the active bundle changes the next lookup; no restart, no global state.
    let mut active = bundle("en", false);
    let get = |b: &FluentBundle<FluentResource>| {
        let mut args = FluentArgs::new();
        args.set("name", "Ana");
        let mut e = vec![];
        b.format_pattern(b.get_message("welcome").unwrap().value().unwrap(), Some(&args), &mut e).to_string()
    };
    assert_eq!(get(&active), "Welcome, Ana!");
    active = bundle("ar", false);
    assert_eq!(get(&active), "مرحبًا، Ana!");
    active = bundle("fr", false);
    assert_eq!(get(&active), "Bienvenue, Ana !");
}

#[test]
fn concurrent_bundle_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<FluentBundle<FluentResource>>();
    // Used from several threads at once.
    let b = std::sync::Arc::new(bundle("ru", false));
    let hs: Vec<_> = (0..4).map(|i| { let b = b.clone(); std::thread::spawn(move || files(&b, i + 1)) }).collect();
    for h in hs { assert!(!h.join().unwrap().is_empty()); }
}

#[test]
fn bad_resource_reports_errors_and_missing_variable_is_visible() {
    // A broken .ftl must fail loudly in CI, not silently at run time.
    assert!(FluentResource::try_new("key = { $x ->\n".to_string()).is_err());
    // A missing argument is reported as an error and rendered as the variable name.
    let b = bundle("en", false);
    let mut errs = vec![];
    let args = FluentArgs::new();
    let s = b.format_pattern(b.get_message("welcome").unwrap().value().unwrap(), Some(&args), &mut errs).to_string();
    assert!(!errs.is_empty());
    println!("missing arg renders: {s}");
}
