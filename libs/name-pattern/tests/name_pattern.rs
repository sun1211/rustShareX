//! Ported from `$TS packages/core/test/formats/name-pattern.test.ts` (same behaviour sentences, same values).

use sx_name_pattern::{
    NameClock, NameError, NameParserContext, NameParserType, NamePlatform, SeededRandom, parse_name_pattern,
};

// 2024-03-09 15:04:05.007, a Saturday
const CLOCK: NameClock = NameClock {
    year: 2024,
    month: 3,
    day: 9,
    hour: 15,
    minute: 4,
    second: 5,
    millisecond: 7,
    day_of_week: 6,
    week_of_year: 10,
    unix_seconds: 1_709_996_645,
};

/// The `$TS` `base` context: type Default, the fixed clock.
fn base<'a>() -> NameParserContext<'a> {
    NameParserContext {
        clock: CLOCK,
        ..NameParserContext::default()
    }
}

/// Parses with a freshly seeded random source (seed 42), like the `$TS` helper `p`.
fn run(pattern: &str, ctx: &NameParserContext) -> Result<String, NameError> {
    let mut random = SeededRandom::new(42);
    parse_name_pattern(pattern, ctx, &mut random).map(|r| r.text)
}

/// Same as [`run`] for contexts that cannot fail.
fn p(pattern: &str, ctx: &NameParserContext) -> String {
    run(pattern, ctx).unwrap_or_else(|e| format!("ERROR {e}"))
}

/// True when every char of `s` is in `alphabet` and there are exactly `len` chars.
fn only(s: &str, alphabet: &str, len: usize) -> bool {
    s.chars().count() == len && s.chars().all(|c| alphabet.contains(c))
}

const DIGITS: &str = "0123456789";
const HEX_LOWER: &str = "0123456789abcdef";
const HEX_UPPER: &str = "0123456789ABCDEF";
const ALNUM: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const BASE56: &str = "23456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz";

// ---- date and time tokens -------------------------------------------------------------------------------------

/// Original: NameParser.Parse
#[test]
fn date_and_time_tokens_replace_with_the_fixed_clock() {
    let cases = [
        ("%y", "2024"),
        ("%yy", "24"),
        ("%mo", "03"),
        ("%mon", "March"),
        ("%mon2", "March"),
        ("%d", "09"),
        ("%h", "15"),
        ("%mi", "04"),
        ("%s", "05"),
        ("%ms", "007"),
        ("%wy", "10"),
        ("%w", "Saturday"),
        ("%w2", "Saturday"),
        ("%pm", "PM"),
        ("%unix", "1709996645"),
        ("%y-%mo", "2024-03"),
        ("%y%mo%d_%h%mi%s", "20240309_150405"),
    ];
    // Each pattern alone must render its documented value
    for (pattern, expected) in cases {
        assert_eq!(p(pattern, &base()), expected, "{pattern}");
    }
}

#[test]
fn uses_the_12_hour_clock_when_pm_is_present() {
    assert_eq!(p("%h%pm", &base()), "03PM");
    // Midnight is 12 AM
    let midnight = NameParserContext {
        clock: NameClock { hour: 0, ..CLOCK },
        ..base()
    };
    assert_eq!(p("%h%pm", &midnight), "12AM");
}

#[test]
fn uses_localized_names_for_mon_and_w() {
    let ctx = NameParserContext {
        local_month_names: Some(vec!["Maerz".to_owned(); 12]),
        ..base()
    };
    assert_eq!(p("%mon %mon2", &ctx), "Maerz March");
}

// ---- window, image and computer tokens ------------------------------------------------------------------------

#[test]
fn replaces_title_and_process_sanitizing_spaces() {
    let ctx = NameParserContext {
        window_title: Some(" My Window ".into()),
        process_name: Some("chrome".into()),
        ..base()
    };
    assert_eq!(p("%t|%pn", &ctx), "My_Window|chrome");
}

#[test]
fn truncates_only_the_title_with_max_title_length() {
    let ctx = NameParserContext {
        window_title: Some("abcdefgh".into()),
        max_title_length: 3,
        ..base()
    };
    assert_eq!(p("%t-x", &ctx), "abc-x");
}

#[test]
fn sanitizes_the_title_for_file_names() {
    let ctx = NameParserContext {
        kind: NameParserType::FileName,
        window_title: Some("a:b/c".into()),
        platform: Some(NamePlatform::Windows),
        ..base()
    };
    assert_eq!(p("%t", &ctx), "abc");
}

#[test]
fn leaves_t_alone_when_no_window_text_is_known() {
    assert_eq!(p("%t", &base()), "%t");
}

