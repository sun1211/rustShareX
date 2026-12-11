//! `sharex image <tool>`: combine, split, resize, convert, watermark, thumbnail, compare and icon on files.
//!
//! Original: the process steps of the image tool windows (`ImageCombinerViewModel`, `ImageSplitterViewModel`,
//! `ImageResizerViewModel`, `ImageConverterViewModel`, `ImageWatermarkViewModel`, `ImageThumbnailerViewModel`,
//! `ImageComparerViewModel`, `IconConverterViewModel`). Ported from: `$TS` `apps/cli/src/commands/image.ts`.
//! The tools are `sx-tools-image` (`run_image_tool`) and the watermark is `sx-beautify`; this file only parses the
//! flags, reads the inputs and writes the results.

use args::{Flags, Opt, Stop};
use serde_json::json;
use std::io::Write;
use sx_beautify::{WatermarkOptions, WatermarkPosition, WatermarkResources, WatermarkType, apply_watermark};
use sx_codecs::{ICON_SIZES, IconBitDepth, PngOptions, decode_image, encode_png};
use sx_platform::fs::FileSystem;
use sx_platform::native::shell::files::NativeFileSystem;
use sx_raster::Typeface;
use sx_tools_image::{
    CombinerAlignment, CombinerOptions, CombinerOrientation, ConverterFormat, ConverterOptions,
    ImageToolOutput, ImageToolRequest, ResizeFormat, ResizeMode, ToolError, ToolFile, is_identical,
    run_image_tool, split_output_paths,
};

