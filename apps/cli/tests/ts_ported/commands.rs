//! The command framework and the small verbs: `hash`, `name`, `qr`, `index`, `metadata`, `config`.
//!
//! Ported from: `$TS` `apps/cli/test/commands.test.ts` (13 cases).

use crate::support::{Cli, EXIT_FAILED, EXIT_NOT_FOUND, EXIT_OK, EXIT_USAGE, current_year, magic};
use serde_json::json;

/// SHA-256 of the text `abc`, upper case as `sharex hash` prints it.
const ABC_SHA256: &str = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD";

/// Covers: [F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:7
/// "prints the command list for help and no command (usage code), and rejects unknown commands"
#[test]
fn prints_the_command_list_for_help_and_no_command_and_rejects_unknown_commands() {
    // Scenario: help, nothing, unknown, per-command help
    let cli = Cli::new();
    // `help` succeeds, shows the usage line and one indented line per command
    let help = cli.run(&["help"]);
    help.ok().stdout_has("Usage: sharex <command>");
    // The commands of the original list that the framework test names
    for name in ["hash", "name", "qr", "index", "metadata", "config"] {
        help.stdout_has(&format!("  {name}"));
    }
    // No command prints the list too, but with the usage code
    cli.run(&[]).exits(EXIT_USAGE);
    // An unknown command is a usage error that names it
    cli.run(&["nope"])
        .exits(EXIT_USAGE)
        .stderr_has("Unknown command: nope");
    // `<command> --help` prints that command's usage and succeeds
    cli.run(&["hash", "--help"])
        .ok()
        .stdout_has("Usage: sharex hash <file>");
}

/// Covers: [F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:24
/// "an unknown flag is a usage error with the command's usage"
#[test]
fn an_unknown_flag_is_a_usage_error_with_the_commands_usage() {
    // Scenario: bad flag
    let cli = Cli::new();
    // Exit code 2 and the usage of `hash`, not the general help
    cli.run(&["hash", "--bogus", "x"])
        .exits(EXIT_USAGE)
        .stderr_has("Usage: sharex hash");
}

/// Covers: [F-T-05][F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:35
/// "prints the SHA-256 by default and the other algorithms on request"
#[test]
fn hash_prints_the_sha256_by_default_and_the_other_algorithms_on_request() {
    // Scenario: "abc" has well-known digests
    let cli = Cli::new();
    cli.write("abc.txt", "abc");
    // SHA-256 is the default
    cli.run(&["hash", "abc.txt"])
        .ok()
        .stdout_is(&format!("{ABC_SHA256}\n"));
    // MD5, SHA-1 and CRC-32 by long and short flag
    cli.run(&["hash", "abc.txt", "--algorithm", "md5"])
        .ok()
        .stdout_is("900150983CD24FB0D6963F7D28E17F72\n");
    cli.run(&["hash", "abc.txt", "-a", "sha1"])
        .ok()
        .stdout_is("A9993E364706816ABA3E25717850C26C9CD0D89D\n");
    cli.run(&["hash", "abc.txt", "-a", "crc32"])
        .ok()
        .stdout_is("352441C2\n");
}

/// Covers: [F-T-05][F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:47
/// "compares against a hash text or another file: match exits 0, difference exits 1; --json carries the verdict"
#[test]
fn hash_compares_against_a_hash_or_a_file_and_the_verdict_sets_the_exit_code() {
    // Scenario: compare variants
    let cli = Cli::new();
    cli.write("a.txt", "abc");
    cli.write("b.txt", "abc");
    cli.write("c.txt", "abd");
    // A matching hash text (lower case is accepted) exits 0 and says so
    cli.run(&[
        "hash",
        "a.txt",
        "--compare",
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    ])
    .ok()
    .stdout_has("The hashes match.");
    // Another file with the same content matches too
    cli.run(&["hash", "a.txt", "--compare", "b.txt"]).ok();
    // A file with other content differs: exit 1 and the verdict text
    cli.run(&["hash", "a.txt", "--compare", "c.txt"])
        .exits(EXIT_FAILED)
        .stdout_has("The hashes are different.");
    // --json carries the file, the algorithm's display name, the hash and the verdict
    let json = cli.run(&["hash", "a.txt", "--json", "-c", "c.txt"]).json();
    assert_eq!(
        json,
        json!({ "file": "a.txt", "algorithm": "SHA-256", "hash": ABC_SHA256, "match": false })
    );
}

/// Covers: [F-T-05][F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:65
/// "a missing file exits 3, a missing argument or algorithm exits 2"
#[test]
fn hash_missing_file_exits_3_and_a_missing_argument_or_algorithm_exits_2() {
    // Scenario: errors
    let cli = Cli::new();
    // A file that does not exist is a missing input
    cli.run(&["hash", "nope.bin"]).exits(EXIT_NOT_FOUND);
    // No file at all is a usage error of `hash`
    cli.run(&["hash"]).usage_error("hash");
    // An unknown algorithm names itself in the usage error
    cli.run(&["hash", "x", "--algorithm", "sha3"])
        .usage_error("hash")
        .stderr_has("Unknown algorithm \"sha3\"");
}

