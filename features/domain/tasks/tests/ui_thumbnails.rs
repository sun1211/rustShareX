//! The after-capture window never makes egui load the whole capture (plan v6 card L1).
//!
//! Spec: card L1 test first: "`the_preview_never_loads_the_full_file` (kittest: a 3840x2160 PNG fixture, render the pane, sum
//! `byte_size()` of `ctx.loaders().image` and of the texture manager < 4 MiB; red today ≈ 33 MB + file)". The pipeline writes
//! the preview's downscaled copy next to the whole picture (`preview_view_of` names it); the pane loads the copy. The context
//! is set up as the app sets it (`reduce_texture_memory`, card L1 (5)): after a texture is made the loaders forget the file's
//! bytes and the decoded pixels.
//! Run: `cargo test -p sx-feature-tasks --features ui --test ui_thumbnails`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(feature = "ui")]

use egui_kittest::Harness;
use sx_beautify::{TileBox, scale_to_fit};
use sx_codecs::{PngOptions, encode_png};
use sx_feature_tasks::TASKS_EN;
use sx_feature_tasks::pipeline::preview_view_of;
use sx_feature_tasks::ui::model::PreviewImage;
use sx_feature_tasks::ui::render::{Draw, show_preview};
use sx_kernel::i18n::{I18n, KERNEL_EN};
use sx_raster::RgbaImage;
use sx_ui_kit::theme::{Accent, Mode, Theme};

/// A smooth picture (a gradient compresses well, so the files are small and only the decoded size is large).
fn gradient(width: u32, height: u32) -> RgbaImage {
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    // One pixel at a time, red along x, green along y
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&[(x * 255 / width) as u8, (y * 255 / height) as u8, 90, 255]);
        }
    }
    RgbaImage::new(width, height, data).unwrap()
}

/// PNG bytes of `image`.
fn png(image: &RgbaImage) -> Vec<u8> {
    encode_png(image, &PngOptions::default()).unwrap().bytes.unwrap()
}

/// What egui holds for pictures: the bytes of the files, the decoded pixels and the textures.
fn held(ctx: &egui::Context) -> usize {
    // The three places egui keeps a picture, added up
    let loaders = ctx.loaders();
    let bytes: usize = loaders.bytes.lock().iter().map(|l| l.byte_size()).sum();
    let images: usize = loaders.image.lock().iter().map(|l| l.byte_size()).sum();
    let textures: usize = ctx
        .tex_manager()
        .read()
        .allocated()
        .map(|(_, meta)| meta.bytes_used())
        .sum();
    bytes + images + textures
}

/// Covers: [L1-2] [F-UI-20] the preview pane of a 3840 x 2160 capture holds less than 4 MiB of picture in egui.
#[test]
fn the_preview_never_loads_the_full_file() {
    // 1. The whole capture and its downscaled copy, on disk where the pipeline puts them
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("l1-preview");
    std::fs::create_dir_all(&dir).unwrap();
    let whole = gradient(3840, 2160);
    let whole_path = dir.join("capture-7.png");
    std::fs::write(&whole_path, png(&whole)).unwrap();
    let view = scale_to_fit(
        &whole,
        TileBox {
            width: 1024,
            height: 1024,
        },
    );
    std::fs::write(preview_view_of(&whole_path.to_string_lossy()), png(&view)).unwrap();
    let image = PreviewImage {
        path: whole_path.to_string_lossy().into_owned(),
        width: Some(3840),
        height: Some(2160),
    };
    // 2. The pane, drawn for a few frames so the loaders have done their work
    let mut i18n = I18n::new();
    // Each feature's strings are added in turn
    for (feature, ftl) in [
        ("kernel", KERNEL_EN),
        ("shell", sx_shell::SHELL_EN),
        ("tasks", TASKS_EN),
    ] {
        i18n.add_resource("en", feature, ftl).unwrap();
    }
    let theme = Theme::new(Mode::Dark, Accent::default_accent());
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1040.0, 680.0))
        .with_step_dt(0.01)
        .build_ui(move |ui| {
            sx_ui_kit::icons::install(ui.ctx());
            sx_ui_kit::fonts::install(ui.ctx());
            ui.ctx().options_mut(|o| o.reduce_texture_memory = true);
            let draw = Draw {
                theme: &theme,
                i18n: &i18n,
            };
            let _ = show_preview(ui, &draw, Some(&image), "nothing");
        });
    harness.run();
    // 3. The picture egui holds is the copy, not the 33 MB capture
    let bytes = held(&harness.ctx);
    assert!(
        bytes < 4 * 1024 * 1024,
        "egui holds {bytes} bytes for the preview of a 3840 x 2160 capture"
    );
    assert!(bytes > 0, "the picture was not loaded at all");
}