/// The usage text of `image` (and of every usage error of it).
const USAGE: &str = "Usage: sharex image <tool> [options] [--json]

  combine <images...> -o <out.png> [--horizontal] [--align start|center|end] [--space N] [--wrap N] [--fill]
  split <image> [--rows N] [--columns N] [--output-dir <dir>]
  resize <image> -o <out> [--width N] [--height N] [--mode fill|fit|stretch] [--format png|jpeg] [--quality N]
  convert <image> -o <out> [--format png|jpeg|webp|gif|bmp] [--quality N] [--lossless]
  watermark <image> -o <out.png> [--text \"...\"|--image <file>] [--position bottom-right|...] [--margin N] [--opacity N] [--rotation N] [--size N]
  thumbnail <image> -o <out.jpg> [--width N] [--height N] [--quality N]
  compare <image1> <image2> [--diff <out.png>]      (exit code 1 when the images differ)
  icon <image> -o <out.ico> [--sizes 16,32,48,256] [--bits 8|32]";

/// The options of `image` (`$TS` `parseFlags(rest, {...})`; `--json` is implicit).
const OPTIONS: &[Opt] = &[
    Opt::text("output", Some('o')),
    Opt::text("output-dir", None),
    Opt::text("width", None),
    Opt::text("height", None),
    Opt::text("mode", None),
    Opt::text("format", Some('f')),
    Opt::text("quality", None),
    Opt::flag("lossless"),
    Opt::flag("horizontal"),
    Opt::text("align", None),
    Opt::text("space", None),
    Opt::text("wrap", None),
    Opt::flag("fill"),
    Opt::text("rows", None),
    Opt::text("columns", None),
    Opt::text("text", None),
    Opt::text("image", None),
    Opt::text("position", None),
    Opt::text("margin", None),
    Opt::text("opacity", None),
    Opt::text("rotation", None),
    Opt::text("size", None),
    Opt::text("diff", None),
    Opt::text("sizes", None),
    Opt::text("bits", None),
];

/// The nine watermark positions as the command line names them.
const POSITION_NAMES: &str = "top-left, top-center, top-right, middle-left, center, middle-right, bottom-left, \
                              bottom-center, bottom-right";

/// What every picture verb shares: the flag parser, the two ways a command stops, the exit codes and the file helpers.
///
/// Ported from: `$TS` `apps/cli/src/cli.ts` (`parseFlags`, `UsageError`, `CommandFailure`, `readInput`).
pub(crate) mod args {
    use serde_json::Value;
    use std::io::{IsTerminal, Read, Write};
    use std::path::{Path, PathBuf};
    use sx_platform::error::PlatformError;
    use sx_platform::fs::FileSystem;

    /// Exit code of a missing input (`$TS` `EXIT.notFound`).
    pub(crate) const EXIT_NOT_FOUND: i32 = 3;

    /// Why a command stopped before it succeeded.
    pub(crate) enum Stop {
        /// The command line is wrong: the message and the usage go to standard error, exit code 2.
        Usage(String),
        /// The command failed or an input is missing: the message goes to standard error, with this exit code.
        Failed(String, i32),
    }

    impl Stop {
        /// A failure the user reads as it is (exit code 1).
        pub(crate) fn failed(message: impl Into<String>) -> Self {
            Stop::Failed(message.into(), crate::EXIT_FAILED)
        }

        /// A missing input (exit code 3).
        pub(crate) fn not_found(message: impl Into<String>) -> Self {
            Stop::Failed(message.into(), EXIT_NOT_FOUND)
        }

        /// A mistake in the command line (exit code 2, with the usage).
        pub(crate) fn usage(message: impl Into<String>) -> Self {
            Stop::Usage(message.into())
        }
    }

    /// One option a command accepts: its long name, an optional one-letter name and whether it takes a value.
    pub(crate) struct Opt {
        /// The name after `--`.
        name: &'static str,
        /// The letter after `-`.
        short: Option<char>,
        /// A value follows (`--output x`), otherwise the option is a switch.
        value: bool,
    }

    impl Opt {
        /// An option with a value.
        pub(crate) const fn text(name: &'static str, short: Option<char>) -> Self {
            Self {
                name,
                short,
                value: true,
            }
        }

        /// A switch.
        pub(crate) const fn flag(name: &'static str) -> Self {
            Self {
                name,
                short: None,
                value: false,
            }
        }
    }

    /// The flags and positional words of one command line.
    pub(crate) struct Flags {
        /// Every option that was given, in order (the last one of a name wins); a switch has no value.
        given: Vec<(&'static str, Option<String>)>,
        /// The words that are not options.
        pub(crate) positionals: Vec<String>,
        /// `--json` was given (every command accepts it).
        pub(crate) json: bool,
    }

    /// True for a word that looks like an option (`-x`, `--name`), which a value must not be (Node's `parseArgs`).
    fn option_like(word: &str) -> bool {
        // A lone `-` is the standard input marker, a plain word
        word.len() > 1 && word.starts_with('-')
    }

    impl Flags {
        /// Parses `args` against `spec` like Node's strict `parseArgs`: an unknown option, a missing value or a value
        /// given to a switch is a usage error.
        pub(crate) fn parse(args: &[String], spec: &[Opt]) -> Result<Self, Stop> {
            let mut flags = Self {
                given: Vec::new(),
                positionals: Vec::new(),
                json: false,
            };
            let mut words = args.iter();
            let mut only_words = false;
            // One pass over the words; a value is taken from the following word
            while let Some(word) = words.next() {
                // After `--` everything is a positional word; `--` itself is not
                if only_words {
                    flags.positionals.push(word.clone());
                    continue;
                }
                // `--` ends the options
                if word == "--" {
                    only_words = true;
                    continue;
                }
                // `--name` or `--name=value`
                if let Some(long) = word.strip_prefix("--") {
                    // The part after `=` is the attached value
                    let (name, inline) = match long.split_once('=') {
                        Some((name, value)) => (name, Some(value.to_owned())),
                        None => (long, None),
                    };
                    // `--json` is accepted by every command
                    if name == "json" && inline.is_none() {
                        flags.json = true;
                        continue;
                    }
                    // An option the command does not have is a mistake in the command line
                    let opt = spec
                        .iter()
                        .find(|o| o.name == name)
                        .ok_or_else(|| Stop::usage(format!("Unknown option: --{name}.")))?;
                    flags.take(opt, inline, &mut words, &format!("--{name}"))?;
                    continue;
                }
                // `-x` or `-xvalue`; a lone `-` is a positional word (standard input)
                if option_like(word) {
                    let mut letters = word.chars().skip(1);
                    let letter = letters.next();
                    let rest: String = letters.collect();
                    // An unknown letter is a mistake in the command line
                    let opt = spec
                        .iter()
                        .find(|o| o.short.is_some() && o.short == letter)
                        .ok_or_else(|| Stop::usage(format!("Unknown option: {word}.")))?;
                    // The letters after the first are the value of an option that takes one
                    let inline = (!rest.is_empty()).then_some(rest);
                    flags.take(opt, inline, &mut words, word)?;
                    continue;
                }
                flags.positionals.push(word.clone());
            }
            Ok(flags)
        }

        /// Records one option, taking its value from `inline` or from the next word.
        fn take<'a>(
            &mut self,
            opt: &Opt,
            inline: Option<String>,
            words: &mut impl Iterator<Item = &'a String>,
            shown: &str,
        ) -> Result<(), Stop> {
            // A switch takes no value
            if !opt.value {
                // `--lossless=yes` is a mistake
                if inline.is_some() {
                    return Err(Stop::usage(format!("{shown} does not take a value.")));
                }
                self.given.push((opt.name, None));
                return Ok(()); // Nothing follows a switch
            }
            // The value is attached (`--output=x`) or the next word, which must not be an option
            let value = match inline {
                Some(value) => Some(value),
                None => words.next().filter(|w| !option_like(w)).cloned(),
            };
            // No value left
            let Some(value) = value else {
                return Err(Stop::usage(format!("{shown} needs a value.")));
            };
            self.given.push((opt.name, Some(value)));
            Ok(())
        }

        /// The value of a text option (the last one given).
        pub(crate) fn text(&self, name: &str) -> Option<&str> {
            self.given
                .iter()
                .rev()
                .find(|(given, _)| *given == name)
                .and_then(|(_, value)| value.as_deref())
        }

        /// Whether a switch was given.
        pub(crate) fn on(&self, name: &str) -> bool {
            self.given.iter().any(|(given, _)| *given == name)
        }

        /// A numeric option (`$TS` `numberFlag`): the fallback when absent, a usage error when it is no number.
        pub(crate) fn number(&self, name: &str, fallback: f64) -> Result<f64, Stop> {
            // Not given keeps the default
            let Some(raw) = self.text(name) else {
                return Ok(fallback);
            };
            // JavaScript's `Number("")` is 0; any other text must parse and be finite
            let value = if raw.trim().is_empty() {
                Some(0.0)
            } else {
                raw.trim().parse::<f64>().ok()
            };
            // Infinity and NaN are no numbers either
            match value {
                Some(number) if number.is_finite() => Ok(number),
                Some(_) | None => Err(Stop::usage(format!("--{name} needs a number."))),
            }
        }
    }

    /// Runs one verb: `--help` or `-h` anywhere prints the usage; a stop is printed as the framework prints it.
    ///
    /// Ported from: `$TS` `apps/cli/src/cli.ts` `runCli` (help, `UsageError` → usage and 2, `CommandFailure` → its code).
    pub(crate) fn drive(
        args: &[String],
        usage: &str,
        out: &mut dyn Write,
        err: &mut dyn Write,
        body: impl FnOnce(&mut dyn Write, &mut dyn Write) -> Result<i32, Stop>,
    ) -> i32 {
        // Help succeeds and shows the usage
        if args.iter().any(|a| a == "--help" || a == "-h") {
            // A closed pipe is not a failure of the command
            let _ = writeln!(out, "{usage}");
            return crate::EXIT_OK; // Help is a success
        }
        // The body's outcome decides the exit code
        match body(&mut *out, &mut *err) {
            Ok(code) => code,
            // A mistake in the command line: the message, a blank line, the usage
            Err(Stop::Usage(message)) => {
                let _ = write!(err, "{message}\n\n{usage}\n");
                crate::EXIT_USAGE
            }
            // A failure: the message and its own exit code
            Err(Stop::Failed(message, code)) => {
                let _ = writeln!(err, "{message}");
                code
            }
        }
    }

    /// Prints a JSON document, indented, with a trailing newline (`$TS` `printJson`).
    pub(crate) fn print_json(out: &mut dyn Write, value: &Value) {
        // A closed pipe is not a failure of the command
        let _ = writeln!(out, "{}", serde_json::to_string_pretty(value).unwrap_or_default());
    }

    /// The absolute path of an argument, relative to the working directory (`$TS` `context.resolve`).
    pub(crate) fn resolve(path: &str) -> PathBuf {
        let given = Path::new(path);
        // An absolute path stays; a relative one starts at the working directory
        match std::env::current_dir() {
            Ok(cwd) if !given.is_absolute() => cwd.join(given),
            Ok(_) | Err(_) => given.to_path_buf(),
        }
    }

    /// Whether something exists at the path.
    pub(crate) fn exists(fs: &dyn FileSystem, path: &Path) -> bool {
        fs.stat(path).is_ok()
    }

    /// Reads an input: a path, or `-` for what is piped to standard input (`$TS` `readInput`).
    pub(crate) fn read_input(fs: &dyn FileSystem, argument: &str) -> Result<Vec<u8>, Stop> {
        // `-` means the piped bytes
        if argument == "-" {
            let mut stdin = std::io::stdin();
            // A terminal has nothing piped to it
            if stdin.is_terminal() {
                return Err(Stop::Failed(
                    "Nothing was piped to standard input.".to_owned(),
                    crate::EXIT_USAGE,
                ));
            }
            let mut bytes = Vec::new();
            // Why not a platform trait: the run function carries no input stream, and standard input is the process's own
            stdin
                .read_to_end(&mut bytes)
                .map_err(|e| Stop::failed(format!("Standard input could not be read: {e}")))?;
            return Ok(bytes); // The piped bytes are the input
        }
        let path = resolve(argument);
        // A missing file is exit code 3, any other failure exit code 1
        match fs.read(&path) {
            Ok(bytes) => Ok(bytes),
            Err(PlatformError::NotFound(_)) => Err(Stop::not_found(format!("File not found: {argument}"))),
            Err(other) => Err(Stop::failed(format!("{argument}: {other}"))),
        }
    }

    /// Writes a result file (missing folders are made).
    pub(crate) fn write_output(fs: &dyn FileSystem, path: &Path, bytes: &[u8]) -> Result<(), Stop> {
        fs.write_atomic(path, bytes, false)
            .map_err(|e| Stop::failed(format!("{}: {e}", path.display())))
    }
}

/// Runs `sharex image ...` and returns the exit code.
pub(crate) fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    args::drive(args, USAGE, out, err, |out, _err| image(args, out))
}

