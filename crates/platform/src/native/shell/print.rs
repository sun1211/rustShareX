//! `LpPrinter`: prints an image through the CUPS `lp` command (macOS and Linux). Original: `PrintHelper`.
//!
//! The picture is written as a PNG into the temp folder, `lp` gets it as one argv entry (never a shell string) and the
//! file is removed once the job was handed over, whatever the outcome.

use crate::error::{PlatformError, PlatformResult};
use crate::print::{PrintSettings, Printer};
use crate::process::{ProcessRunner, SpawnRequest};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use sx_contracts::image::RgbaImage;

/// Counts the temp files of one process so two prints never share a name.
static JOB: AtomicU64 = AtomicU64::new(0);

/// Prints with `lp`.
pub struct LpPrinter {
    runner: Arc<dyn ProcessRunner>,
    program: String,
    temp: PathBuf,
}

impl LpPrinter {
    /// A printer that runs `lp` from `PATH`, staging pictures in `temp`.
    pub fn new(runner: Arc<dyn ProcessRunner>, temp: PathBuf) -> Self {
        Self::with_program(runner, "lp", temp)
    }

    /// A printer that runs `program` (a test points it at a script).
    pub fn with_program(runner: Arc<dyn ProcessRunner>, program: &str, temp: PathBuf) -> Self {
        Self {
            runner,
            program: program.to_owned(),
            temp,
        }
    }
}

/// The `lp` argv for a staged file: printer, copies, orientation and scaling, then the file.
pub fn lp_args(settings: &PrintSettings, file: &Path) -> Vec<String> {
    let mut args = Vec::new();
    // A named printer is chosen with -d; none means the default destination
    if let Some(name) = &settings.printer {
        args.extend(["-d".to_owned(), name.clone()]);
    }
    args.extend(["-n".to_owned(), settings.copies.to_string()]);
    // Landscape is the CUPS orientation code 4
    if settings.landscape {
        args.extend(["-o".to_owned(), "orientation-requested=4".to_owned()]);
    }
    // Fit scales down to the page; otherwise the picture keeps its own size
    args.extend([
        "-o".to_owned(),
        // `fit-to-page` is the CUPS option for scaling down; `scaling=100` prints at the picture's own size
        if settings.fit_to_page {
            "fit-to-page"
        } else {
            "scaling=100"
        }
        .to_owned(),
    ]);
    args.push(file.to_string_lossy().into_owned());
    args
}

/// Encodes the picture as a PNG.
fn encode(image: &RgbaImage) -> PlatformResult<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, image.width, image.height);
    // 8-bit straight RGBA, the layout `RgbaImage` holds, so the pixels are written as they are
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| PlatformError::Io(e.to_string()))?;
    writer
        .write_image_data(&image.data)
        .map_err(|e| PlatformError::Io(e.to_string()))?;
    writer.finish().map_err(|e| PlatformError::Io(e.to_string()))?;
    Ok(bytes)
}

impl Printer for LpPrinter {
    fn print(&self, image: &RgbaImage, settings: &PrintSettings) -> PlatformResult<()> {
        // Nothing to print, or no copies, is a malformed request
        if settings.copies == 0 || image.width == 0 || image.height == 0 {
            return Err(PlatformError::Invalid("nothing to print".into()));
        }
        // A printer name that starts with `-` would read as an option
        if settings
            .printer
            .as_deref()
            .is_some_and(|name| name.starts_with('-'))
        {
            // Refused before anything is staged or spawned
            return Err(PlatformError::Invalid("printer name".into()));
        }
        let bytes = encode(image)?;
        let name = format!(
            "sharex-print-{}-{}.png",
            std::process::id(),
            JOB.fetch_add(1, Ordering::SeqCst)
        );
        let file = self.temp.join(name);
        std::fs::write(&file, bytes).map_err(|e| PlatformError::Io(e.to_string()))?;
        let result = self.run(settings, &file);
        // The staged picture goes away whether or not the job was accepted
        let _ = std::fs::remove_file(&file);
        result
    }
}