/// Covers: [F-NAME][F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:77
/// "expands date tokens from the clock and image sizes"
#[test]
fn name_expands_date_tokens_from_the_clock_and_image_sizes() {
    // Scenario: literal text stays, tokens change
    let cli = Cli::new();
    let year = current_year();
    // `%y` is the current year
    cli.run(&["name", "shot-%y"])
        .ok()
        .stdout_is(&format!("shot-{year}\n"));
    // `%width` and `%height` come from the flags
    cli.run(&["name", "%width x %height", "--width", "640", "--height", "480"])
        .ok()
        .stdout_is("640 x 480\n");
    // --json carries the pattern and the expanded name
    let json = cli.run(&["name", "a%y", "--json"]).json();
    assert_eq!(json, json!({ "pattern": "a%y", "name": format!("a{year}") }));
}

/// Covers: [F-NAME][F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:87
/// "random tokens differ between runs; a missing pattern or bad type is a usage error"
#[test]
fn name_random_tokens_differ_between_runs_and_bad_arguments_are_usage_errors() {
    // Scenario: %guid, errors
    let cli = Cli::new();
    // Two runs of `%guid` give two different, non-empty names
    let a = cli.run(&["name", "%guid"]);
    let b = cli.run(&["name", "%guid"]);
    a.ok();
    b.ok();
    assert_ne!(a.stdout, b.stdout, "{}", a.describe());
    // No pattern, and a type the parser does not have, are usage errors of `name`
    cli.run(&["name"]).usage_error("name");
    cli.run(&["name", "x", "--type", "weird"]).usage_error("name");
}

/// Covers: [F-T-02][F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:101
/// "encodes to an SVG on standard output or to files, and decodes its own PNG"
#[test]
fn qr_encodes_to_svg_on_stdout_or_to_files_and_decodes_its_own_png() {
    // Scenario: encode to svg/png/jpg/bmp, decode the png
    let cli = Cli::new();
    // Without --output the SVG goes to standard output
    cli.run(&["qr", "encode", "https://getsharex.com"])
        .ok()
        .stdout_has("<svg");
    // Every output extension is written
    for name in ["a.png", "a.jpg", "a.bmp", "a.svg"] {
        cli.run(&[
            "qr",
            "encode",
            "https://getsharex.com",
            "--output",
            name,
            "--size",
            "300",
        ])
        .ok();
    }
    // The PNG starts with the PNG signature, the SVG file is an SVG
    assert_eq!(magic(&cli, "a.png", 4), [0x89, 0x50, 0x4e, 0x47]);
    assert!(String::from_utf8_lossy(&cli.read("a.svg")).contains("<svg"));
    // Decoding the PNG gives the text back, as a line and as JSON
    cli.run(&["qr", "decode", "a.png"])
        .ok()
        .stdout_is("https://getsharex.com\n");
    let json = cli.run(&["qr", "decode", "a.png", "--json"]).json();
    assert_eq!(json, json!({ "codes": ["https://getsharex.com"] }));
}

/// Covers: [F-T-02][F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:116
/// "text can be piped in with -, an image without a code exits 1, empty or oversized content is refused"
#[test]
fn qr_text_can_be_piped_in_and_bad_input_is_refused() {
    // Scenario: stdin, no code, errors
    let cli = Cli::new();
    // `-` reads the text from standard input, and the code decodes back to it
    cli.run_stdin(&["qr", "encode", "-", "--output", "p.png"], b"piped text")
        .ok();
    cli.run(&["qr", "decode", "p.png"]).ok().stdout_is("piped text\n");
    // `-` with nothing piped: `$TS` exits 2 when standard input is a terminal ("Nothing was piped"); a pipe that
    // carries no bytes (here: null input) is empty content, which is refused with exit 1 (qr.ts `checkQrContent`)
    cli.run(&["qr", "encode", "-"])
        .exits(EXIT_FAILED)
        .stderr_has("There is nothing to encode.");
    // Content over the QR limit is refused with exit 1
    let long = "x".repeat(3000);
    cli.run(&["qr", "encode", &long]).exits(EXIT_FAILED);
    // A missing image is a missing input
    cli.run(&["qr", "decode", "missing.png"]).exits(EXIT_NOT_FOUND);
    // A file that is not an image cannot be read: exit 1
    cli.write("text.png", "not an image");
    cli.run(&["qr", "decode", "text.png"]).exits(EXIT_FAILED);
    // No action at all is a usage error of `qr`
    cli.run(&["qr"]).usage_error("qr");
}

/// Writes the tree of the `index` cases: a visible file, a hidden file and a sub folder with a file.
fn index_tree(cli: &Cli) {
    cli.write("tree/a.txt", "a");
    cli.write("tree/.secret", "s");
    cli.write("tree/sub/b.bin", "bb");
}