/// The command: one tool per name, each on the inputs named after it.
fn image(args: &[String], out: &mut dyn Write) -> Result<i32, Stop> {
    let fs = NativeFileSystem;
    // The first word names the tool, the rest are options and inputs
    let (tool, rest) = match args.split_first() {
        Some((tool, rest)) => (Some(tool.as_str()), rest),
        None => (None, args),
    };
    let flags = Flags::parse(rest, OPTIONS)?;
    // The tool name and at least one input are required
    let Some(tool) = tool.filter(|_| !flags.positionals.is_empty()) else {
        return Err(Stop::usage("Name a tool and give it at least one image."));
    };
    // One branch per tool
    match tool {
        "combine" => combine(&fs, &flags, out),
        "split" => split(&fs, &flags, out),
        "resize" => resize(&fs, &flags, out),
        "convert" => convert(&fs, &flags, out),
        "watermark" => watermark(&fs, &flags, out),
        "thumbnail" => thumbnail(&fs, &flags, out),
        "compare" => compare(&fs, &flags, out),
        "icon" => icon(&fs, &flags, out),
        other => Err(Stop::usage(format!("Unknown image tool \"{other}\"."))),
    }
}

/// The failure of a picture that cannot be read, naming its position counted from 1 (`$TS` `ImageToolInputError`).
fn unreadable(index: usize) -> Stop {
    Stop::failed(format!("Unable to load image {}", index.saturating_add(1)))
}