#[test]
fn renders_image_size_or_empty() {
    let ctx = NameParserContext {
        image_width: 800,
        image_height: 600,
        ..base()
    };
    assert_eq!(p("%width x %height", &ctx), "800 x 600");
    assert_eq!(p("[%width]", &base()), "[]");
}

#[test]
fn replaces_user_and_machine() {
    let ctx = NameParserContext {
        user_name: Some("bob".into()),
        machine_name: Some("pc".into()),
        user_domain_name: Some("DOM".into()),
        ..base()
    };
    assert_eq!(p("%un@%cn %uln", &ctx), "bob@pc DOM");
}

#[test]
fn replaces_n_only_for_text() {
    let text = NameParserContext {
        kind: NameParserType::Text,
        new_line: Some("\n".into()),
        ..base()
    };
    assert_eq!(p("a%nb", &text), "a\nb");
    assert_eq!(p("a%nb", &base()), "a%nb");
}

// ---- auto increment -------------------------------------------------------------------------------------------

fn inc(pattern: &str, n: i64) -> sx_name_pattern::NameParseResult {
    let ctx = NameParserContext {
        auto_increment_number: n,
        ..base()
    };
    let mut random = SeededRandom::new(42);
    parse_name_pattern(pattern, &ctx, &mut random).unwrap_or_default()
}

#[test]
fn increments_once_per_parse_and_reports_the_counter() {
    let r = inc("%i_%i", 4);
    assert_eq!(r.text, "5_5");
    assert_eq!(r.auto_increment_number, 5);
}

#[test]
fn does_not_increment_without_an_increment_token() {
    assert_eq!(inc("plain", 4).auto_increment_number, 4);
}

#[test]
fn increment_tokens_render_in_every_base() {
    // (pattern, counter after the increment, expected)
    let cases = [
        ("%i{4}", 7, "0007"),
        ("%ix", 255, "ff"),
        ("%iX", 255, "FF"),
        ("%ix{4}", 255, "00ff"),
        ("%ia", 35, "z"),
        ("%iA", 35, "Z"),
        ("%ia{3}", 35, "00z"),
        ("%iAa", 61, "z"),
        ("%iaA", 61, "Z"),
        ("%ib{16,4}", 255, "00ff"),
        ("%iB{2,8}", 5, "00000101"),
    ];
    // The parser increments first, so feed counter - 1
    for (pattern, counter, expected) in cases {
        assert_eq!(inc(pattern, counter - 1).text, expected, "{pattern} at {counter}");
    }
}

#[test]
fn falls_through_to_i_when_the_radix_is_invalid() {
    // Original swallows the exception: "%ib{1,2}" keeps its text, the bare %i inside "%ib" is replaced
    assert_eq!(inc("%ib{1,2}", 0).text, "1b{1,2}");
}

// ---- random tokens --------------------------------------------------------------------------------------------

#[test]
fn is_deterministic_with_a_seed_and_honours_counts() {
    assert_eq!(p("%ra{10}", &base()).chars().count(), 10);
    assert_eq!(p("%ra{10}", &base()), p("%ra{10}", &base()));
    // "app_" + 10 alphanumeric characters
    let ctx = NameParserContext {
        process_name: Some("app".into()),
        ..base()
    };
    let out = p("%pn_%ra{10}", &ctx);
    assert!(
        out.starts_with("app_") && only(&out["app_".len()..], ALNUM, 10),
        "{out}"
    );
}

#[test]
fn produces_the_right_alphabets() {
    assert!(only(&p("%rn{20}", &base()), DIGITS, 20));
    assert!(only(&p("%rx{20}", &base()), HEX_LOWER, 20));
    assert!(only(&p("%rX{20}", &base()), HEX_UPPER, 20));
    // Base 56 has no 0, 1, O, I or l
    assert!(only(&p("%rna{50}", &base()), BASE56, 50));
    // One char of each: alphanumeric, digit, lower hex
    let three: Vec<char> = p("%ra%rn%rx", &base()).chars().collect();
    assert_eq!(three.len(), 3);
    assert!(ALNUM.contains(three[0]) && DIGITS.contains(three[1]) && HEX_LOWER.contains(three[2]));
}

#[test]
fn generates_guids_in_both_cases() {
    // GUIDs have the 8-4-4-4-12 shape in either case
    let shape = |s: &str, alphabet: &str| {
        let parts: Vec<&str> = s.split('-').collect();
        parts.iter().map(|x| x.len()).collect::<Vec<_>>() == [8, 4, 4, 4, 12]
            && s.chars().all(|c| c == '-' || alphabet.contains(c))
    };
    assert!(shape(&p("%guid", &base()), HEX_LOWER));
    assert!(shape(&p("%GUID", &base()), HEX_UPPER));
}

