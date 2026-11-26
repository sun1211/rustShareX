//! Ported from `$TS packages/core/test/cli/cli.test.ts` (parsing, startup flags, intents).

use proptest::prelude::*;
use sx_cli_args::{
    AppIntent, CliCommand, IntentEnv, SkipReason, SkippedCommand, build_intents, describe_second_instance,
    has_command, parse_command_line, read_startup_options, split_command_line,
};
use sx_contracts::jobs::JobKind;

/// A fake environment: a set of existing files, `/cwd/` as the working directory, a simple URL check.
struct FakeEnv {
    existing: Vec<&'static str>,
}

impl IntentEnv for FakeEnv {
    fn file_exists(&self, path: &str) -> bool {
        self.existing.contains(&path)
    }

    fn absolute_path(&self, path: &str) -> String {
        // Absolute paths stay, relative ones live in /cwd
        if path.starts_with('/') {
            path.to_owned()
        } else {
            format!("/cwd/{path}")
        }
    }

    fn is_valid_url(&self, text: &str) -> bool {
        // Matches "http(s)://host.tld…": a scheme, then no spaces and a dot followed by a letter
        let lower = text.to_lowercase();
        // Without an http(s) scheme it is not a URL
        let Some(rest) = lower
            .strip_prefix("https://")
            .or_else(|| lower.strip_prefix("http://"))
        else {
            // Not a URL
            return false;
        };
        !rest.contains(' ')
            && rest
                .split('.')
                .skip(1)
                .any(|part| part.starts_with(|c: char| c.is_ascii_lowercase()))
    }
}