/// A tool error as the command reports it.
fn tool_stop(error: ToolError) -> Stop {
    // The picture that cannot be read names itself
    if let ToolError::Input { index } = &error {
        return unreadable(*index);
    }
    Stop::failed(error.to_string())
}

/// A number option as a whole number of pixels (the tools take integers).
fn whole(value: f64) -> i64 {
    // Truncation toward zero, like the integer sizes of the original
    value.trunc() as i64
}

/// The `--output` path, which the tools that write one file need.
fn needs_output(flags: &Flags) -> Result<&str, Stop> {
    // These tools write one file, so they need to know where
    flags
        .text("output")
        .ok_or_else(|| Stop::usage("--output is required."))
}

/// Every positional input, read in order (`-` is standard input).
fn read_all(fs: &dyn FileSystem, flags: &Flags) -> Result<Vec<Vec<u8>>, Stop> {
    flags
        .positionals
        .iter()
        .map(|input| args::read_input(fs, input))
        .collect()
}

/// Runs one tool over the encoded inputs.
fn run_tool(request: &ImageToolRequest, inputs: &[Vec<u8>]) -> Result<ImageToolOutput, Stop> {
    let refs: Vec<&[u8]> = inputs.iter().map(Vec::as_slice).collect();
    run_image_tool(request, &refs).map_err(tool_stop)
}