impl LpPrinter {
    /// Runs `lp` on the staged file and maps its exit to a result.
    fn run(&self, settings: &PrintSettings, file: &Path) -> PlatformResult<()> {
        let mut process = self.runner.spawn(SpawnRequest {
            program: self.program.clone(),
            args: lp_args(settings, file),
            ..SpawnRequest::default()
        })?;
        let output = process.wait()?;
        // Exit 0 is an accepted job; anything else carries lp's own message
        if output.code == Some(0) {
            return Ok(());
        }
        Err(PlatformError::Io(format!(
            "lp failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

#[cfg(all(test, unix))]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::native::shell::process::NativeProcessRunner;
    use std::os::unix::fs::PermissionsExt;

    /// A fake `lp`: records its argv and the size of the file it was given, and exits with `code`.
    fn fake_lp(dir: &Path, code: i32, message: &str) -> String {
        let log = dir.join("lp.log");
        let script = dir.join("lp");
        // The script logs its argv, then the byte size of its last argument (the staged file), then fails or not
        let text = format!(
            "#!/bin/sh\nfor last; do :; done\necho \"$@\" >> '{}'\nwc -c < \"$last\" >> '{}'\necho '{}' >&2\nexit {}\n",
            log.display(),
            log.display(),
            message,
            code
        );
        std::fs::write(&script, text).expect("script");
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        script.to_string_lossy().into_owned()
    }

    /// A 2x2 opaque picture.
    fn picture() -> RgbaImage {
        RgbaImage {
            width: 2,
            height: 2,
            data: vec![255u8; 16].into(),
        }
    }

    /// A fresh folder under the system temp dir.
    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sx-lp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("dir");
        d
    }

    fn settings() -> PrintSettings {
        PrintSettings {
            printer: Some("Office".into()),
            copies: 2,
            landscape: true,
            fit_to_page: true,
        }
    }

    /// Covers: [S-COM-07] a print runs `lp` with the printer, copies, orientation and the staged PNG, then removes it
    #[test]
    fn a_print_runs_lp_with_the_job_options_and_removes_the_staged_file() {
        let d = dir("ok");
        let program = fake_lp(&d, 0, "");
        let p = LpPrinter::with_program(Arc::new(NativeProcessRunner), &program, d.clone());
        p.print(&picture(), &settings()).expect("printed");
        let log = std::fs::read_to_string(d.join("lp.log")).expect("log");
        let first = log.lines().next().expect("argv line");
        // Every option arrived as its own argument, the picture last
        assert!(
            first.starts_with("-d Office -n 2 -o orientation-requested=4 -o fit-to-page "),
            "{first}"
        );
        assert!(first.ends_with(".png"), "{first}");
        // The file lp read was a real PNG (more than the 16 raw bytes)
        let size: u64 = log.lines().nth(1).expect("size").trim().parse().expect("number");
        assert!(size > 16);
        // The staged picture is gone
        let leftovers = std::fs::read_dir(&d)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(".png"))
            .count();
        assert_eq!(leftovers, 0);
    }

    /// Covers: [S-COM-07] a failing lp reports its message and still removes the staged file
    #[test]
    fn a_failing_lp_reports_its_message() {
        let d = dir("fail");
        let program = fake_lp(&d, 1, "lp: The printer or class does not exist.");
        let p = LpPrinter::with_program(Arc::new(NativeProcessRunner), &program, d.clone());
        let error = p.print(&picture(), &settings()).expect_err("fails");
        // lp's own message reaches the caller
        assert!(error.to_string().contains("does not exist"), "{error}");
        // The staged picture is removed even though the job failed
        let leftovers = std::fs::read_dir(&d)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(".png"))
            .count();
        assert_eq!(leftovers, 0);
    }

    /// Covers: [S-COM-07] invalid requests never start a process; a missing lp is NotFound
    #[test]
    fn invalid_requests_and_a_missing_lp_are_refused() {
        let d = dir("bad");
        let p = LpPrinter::with_program(Arc::new(NativeProcessRunner), "/no/such/lp", d.clone());
        // Zero copies
        let zero = PrintSettings {
            copies: 0,
            ..settings()
        };
        assert!(matches!(
            p.print(&picture(), &zero),
            Err(PlatformError::Invalid(_))
        ));
        // An empty picture
        let empty = RgbaImage {
            width: 0,
            height: 0,
            data: Vec::new().into(),
        };
        assert!(matches!(
            p.print(&empty, &settings()),
            Err(PlatformError::Invalid(_))
        ));
        // A printer name that looks like an option
        let option = PrintSettings {
            printer: Some("-o".into()),
            ..settings()
        };
        assert!(matches!(
            p.print(&picture(), &option),
            Err(PlatformError::Invalid(_))
        ));
        // The program does not exist
        assert!(matches!(
            p.print(&picture(), &settings()),
            Err(PlatformError::NotFound(_))
        ));
    }

    /// Covers: [S-COM-07] no printer name means the default destination; no fit keeps the size
    #[test]
    fn the_default_printer_and_no_fit_change_the_argv() {
        let args = lp_args(
            &PrintSettings {
                printer: None,
                copies: 1,
                landscape: false,
                fit_to_page: false,
            },
            Path::new("/t/a.png"),
        );
        assert_eq!(args, ["-n", "1", "-o", "scaling=100", "/t/a.png"]);
    }
}