#[test]
fn picks_title_cased_words_and_emoji() {
    // Words are title-cased; emoji come from the generated list
    let adjective = p("%radjective", &base());
    assert!(
        adjective.chars().next().is_some_and(|c| c.is_ascii_uppercase()),
        "{adjective}"
    );
    let animal = p("%ranimal", &base());
    assert!(
        animal.chars().next().is_some_and(|c| c.is_ascii_uppercase()),
        "{animal}"
    );
    assert!(p("%remoji{3}", &base()).chars().count() >= 3);
    assert_ne!(p("%remoji", &base()), "%remoji");
}

#[test]
fn differs_per_occurrence() {
    let out = p("%ra{8}-%ra{8}", &base());
    let parts: Vec<&str> = out.split('-').collect();
    assert_eq!(parts.len(), 2);
    assert_ne!(parts[0], parts[1]);
}

#[test]
fn reads_random_lines_only_when_allowed() {
    // Lines come from the injected reader only when the context allows it
    let reader = |path: &str| Ok(format!("line-of-{path}"));
    let allowed = NameParserContext {
        allow_file_read: true,
        read_random_line: Some(&reader),
        ..base()
    };
    assert_eq!(p("x%rf{words.txt}", &allowed), "xline-of-words.txt");
    let denied = NameParserContext {
        allow_file_read: false,
        read_random_line: Some(&reader),
        ..base()
    };
    assert_eq!(p("x%rf{words.txt}y", &denied), "xy");
}

#[test]
fn surfaces_read_errors_only_in_preview_mode() {
    let reader = |_: &str| Err("File not found".to_owned());
    let preview = NameParserContext {
        allow_file_read: true,
        read_random_line: Some(&reader),
        is_preview_mode: true,
        ..base()
    };
    assert_eq!(p("%rf{a}", &preview), "File not found");
    // Without preview mode the error propagates and fails the task
    let strict = NameParserContext {
        is_preview_mode: false,
        ..preview
    };
    assert_eq!(
        run("%rf{a}", &strict),
        Err(NameError::FileRead("File not found".to_owned()))
    );
}

// ---- type handling and limits ---------------------------------------------------------------------------------

#[test]
fn sanitizes_file_names_and_truncates() {
    let file = NameParserContext {
        kind: NameParserType::FileName,
        platform: Some(NamePlatform::Windows),
        ..base()
    };
    assert_eq!(p("a:b?c", &file), "abc");
    let short = NameParserContext {
        max_name_length: 3,
        ..base()
    };
    assert_eq!(p("abcdef", &short), "abc");
}

#[test]
fn keeps_separators_for_file_paths() {
    let ctx = NameParserContext {
        kind: NameParserType::FilePath,
        platform: Some(NamePlatform::Windows),
        ..base()
    };
    assert_eq!(p("dir:x/%y/f*.png", &ctx), "dirx/2024/f.png");
}

#[test]
fn encodes_urls() {
    let ctx = NameParserContext {
        kind: NameParserType::Url,
        ..base()
    };
    assert_eq!(p("a b/ü", &ctx), "a%20b/%C3%BC");
}

#[test]
fn returns_empty_for_an_empty_pattern() {
    assert_eq!(p("", &base()), "");
}

/// Covers: [F-NAME-02]
#[test]
fn file_path_keeps_the_path_root_rf13() {
    // Scenario: the screenshot-folder override of a workflow, evaluated for each kind of root
    let path = |text: &str, platform| {
        p(
            text,
            &NameParserContext {
                kind: NameParserType::FilePath,
                platform: Some(platform),
                ..base()
            },
        )
    };
    assert_eq!(path("C:\\Shots\\a?b", NamePlatform::Windows), "C:\\Shots\\ab");
    assert_eq!(
        path("\\\\srv\\share\\x*y", NamePlatform::Windows),
        "\\\\srv\\share\\xy"
    );
    assert_eq!(path("/home/u/a|b", NamePlatform::Linux), "/home/u/a|b");
    // A relative path has no root and stays relative
    assert_eq!(path("Shots\\a:b", NamePlatform::Windows), "Shots\\ab");
}

/// Covers: [F-NP-01]
#[test]
fn review_rf14_rf15_file_name_trims_and_url_encodes_only_up_to_the_question_mark() {
    // Scenario: leading/trailing spaces around an invalid char; a space before and after the "?"
    let file = NameParserContext {
        kind: NameParserType::FileName,
        platform: Some(NamePlatform::Windows),
        ..base()
    };
    assert_eq!(p("  a:b  ", &file), "ab");
    let url = NameParserContext {
        kind: NameParserType::Url,
        ..base()
    };
    assert_eq!(p("a b/é?x y", &url), "a%20b/%C3%A9?x y");
    assert_eq!(p("a b", &url), "a%20b");
}