/// The first file a tool produced.
fn first_file(output: &ImageToolOutput) -> Result<&ToolFile, Stop> {
    output
        .files
        .first()
        .ok_or_else(|| Stop::failed("The tool produced no file."))
}

/// Writes the first file of a one-file tool to `--output` and reports it with `extra` members.
fn save_first(
    fs: &dyn FileSystem,
    flags: &Flags,
    out: &mut dyn Write,
    output: &ImageToolOutput,
    extra: serde_json::Value,
) -> Result<i32, Stop> {
    let target = needs_output(flags)?;
    args::write_output(fs, &args::resolve(target), &first_file(output)?.bytes)?;
    // The result object names the output, plus what the tool adds
    let mut value = json!({ "output": target });
    // Merge the tool's own members into the result object
    if let (Some(base), Some(more)) = (value.as_object_mut(), extra.as_object()) {
        base.extend(more.clone());
    }
    report(out, flags, &value)
}

/// What a tool prints: the result object under `--json`, else the file or the number of files saved.
fn report(out: &mut dyn Write, flags: &Flags, value: &serde_json::Value) -> Result<i32, Stop> {
    // JSON prints the result object
    if flags.json {
        args::print_json(out, value);
    } else {
        // Text names what was written
        let line = match value.get("output").and_then(serde_json::Value::as_str) {
            Some(output) => format!("Saved {output}"),
            None => format!(
                "Saved {} files",
                value
                    .get("files")
                    .and_then(serde_json::Value::as_array)
                    .map_or(0, Vec::len)
            ),
        };
        // A closed pipe is not a failure of the command
        let _ = writeln!(out, "{line}");
    }
    Ok(crate::EXIT_OK)
}

