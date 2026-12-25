//! `OcrEngine` on Linux: the `tesseract` program (ADR 0014).
//!
//! Original: `OCRHelper` over `Windows.Media.Ocr`. The language data is either the pack the app downloaded into the folder of
//! the request, or what the Linux distribution installed. The picture goes in and the text comes out through pipes, so
//! nothing of it is written to a file.

use super::LinuxPlatform;
use crate::error::{PlatformError, PlatformResult};
use crate::native::common::png;
use crate::ocr::{OcrEngine, OcrLanguage, OcrOptions, OcrResult};
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::Duration;
use sx_contracts::cancel::Cancel;
use sx_contracts::image::{EncodedImage, ImageFormat, RgbaImage};

/// How often a running recognition looks at its cancel flag.
const POLL: Duration = Duration::from_millis(20);

/// Neither side of the scaled picture may be longer (the limit of Tesseract itself is 32767).
const MAX_SIDE: f64 = 32_000.0;

/// Data files that are no languages: page orientation and equations.
const NO_LANGUAGES: [&str; 2] = ["osd", "equ"];

/// The codes in the output of `tesseract --list-langs`: a heading, then one code per line.
fn codes_of(list: &str) -> Vec<String> {
    list.lines()
        .skip(1)
        .map(str::trim)
        .filter(|code| !code.is_empty() && !NO_LANGUAGES.contains(code))
        .map(str::to_owned)
        .collect()
}

/// The error for a system without the program.
fn not_installed() -> PlatformError {
    PlatformError::NotFound("the program tesseract (package tesseract-ocr)".into())
}

/// `image` enlarged or reduced by `factor` with linear interpolation; small screen text is read better at twice its size.
fn scaled(image: &RgbaImage, factor: f64) -> RgbaImage {
    let side = |pixels: u32| (f64::from(pixels) * factor).round().clamp(1.0, MAX_SIDE) as u32;
    let (width, height) = (side(image.width), side(image.height));
    // Between which two source pixels each target pixel lies, and how far towards the second
    let places = |target: u32, source: u32| -> Vec<(usize, usize, f64)> {
        let step = f64::from(source) / f64::from(target);
        let last = f64::from(source - 1);
        (0..target)
            .map(|i| {
                let at = ((f64::from(i) + 0.5) * step - 0.5).clamp(0.0, last);
                let first = at.floor();
                (first as usize, (first + 1.0).min(last) as usize, at - first)
            })
            .collect()
    };
    let columns = places(width, image.width);
    let row_bytes = image.width as usize * 4;
    let mut out = Vec::with_capacity(width as usize * height as usize * 4);
    // Every target row from two source rows
    for (top, bottom, down) in places(height, image.height) {
        let upper = &image.data[top * row_bytes..][..row_bytes];
        let lower = &image.data[bottom * row_bytes..][..row_bytes];
        // Every target pixel from four source pixels
        for (left, right, across) in &columns {
            // Channel by channel
            for channel in 0..4 {
                let mix = |row: &[u8]| {
                    let (a, b) = (
                        f64::from(row[left * 4 + channel]),
                        f64::from(row[right * 4 + channel]),
                    );
                    a + (b - a) * across
                };
                let (a, b) = (mix(upper), mix(lower));
                out.push((a + (b - a) * down).round() as u8);
            }
        }
    }
    RgbaImage {
        width,
        height,
        data: out.into(),
    }
}

/// The picture for the program: scaled when asked and when it is a PNG with pixels, else as it is.
fn prepared(image: &EncodedImage, factor: Option<f64>) -> PlatformResult<Vec<u8>> {
    let factor = factor.filter(|f| f.is_finite() && *f > 0.0 && (*f - 1.0).abs() > f64::EPSILON);
    // Only a PNG with a real factor is scaled; everything else goes to the program as it is
    match (image.format, factor) {
        (ImageFormat::Png, Some(factor)) => {
            let large = scaled(&png::decode(&image.bytes)?, factor);
            png::encode(large.width, large.height, &large.data)
        }
        _ => Ok(image.bytes.to_vec()),
    }
}