/// Covers: [F-T-08][F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:133
/// "lists a folder in each format; hidden files stay out unless asked"
#[test]
fn index_lists_a_folder_in_each_format_and_hidden_files_stay_out_unless_asked() {
    // Scenario: small tree
    let cli = Cli::new();
    index_tree(&cli);
    // Text: the files of every level, no hidden file
    let txt = cli.run(&["index", "tree", "--format", "txt"]);
    txt.ok().stdout_has("a.txt").stdout_has("b.bin");
    assert!(!txt.stdout.contains(".secret"), "{}", txt.describe());
    // --hidden brings the hidden file in
    cli.run(&["index", "tree", "-f", "txt", "--hidden"])
        .ok()
        .stdout_has(".secret");
    // JSON is one document that names the files
    let json = cli.run(&["index", "tree", "--format", "json"]);
    json.ok().stdout_has("a.txt");
    assert!(
        json.json().is_object() || json.json().is_array(),
        "{}",
        json.describe()
    );
    // XML starts with its declaration
    cli.run(&["index", "tree", "--format", "xml"])
        .ok()
        .stdout_has("<?xml");
    // --folders-only lists the sub folder and no file
    let folders = cli.run(&["index", "tree", "--format", "txt", "--folders-only"]);
    folders.ok().stdout_has("sub");
    assert!(!folders.stdout.contains("a.txt"), "{}", folders.describe());
    // --depth 1 lists the first level only: its file, not the file one level down
    let shallow = cli.run(&["index", "tree", "--format", "txt", "--depth", "1"]);
    shallow.ok().stdout_has("a.txt");
    assert!(!shallow.stdout.contains("b.bin"), "{}", shallow.describe());
}

/// Covers: [F-T-08][F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:154
/// "writes to a file with --output and reports it; errors exit 2 and 3"
#[test]
fn index_writes_to_a_file_with_output_and_reports_it_and_errors_exit_2_and_3() {
    // Scenario: output file, missing folder, bad format
    let cli = Cli::new();
    cli.write("tree/a.txt", "a");
    // --output writes the listing to the file and --json reports the file and its extension
    let written = cli.run(&["index", "tree", "--output", "index.html", "--json"]);
    written.ok();
    let json = written.json();
    assert_eq!(json["output"], "index.html", "{}", written.describe());
    assert_eq!(json["extension"], "html", "{}", written.describe());
    assert!(String::from_utf8_lossy(&cli.read("index.html")).contains("a.txt"));
    // A folder that does not exist is a missing input
    cli.run(&["index", "missing"]).exits(EXIT_NOT_FOUND);
    // A format the indexer does not have, and no folder, are usage errors of `index`
    cli.run(&["index", "tree", "--format", "pdf"])
        .usage_error("index");
    cli.run(&["index"]).usage_error("index");
}

/// Covers: [F-T-06][F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:171
/// "shows the file rows of any file and strips a PNG's text chunks"
#[test]
fn metadata_shows_the_file_rows_of_any_file_and_refuses_to_strip_a_text_file() {
    // Scenario: a plain file (the $TS body never reaches the PNG chunk step)
    let cli = Cli::new();
    cli.write("note.txt", "hello");
    // `show` prints tab-separated group, tag and value rows
    cli.run(&["metadata", "show", "note.txt"])
        .ok()
        .stdout_has("File\tFile Name\tnote.txt");
    // --json names the file and says it cannot be stripped
    let json = cli.run(&["metadata", "show", "note.txt", "--json"]).json();
    assert_eq!(json["file"], "note.txt");
    assert_eq!(json["canStrip"], false);
    // A format without metadata support fails with the reason
    cli.run(&["metadata", "strip", "note.txt"])
        .exits(EXIT_FAILED)
        .stderr_has("not supported");
    // A missing file is a missing input
    cli.run(&["metadata", "show", "missing.png"])
        .exits(EXIT_NOT_FOUND);
    // No file is a usage error of `metadata`
    cli.run(&["metadata", "strip"]).usage_error("metadata");
}

/// Covers: [F-SET][F-CLI]
/// Ported: $TS apps/cli/test/commands.test.ts:188
/// "prints the personal folder from SHAREX_PERSONAL_FOLDER and says whether it exists"
#[test]
fn config_prints_the_personal_folder_and_says_whether_it_exists() {
    // Scenario: env folder
    let cli = Cli::new();
    let personal = cli.personal().to_string_lossy().into_owned();
    // The text output is the folder alone
    cli.run(&["config", "path"])
        .exits(EXIT_OK)
        .stdout_is(&format!("{personal}\n"));
    // --json adds whether the folder exists: not yet
    let json = cli.run(&["config", "path", "--json"]).json();
    assert_eq!(json, json!({ "personalFolder": personal, "exists": false }));
    // Once the folder is made it exists
    std::fs::create_dir(cli.personal()).expect("the personal folder");
    let after = cli.run(&["config", "path", "--json"]).json();
    assert_eq!(after["exists"], true);
    // Anything but `path` is a usage error of `config`
    cli.run(&["config", "wrong"]).usage_error("config");
}
