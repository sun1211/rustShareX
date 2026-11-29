//! The headless run of the image tool windows: read the inputs, run one tool, write the outputs.
//!
//! Ported from: `$TS packages/ui-dom/test/image-tool-windows.test.tsx` (the host calls behind the windows).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::RefCell;
use sx_codecs::{PngOptions, encode_png};
use sx_feature_tools_image::remover::{ModelFile, RemoverFiles};
use sx_feature_tools_image::tools::{Run, Tool, run_batch, run_combine, run_single};
use sx_raster::RgbaImage;
use sx_tools_image::{CombinerOptions, ConverterOptions, ImageToolRequest, ResizeFormat, ResizeMode};

/// Memory files: every `*.png` input is a 4x2 picture; writes are kept.
struct Files {
    written: RefCell<Vec<(String, Vec<u8>)>>,
}

/// A small PNG.
fn png(width: u32, height: u32) -> Vec<u8> {
    let image = RgbaImage::new(width, height, vec![200; (width * height * 4) as usize]).unwrap();
    encode_png(&image, &PngOptions::default()).unwrap().bytes.unwrap()
}

impl RemoverFiles for Files {
    fn models_folder(&self) -> Option<String> {
        None
    }
    fn list_models(&self) -> Vec<ModelFile> {
        Vec::new()
    }
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        // Only the pictures exist
        if path.ends_with(".png") {
            Ok(png(4, 2))
        } else {
            Err(format!("cannot read {path}"))
        }
    }
    fn write(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.written.borrow_mut().push((path.to_owned(), bytes.to_vec()));
        Ok(())
    }
}

fn files() -> Files {
    Files {
        written: RefCell::new(Vec::new()),
    }
}

fn resize() -> Run {
    Run::Tool(ImageToolRequest::Resize {
        width: 2,
        height: 1,
        mode: ResizeMode::Fit,
        format: ResizeFormat::Png,
        jpeg_quality: 90,
        background: [255, 255, 255, 255],
    })
}

/// Covers: [F-T-11][FS-15-02][S-TOOL-03]
#[test]
fn resizes_every_input_into_the_folder_with_the_template() {
    // Scenario: two pictures, folder /out, template $filename_resized
    let fs = files();
    let inputs = vec!["/i/a.png".to_owned(), "/i/b.png".to_owned()];
    let written = run_batch(&fs, &resize(), &inputs, "/out", "$filename_resized").unwrap();
    assert_eq!(written, vec!["/out/a_resized.png", "/out/b_resized.png"]);
    assert_eq!(fs.written.borrow().len(), 2);
}

/// Covers: [F-T-11][S-TOOL-03]
#[test]
fn a_failing_read_stops_the_batch_with_the_reason() {
    // Scenario: the second input cannot be read
    let fs = files();
    let inputs = vec!["/i/a.png".to_owned(), "/i/missing.txt".to_owned()];
    let error = run_batch(&fs, &resize(), &inputs, "/out", "$filename_resized").unwrap_err();
    assert!(error.contains("cannot read /i/missing.txt"), "{error}");
}

/// Covers: [F-T-12][S-TOOL-04]
#[test]
fn converts_to_the_chosen_extension() {
    // Scenario: the default converter writes a png named by the template
    let fs = files();
    let run = Run::Tool(ImageToolRequest::Convert(ConverterOptions::default()));
    let written = run_batch(&fs, &run, &["/i/a.png".to_owned()], "/out", "$filename_converted").unwrap();
    assert_eq!(written, vec!["/out/a_converted.png"]);
}

/// Covers: [F-T-14][S-TOOL-06]
#[test]
fn thumbnails_are_jpeg() {
    // Scenario: a 2x1 thumbnail of a 4x2 picture
    let fs = files();
    let run = Run::Tool(ImageToolRequest::Thumbnail {
        width: 2,
        height: 1,
        quality: 80,
    });
    let written = run_batch(&fs, &run, &["/i/a.png".to_owned()], "/out", "$filename_th").unwrap();
    assert_eq!(written, vec!["/out/a_th.jpg"]);
}

/// Covers: [F-T-09][FS-15-01][S-TOOL-01]
#[test]
fn combines_in_list_order_into_one_picture() {
    // Scenario: three pictures stacked vertically give a 4x6 picture
    let fs = files();
    let inputs = vec![
        "/i/a.png".to_owned(),
        "/i/b.png".to_owned(),
        "/i/c.png".to_owned(),
    ];
    let bytes = run_combine(&fs, &CombinerOptions::default(), &inputs).unwrap();
    let decoded = sx_codecs::decode_image(&bytes, true).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (4, 6));
}

/// Covers: [F-T-09][S-TOOL-01]
#[test]
fn combining_one_picture_is_refused() {
    // Scenario: the button is disabled for one picture; the call refuses too
    let fs = files();
    let error = run_combine(&fs, &CombinerOptions::default(), &["/i/a.png".to_owned()]).unwrap_err();
    assert!(!error.is_empty());
}

/// Covers: [F-T-10][S-TOOL-02]
#[test]
fn splits_into_numbered_tiles() {
    // Scenario: 2 x 2 grid gives <name>1..4.png in the folder
    let fs = files();
    let request = ImageToolRequest::Split { rows: 2, columns: 2 };
    let written = run_single(&fs, &request, &["/i/a.png".to_owned()], Some("/o")).unwrap();
    assert_eq!(
        written.files,
        vec!["/o/a1.png", "/o/a2.png", "/o/a3.png", "/o/a4.png"]
    );
}

/// Covers: [F-T-16][S-TOOL-08]
#[test]
fn the_icon_is_written_next_to_the_chosen_path() {
    // Scenario: sizes 16+32 are saved to the picked file
    let fs = files();
    let request = ImageToolRequest::Icon {
        sizes: vec![16, 32],
        bit_depth: sx_codecs::IconBitDepth::Bit32,
    };
    let done = run_single(&fs, &request, &["/i/a.png".to_owned()], Some("/o/logo.ico")).unwrap();
    assert_eq!(done.files, vec!["/o/logo.ico"]);
}

/// Covers: [F-T-15][S-TOOL-07]
#[test]
fn comparing_reports_the_similarity() {
    // Scenario: the same picture twice is 100% similar
    let fs = files();
    let done = run_single(
        &fs,
        &ImageToolRequest::Compare,
        &["/i/a.png".to_owned(), "/i/b.png".to_owned()],
        None,
    )
    .unwrap();
    assert!((done.comparison.unwrap().similarity_percentage - 100.0).abs() < 1e-9);
}

/// Covers: [F-T-13][S-TOOL-05]
#[test]
fn tool_ids_round_trip() {
    // Scenario: every tool has an id that maps back
    for tool in Tool::ALL {
        assert_eq!(Tool::from_id(tool.id()), Some(tool));
    }
    assert_eq!(Tool::from_id("nope"), None);
}