/// `combine`: the inputs joined into one PNG.
fn combine(fs: &dyn FileSystem, flags: &Flags, out: &mut dyn Write) -> Result<i32, Stop> {
    // Only start, center and end align
    let alignment = match flags.text("align").unwrap_or("start") {
        "start" => CombinerAlignment::LeftOrTop,
        "center" => CombinerAlignment::Center,
        "end" => CombinerAlignment::RightOrBottom,
        // Anything else is a mistake in the command line
        _ => return Err(Stop::usage("--align must be start, center or end.")),
    };
    let options = CombinerOptions {
        // A row with --horizontal, else a column
        orientation: if flags.on("horizontal") {
            CombinerOrientation::Horizontal
        } else {
            CombinerOrientation::Vertical
        },
        alignment,
        space: whole(flags.number("space", 0.0)?),
        wrap_after: whole(flags.number("wrap", 0.0)?),
        // The command line fills the background only when asked (the window defaults to filling)
        auto_fill_background: flags.on("fill"),
    };
    let output = run_tool(&ImageToolRequest::Combine(options), &read_all(fs, flags)?)?;
    // Fewer than two pictures combine into nothing
    if output.files.is_empty() {
        return Err(Stop::usage("Combining needs at least two images."));
    }
    save_first(
        fs,
        flags,
        out,
        &output,
        json!({ "images": flags.positionals.len() }),
    )
}

/// `split`: numbered PNG tiles beside the image, or in `--output-dir`.
fn split(fs: &dyn FileSystem, flags: &Flags, out: &mut dyn Write) -> Result<i32, Stop> {
    let request = ImageToolRequest::Split {
        rows: whole(flags.number("rows", 2.0)?),
        columns: whole(flags.number("columns", 2.0)?),
    };
    let output = run_tool(&request, &read_all(fs, flags)?)?;
    let source = args::resolve(flags.positionals.first().map_or("", String::as_str));
    // The tiles go to --output-dir, else beside the image
    let directory = match flags.text("output-dir") {
        Some(dir) => args::resolve(dir),
        None => source
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default(),
    };
    // Tiles are named `<stem><n>.png`, numbered from 1 in reading order
    let paths = split_output_paths(
        &source.to_string_lossy(),
        &directory.to_string_lossy(),
        output.files.len(),
    );
    // One file per tile
    for (path, file) in paths.iter().zip(&output.files) {
        args::write_output(fs, std::path::Path::new(path), &file.bytes)?;
    }
    report(out, flags, &json!({ "files": paths }))
}

/// `resize`: the first picture at the asked size, as PNG or JPEG.
fn resize(fs: &dyn FileSystem, flags: &Flags, out: &mut dyn Write) -> Result<i32, Stop> {
    // Only fill, fit and stretch exist (the window's default is fit)
    let mode = match flags.text("mode").unwrap_or("fit").to_lowercase().as_str() {
        "fill" => ResizeMode::Fill,
        "fit" => ResizeMode::Fit,
        "stretch" => ResizeMode::Stretch,
        // Anything else is a mistake in the command line
        _ => return Err(Stop::usage("--mode must be fill, fit or stretch.")),
    };
    // jpeg and jpg ask for a JPEG; any other format name is a PNG
    let format = match flags.text("format").unwrap_or("png").to_lowercase().as_str() {
        "jpeg" | "jpg" => ResizeFormat::Jpeg,
        _ => ResizeFormat::Png,
    };
    let request = ImageToolRequest::Resize {
        width: whole(flags.number("width", 1920.0)?),
        height: whole(flags.number("height", 1080.0)?),
        mode,
        format,
        jpeg_quality: whole(flags.number("quality", 90.0)?),
        // A JPEG is flattened on white
        background: [255, 255, 255, 255],
    };
    let output = run_tool(&request, &read_all(fs, flags)?)?;
    save_first(fs, flags, out, &output, json!({}))
}