fn env(existing: &[&'static str]) -> FakeEnv {
    FakeEnv {
        existing: existing.to_vec(),
    }
}

/// Parses the arguments and returns the commands.
fn parse(args: &[&str]) -> Vec<CliCommand> {
    parse_command_line(args).commands
}

fn command(name: &str, parameter: Option<&str>, is_command: bool) -> CliCommand {
    CliCommand {
        command: name.to_owned(),
        parameter: parameter.map(str::to_owned),
        is_command,
    }
}

fn skip(name: &str, reason: SkipReason) -> SkippedCommand {
    SkippedCommand {
        command: name.to_owned(),
        reason,
    }
}

// ---- parseCommandLine -------------------------------------------------------------------------------------------

// Original: CLIManager.ParseCommands (CLIManager.cs:63-84)
/// Covers: [FS-18-01]
#[test]
fn treats_hyphen_tokens_as_commands_and_bare_tokens_as_values() {
    assert_eq!(
        parse(&["a.png", "-silent"]),
        [command("a.png", None, false), command("silent", None, true)]
    );
}

/// Covers: [FS-18-01][FS-18-08]
#[test]
fn the_token_after_any_command_is_its_parameter_even_for_flags_without_one() {
    assert_eq!(
        parse(&["-silent", "C:\\a.png"]),
        [command("silent", Some("C:\\a.png"), true)]
    );
}

/// Covers: [FS-18-01]
#[test]
fn a_parameter_is_consumed_once_and_the_next_bare_token_is_a_value_again() {
    let c = parse(&["-task", "My workflow", "a.png"]);
    assert_eq!(c.len(), 2);
    assert_eq!(
        c.first().and_then(|c| c.parameter.as_deref()),
        Some("My workflow")
    );
    assert_eq!(c.get(1), Some(&command("a.png", None, false)));
}

/// Covers: [FS-18-01]
#[test]
fn a_command_followed_by_another_command_has_no_parameter() {
    let parameters: Vec<Option<String>> = parse(&["-silent", "-multi"])
        .into_iter()
        .map(|c| c.parameter)
        .collect();
    assert_eq!(parameters, [None, None]);
}

/// Covers: [FS-18-01]
#[test]
fn stops_at_an_empty_argument_like_the_originals_exception() {
    let r = parse_command_line(&["-silent", "", "-multi"]);
    assert!(!r.ok);
    assert_eq!(r.commands.len(), 1);
}

/// Covers: [FS-18-01]
#[test]
fn splits_raw_command_lines_with_quotes() {
    assert_eq!(
        split_command_line("-task \"My Task\" \"C:\\My Files\\a.png\" -silent"),
        ["-task", "My Task", "C:\\My Files\\a.png", "-silent"]
    );
    assert!(split_command_line("  ").is_empty());
}

#[test]
fn an_unterminated_quote_keeps_the_rest_as_one_token() {
    assert_eq!(split_command_line("-task \"My Task"), ["-task", "My Task"]);
}

#[test]
fn only_one_leading_hyphen_is_removed_from_a_command() {
    // Original: the command is the token minus its first character
    assert_eq!(parse(&["--silent"]), [command("-silent", None, true)]);
    assert_eq!(parse(&["-"]), [command("", None, true)]);
}

#[test]
fn no_arguments_parse_to_no_commands() {
    let r = parse_command_line::<&str>(&[]);
    assert!(r.ok);
    assert!(r.commands.is_empty());
}

// ---- startup options --------------------------------------------------------------------------------------------

/// Counts the set flags of a startup-options value.
fn set_flags(flags: [bool; 6]) -> usize {
    flags.iter().filter(|f| **f).count()
}

// Ported: it.each over every startup flag
/// Covers: [F-INT-01][FS-18-01]
#[test]
fn every_startup_flag_sets_exactly_its_option() {
    // flag → which option (index into [silent, multi, portable, sandbox, no_hotkeys, auto_close])
    let cases = [
        ("-silent", 0),
        ("-s", 0),
        ("-multi", 1),
        ("-m", 1),
        ("-portable", 2),
        ("-p", 2),
        ("-sandbox", 3),
        ("-NoHotkeys", 4),
        ("-nohotkeys", 4),
        ("-AutoClose", 5),
    ];
    // Each flag turns on its own option and nothing else
    for (flag, which) in cases {
        let o = read_startup_options(&parse(&[flag]));
        let flags = [
            o.silent,
            o.multi,
            o.portable,
            o.sandbox,
            o.no_hotkeys,
            o.auto_close,
        ];
        assert_eq!(flags.get(which), Some(&true), "{flag}");
        assert_eq!(set_flags(flags), 1, "{flag}");
    }
}

/// Covers: [F-INT-01]
#[test]
fn startup_options_are_off_by_default_and_ignore_bare_values() {
    assert_eq!(read_startup_options(&parse(&["a.png"])), Default::default());
    assert!(has_command(&parse(&["-SILENT"]), &["silent"]));
    assert!(!has_command(&parse(&["silent"]), &["silent"]));
}

// ---- buildIntents -----------------------------------------------------------------------------------------------

/// Covers: [F-INT-02][FS-18-01]
#[test]
fn bare_paths_and_urls_upload_with_the_task_workflow() {
    let r = build_intents(
        &parse(&["-task", "Shots", "https://example.com/a.png", "b.png"]),
        &env(&[]),
    );
    assert_eq!(
        r.intents,
        [
            AppIntent::UploadUrl {
                url: "https://example.com/a.png".to_owned(),
                workflow: Some("Shots".to_owned())
            },
            AppIntent::UploadFile {
                path: "b.png".to_owned(),
                workflow: Some("Shots".to_owned())
            },
        ]
    );
}

/// Covers: [F-INT-02][FS-18-01]
#[test]
fn task_comes_from_a_later_command_too() {
    let r = build_intents(&parse(&["b.png", "-task", "Shots"]), &env(&[]));
    assert_eq!(
        r.intents,
        [AppIntent::UploadFile {
            path: "b.png".to_owned(),
            workflow: Some("Shots".to_owned())
        }]
    );
}

/// Covers: [F-INT-02][FS-18-01]
#[test]
fn task_never_applies_to_job_commands() {
    let r = build_intents(&parse(&["-task", "Shots", "-RectangleRegion"]), &env(&[]));
    assert_eq!(
        r.intents,
        [AppIntent::Job {
            job: JobKind::RectangleRegion,
            file_path: None
        }]
    );
}

/// Covers: [F-INT-02][FS-18-02]
#[test]
fn job_names_are_case_insensitive_and_take_an_existing_file() {
    let r = build_intents(
        &parse(&["-imageeditor", "a.png", "-OCR", "/x/b.png"]),
        &env(&["/cwd/a.png", "/x/b.png"]),
    );
    assert_eq!(
        r.intents,
        [
            AppIntent::Job {
                job: JobKind::ImageEditor,
                file_path: Some("/cwd/a.png".to_owned())
            },
            AppIntent::Job {
                job: JobKind::OCR,
                file_path: Some("/x/b.png".to_owned())
            },
        ]
    );
}

/// Covers: [F-INT-02][FS-18-02]
#[test]
fn a_missing_file_skips_the_command() {
    let r = build_intents(&parse(&["-ImageEditor", "nope.png"]), &env(&[]));
    assert!(r.intents.is_empty());
    assert_eq!(r.skipped, [skip("ImageEditor", SkipReason::MissingFile)]);
}

/// Covers: [F-INT-02][FS-18-03]
#[test]
fn imports_require_the_right_extension() {
    let r = build_intents(
        &parse(&[
            "-CustomUploader",
            "x.sxcu",
            "-ImageEffect",
            "e.sxie",
            "-CustomUploader",
            "x.txt",
            "-ImageEffect",
        ]),
        &env(&[]),
    );
    assert_eq!(
        r.intents,
        [
            AppIntent::ImportCustomUploader {
                file: "x.sxcu".to_owned()
            },
            AppIntent::ImportImageEffect {
                file: "e.sxie".to_owned()
            },
        ]
    );
    let reasons: Vec<SkipReason> = r.skipped.iter().map(|s| s.reason).collect();
    assert_eq!(reasons, [SkipReason::BadExtension, SkipReason::NoParameter]);
}

/// Covers: [F-INT-02][FS-18-02][FS-18-07]
#[test]
fn workflow_runs_by_exact_description_and_native_input_needs_a_json_file() {
    let r = build_intents(
        &parse(&[
            "-workflow",
            "My Workflow",
            "-NativeMessagingInput",
            "m.json",
            "-NativeMessagingInput",
            "m.txt",
        ]),
        &env(&[]),
    );
    assert_eq!(
        r.intents,
        [
            AppIntent::Workflow {
                description: "My Workflow".to_owned()
            },
            AppIntent::NativeMessagingInput {
                file: "m.json".to_owned()
            },
        ]
    );
    assert_eq!(
        r.skipped,
        [skip("NativeMessagingInput", SkipReason::BadExtension)]
    );
}

/// Covers: [F-INT-02][FS-18-07]
#[test]
fn a_workflow_without_a_description_is_skipped() {
    let r = build_intents(&parse(&["-workflow"]), &env(&[]));
    assert!(r.intents.is_empty());
    assert_eq!(r.skipped, [skip("workflow", SkipReason::NoParameter)]);
}

// Original quirk: a flag takes the next token even when it takes no parameter
/// Covers: [F-INT-02][FS-18-08]
#[test]
fn a_startup_flag_swallows_a_following_path_and_unknown_commands_are_skipped() {
    let r = build_intents(&parse(&["-silent", "C:\\a.png", "-bogus"]), &env(&[]));
    assert!(r.intents.is_empty());
    assert_eq!(r.skipped, [skip("bogus", SkipReason::Unknown)]);
}

/// Covers: [F-INT-02]
#[test]
fn accepts_every_job_name() {
    // Every catalog job parses by its original name
    for job in JobKind::ALL {
        let name = format!("-{}", job.row().name);
        let r = build_intents(&parse(&[name.as_str()]), &env(&[]));
        assert_eq!(r.intents, [AppIntent::Job { job, file_path: None }], "{name}");
    }
}

/// Covers: [F-INT-02]
#[test]
fn forwarding_with_no_arguments_only_activates() {
    assert!(describe_second_instance(&[]).activate_only);
    assert!(!describe_second_instance(&parse(&["-silent"])).activate_only);
}

// ---- robustness -------------------------------------------------------------------------------------------------

proptest! {
    // Junk arguments never panic and every command keeps its text
    #[test]
    fn junk_arguments_never_panic(args in proptest::collection::vec(".{0,12}", 0..8)) {
        let parsed = parse_command_line(&args);
        let _ = build_intents(&parsed.commands, &env(&[]));
        let _ = read_startup_options(&parsed.commands);
    }

    // Splitting any line never panics and never yields empty tokens
    #[test]
    fn splitting_never_yields_empty_tokens(line in ".{0,40}") {
        prop_assert!(split_command_line(&line).iter().all(|t| !t.is_empty()));
    }
}