/// Runs the program on `picture` and returns what it printed.
fn run(command: &mut Command, picture: Vec<u8>, cancel: &dyn Cancel) -> PlatformResult<String> {
    let failed = |e: std::io::Error| PlatformError::Io(format!("tesseract: {e}"));
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            // Not installed is told apart from every other failure
            if e.kind() == std::io::ErrorKind::NotFound {
                not_installed()
            } else {
                failed(e)
            }
        })?;
    let (input, output) = (child.stdin.take(), child.stdout.take());
    // Both pipes have a thread of their own: the program may write before it has read everything
    let writer = std::thread::spawn(move || input.map(|mut pipe| pipe.write_all(&picture)));
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        output
            .map_or(Ok(0), |mut pipe| pipe.read_to_end(&mut text))
            .map(|_| text)
    });
    // Until it ends or the user cancels
    let status = loop {
        // Ended by itself
        if let Some(status) = child.try_wait().map_err(failed)? {
            break Some(status);
        }
        // Stopped by the user; waiting for it closes the pipes
        if cancel.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(POLL);
    };
    // A picture the program refuses closes the pipe early: its exit status tells, not the writer
    let _ = writer.join();
    let text = reader
        .join()
        .map_err(|_| PlatformError::Io("tesseract: the reader stopped".into()))?
        .map_err(failed)?;
    // No status means the user cancelled
    match status {
        None => Err(PlatformError::Cancelled),
        Some(status) if status.success() => Ok(String::from_utf8_lossy(&text).into_owned()),
        Some(status) => Err(PlatformError::Io(format!(
            "tesseract could not read the picture ({status})"
        ))),
    }
}

impl OcrEngine for LinuxPlatform {
    fn languages(&self) -> PlatformResult<Vec<OcrLanguage>> {
        let output = Command::new("tesseract")
            .arg("--list-langs")
            .stdin(Stdio::null())
            .output()
            .map_err(|_| not_installed())?;
        Ok(codes_of(&String::from_utf8_lossy(&output.stdout))
            .into_iter()
            .map(|code| OcrLanguage {
                name: code.clone(),
                code,
            })
            .collect())
    }

    fn recognize(
        &self,
        image: &EncodedImage,
        options: &OcrOptions,
        cancel: &dyn Cancel,
    ) -> PlatformResult<OcrResult> {
        // A cancelled run does no work
        if cancel.is_cancelled() {
            return Err(PlatformError::Cancelled);
        }
        let language = &options.language;
        let unknown = || PlatformError::Invalid(format!("no OCR data for the language {language:?}"));
        // The code becomes a file name and an argument
        if language.is_empty() || !language.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err(unknown());
        }
        // The downloaded pack first, then what the system has
        let pack_folder = options
            .data_folder
            .as_ref()
            .filter(|folder| folder.join(format!("{language}.traineddata")).is_file());
        // Neither a downloaded pack nor the data of the distribution
        if pack_folder.is_none() && !self.languages()?.iter().any(|l| &l.code == language) {
            // The window offers the download on this error
            return Err(unknown());
        }
        let mut command = Command::new("tesseract");
        command.args(["stdin", "stdout", "-l", language]);
        // The folder that holds the pack
        if let Some(folder) = pack_folder {
            command.arg("--tessdata-dir").arg(folder);
        }
        // Page segmentation mode 7: the picture is one line of text
        if options.single_line {
            command.args(["--psm", "7"]);
        }
        // No form feed between pages
        command.args(["-c", "page_separator="]);
        let text = run(&mut command, prepared(image, options.scale_factor)?, cancel)?;
        Ok(OcrResult {
            text: text.trim().to_owned(),
            confidence: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Covers: [F-OCR-CONTRACT] the installed languages without the heading and the files that are no languages.
    #[test]
    fn the_language_list_is_read() {
        let list = "List of available languages in \"/usr/share/tessdata/\" (3):\nchi_sim\neng\nosd\n";
        assert_eq!(codes_of(list), ["chi_sim", "eng"]);
        assert!(codes_of("").is_empty());
    }

    /// Covers: [F-OCR-CONTRACT] ADR 0014: the pre-scale doubles both sides and mixes neighbours, keeping the corners.
    #[test]
    fn the_pre_scale_doubles_the_picture() {
        let image = RgbaImage {
            width: 2,
            height: 1,
            data: vec![0, 0, 0, 255, 200, 200, 200, 255].into(),
        };
        let large = scaled(&image, 2.0);
        assert_eq!((large.width, large.height), (4, 2));
        // Centres at -0.25, 0.25, 0.75 and 1.25 of the source: clamped, a quarter, three quarters, clamped
        let row: Vec<u8> = large.data.as_chunks::<4>().0[..4].iter().map(|p| p[0]).collect();
        assert_eq!(row, [0, 50, 150, 200]);
        assert!(large.data.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    }
}