/// `convert`: the first picture in another format.
fn convert(fs: &dyn FileSystem, flags: &Flags, out: &mut dyn Write) -> Result<i32, Stop> {
    let name = flags.text("format").unwrap_or("png").to_lowercase();
    // Only the five converter formats exist; jpg is jpeg
    let format = match name.as_str() {
        "png" => ConverterFormat::Png,
        "jpeg" | "jpg" => ConverterFormat::Jpeg,
        "webp" => ConverterFormat::Webp,
        "gif" => ConverterFormat::Gif,
        "bmp" => ConverterFormat::Bmp,
        // Anything else is a mistake in the command line
        _ => {
            // The message lists the formats there are
            return Err(Stop::usage("--format must be one of png, jpeg, webp, gif, bmp."));
        }
    };
    let options = ConverterOptions {
        format,
        quality: whole(flags.number("quality", 90.0)?)
            .max(0)
            .try_into()
            .unwrap_or(100),
        webp_lossless: flags.on("lossless"),
        ..ConverterOptions::default()
    };
    let output = run_tool(&ImageToolRequest::Convert(options), &read_all(fs, flags)?)?;
    // The report names the format in the spelling the command line accepts (`jpg` is `jpeg`)
    let shown = if name == "jpg" { "jpeg" } else { name.as_str() };
    save_first(fs, flags, out, &output, json!({ "format": shown }))
}

/// A watermark position by its command-line name.
fn position_of(name: &str) -> Option<WatermarkPosition> {
    // One name per position
    match name {
        "top-left" => Some(WatermarkPosition::TopLeft),
        "top-center" => Some(WatermarkPosition::TopCenter),
        "top-right" => Some(WatermarkPosition::TopRight),
        "middle-left" => Some(WatermarkPosition::MiddleLeft),
        "center" => Some(WatermarkPosition::Center),
        "middle-right" => Some(WatermarkPosition::MiddleRight),
        "bottom-left" => Some(WatermarkPosition::BottomLeft),
        "bottom-center" => Some(WatermarkPosition::BottomCenter),
        "bottom-right" => Some(WatermarkPosition::BottomRight),
        _ => None,
    }
}

/// `watermark`: a text or an image drawn on the first picture, saved as PNG.
fn watermark(fs: &dyn FileSystem, flags: &Flags, out: &mut dyn Write) -> Result<i32, Stop> {
    let mark_file = flags.text("image");
    // Only the nine positions exist
    let position = position_of(flags.text("position").unwrap_or("bottom-right"))
        .ok_or_else(|| Stop::usage(format!("--position must be one of {POSITION_NAMES}.")))?;
    let options = WatermarkOptions {
        // A picture was named: an image watermark, else the text
        kind: if mark_file.is_some() {
            WatermarkType::Image
        } else {
            WatermarkType::Text
        },
        text: flags.text("text").unwrap_or("Watermark").to_owned(),
        position,
        margin: flags.number("margin", 10.0)?,
        opacity: flags.number("opacity", 50.0)?,
        rotation: flags.number("rotation", 0.0)?,
        text_size: flags.number("size", 32.0)?,
        ..WatermarkOptions::default()
    };
    // The watermark picture is read before the inputs, so a missing one is reported first (`$TS` order)
    let mark_bytes = mark_file.map(|path| args::read_input(fs, path)).transpose()?;
    let inputs = read_all(fs, flags)?;
    // Every input must be a picture, the first is the one that gets the watermark
    let mut pictures = Vec::with_capacity(inputs.len());
    // Decode in order so the first bad input is the one reported
    for (index, bytes) in inputs.iter().enumerate() {
        pictures.push(decode_image(bytes, true).map_err(|_| unreadable(index))?);
    }
    let base = pictures
        .first()
        .ok_or_else(|| Stop::failed("The tool produced no file."))?;
    // A watermark picture that cannot be read draws nothing, like the original's undefined picture
    let mark = mark_bytes.and_then(|bytes| decode_image(&bytes, true).ok());
    let typeface = Typeface::from_system("", false, false);
    let resources = WatermarkResources {
        typeface: typeface.as_ref(),
        watermark_image: mark.as_ref(),
    };
    let marked = apply_watermark(base, &options, &resources).map_err(|e| Stop::failed(e.to_string()))?;
    let png = encode_png(&marked, &PngOptions::default()).map_err(|e| Stop::failed(e.to_string()))?;
    let target = needs_output(flags)?;
    args::write_output(fs, &args::resolve(target), &png.bytes.unwrap_or_default())?;
    report(out, flags, &json!({ "output": target }))
}

/// `thumbnail`: a JPEG that covers the asked size.
fn thumbnail(fs: &dyn FileSystem, flags: &Flags, out: &mut dyn Write) -> Result<i32, Stop> {
    let request = ImageToolRequest::Thumbnail {
        width: whole(flags.number("width", 150.0)?),
        height: whole(flags.number("height", 150.0)?),
        quality: whole(flags.number("quality", 90.0)?),
    };
    let output = run_tool(&request, &read_all(fs, flags)?)?;
    save_first(fs, flags, out, &output, json!({}))
}

/// `compare`: how alike two pictures are; the exit code is 1 when they differ.
fn compare(fs: &dyn FileSystem, flags: &Flags, out: &mut dyn Write) -> Result<i32, Stop> {
    // Two pictures are compared
    if flags.positionals.len() != 2 {
        return Err(Stop::usage("Compare needs exactly two images."));
    }
    let output = run_tool(&ImageToolRequest::Compare, &read_all(fs, flags)?)?;
    // Writing the difference picture is optional
    if let (Some(diff), Some(picture)) = (flags.text("diff"), output.preview.as_deref()) {
        args::write_output(fs, &args::resolve(diff), picture)?;
    }
    let comparison = output
        .comparison
        .as_ref()
        .ok_or_else(|| Stop::failed("The pictures could not be compared."))?;
    let similarity = comparison.similarity_percentage;
    // JSON carries the numbers; text prints the percentage
    if flags.json {
        args::print_json(
            out,
            &json!({
                "similarity": similarity,
                "matchingPixels": comparison.matching_pixels,
                "totalPixels": comparison.total_pixels,
            }),
        );
    } else {
        // Two decimals, then printed as a number so 100.00 reads 100 (`Number(x.toFixed(2))`)
        let rounded: f64 = format!("{similarity:.2}").parse().unwrap_or(similarity);
        // A closed pipe is not a failure of the command
        let _ = writeln!(out, "Similarity: {rounded}%");
    }
    // Identical pictures succeed, any difference fails
    Ok(if is_identical(similarity) {
        crate::EXIT_OK
    } else {
        crate::EXIT_FAILED
    })
}

/// `icon`: an ICO with one entry per size.
fn icon(fs: &dyn FileSystem, flags: &Flags, out: &mut dyn Write) -> Result<i32, Stop> {
    let bits = flags.number("bits", 32.0)?;
    // Only 8 or 32 bits exist
    let bit_depth = if bits == 8.0 {
        Some(IconBitDepth::Indexed8)
    } else if bits == 32.0 {
        Some(IconBitDepth::Bit32)
    } else {
        None
    };
    // Each size must be one of the icon converter's
    let sizes: Option<Vec<u32>> = flags
        .text("sizes")
        .unwrap_or("16,32,48,256")
        .split(',')
        .map(|size| {
            let wanted = size.trim().parse::<f64>().ok()?;
            ICON_SIZES.iter().copied().find(|s| f64::from(*s) == wanted)
        })
        .collect();
    // A size or a depth the icon converter does not have is a mistake in the command line
    let (Some(sizes), Some(bit_depth)) = (sizes, bit_depth) else {
        // The message lists what there is
        return Err(Stop::usage(
            "--sizes takes 16, 32, 48, 64, 128 or 256; --bits takes 8 or 32.",
        ));
    };
    let request = ImageToolRequest::Icon {
        sizes: sizes.clone(),
        bit_depth,
    };
    let output = run_tool(&request, &read_all(fs, flags)?)?;
    save_first(fs, flags, out, &output, json!({ "sizes": sizes }))
}
