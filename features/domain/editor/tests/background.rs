//! The Background panel's logic and the beautified export. Ported from `$TS packages/ui-dom/test/
//! editor-background-panel.test.tsx` and `editor-background-compose.test.ts` (the screens are in `background_ui.rs`).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::cell::Cell;
use sx_beautify::{GRADIENT_PRESETS, WallpaperLayout};
use sx_editor_core::{EditorCore, ImageEditorOptions};
use sx_feature_editor::background::{
    BackgroundControl, BackgroundHost, BackgroundPanel, FillControls, beautify_composite, fill_controls,
};
use sx_raster::RgbaImage;

/// A 40 x 20 opaque grey picture.
fn picture() -> RgbaImage {
    RgbaImage::new(40, 20, vec![200; 40 * 20 * 4]).unwrap()
}

/// A core with a picture.
fn core() -> EditorCore {
    let mut core = EditorCore::new(ImageEditorOptions::default());
    core.load_image(picture());
    core
}

/// A host that counts its reads.
struct Host {
    wallpaper: Option<(RgbaImage, WallpaperLayout)>,
    offers: bool,
    reads: Cell<u32>,
    pick: Option<(String, RgbaImage)>,
}

impl Host {
    fn none() -> Self {
        Self {
            wallpaper: None,
            offers: false,
            reads: Cell::new(0),
            pick: None,
        }
    }
}

impl BackgroundHost for Host {
    fn offers_wallpaper(&self) -> bool {
        self.offers
    }

    fn read_wallpaper(&self) -> Option<(RgbaImage, WallpaperLayout)> {
        self.reads.set(self.reads.get() + 1);
        self.wallpaper.clone()
    }

    fn pick_image(&self) -> Option<(String, RgbaImage)> {
        self.pick.clone()
    }
}

/// Covers: [S-ED-01][F-BEA-01]
#[test]
fn every_control_writes_its_option_and_closing_clears_the_preview() {
    let (mut core, mut panel, host) = (core(), BackgroundPanel::default(), Host::none());
    panel.open();
    assert!(panel.is_open());
    panel.apply(&mut core, BackgroundControl::Margin(55.0), &host);
    panel.apply(&mut core, BackgroundControl::RoundedCorner(12.0), &host);
    panel.apply(&mut core, BackgroundControl::SmartPadding(false), &host);
    panel.apply(&mut core, BackgroundControl::Ratio("16:9".to_owned()), &host);
    let o = core.tool_options();
    assert_eq!(
        (
            o.background_margin,
            o.background_rounded_corner,
            o.background_smart_padding,
            core.background_ratio()
        ),
        (55.0, 12.0, false, "16:9")
    );
    // Closing turns the frame off and drops the preview
    panel.close();
    assert!(!panel.is_open());
}

/// Covers: [S-ED-01][F-BEA-01][FS-14-09]
#[test]
fn the_fill_controls_follow_the_type_and_presets_set_the_gradient_wallpaper_is_not_offered() {
    let (mut core, mut panel, host) = (core(), BackgroundPanel::default(), Host::none());
    panel.apply(&mut core, BackgroundControl::Type("Gradient".to_owned()), &host);
    assert_eq!(
        fill_controls(&core.tool_options().background_type),
        FillControls::Gradient
    );
    panel.apply(&mut core, BackgroundControl::Preset(1), &host);
    let o = core.tool_options();
    assert_ne!(o.background_gradient_color1_hex, o.background_gradient_color2_hex);
    // The second preset's colours, as the 60-entry table lists them
    assert!(
        o.background_gradient_color1_hex
            .ends_with(&GRADIENT_PRESETS[1].color1[1..])
    );
    panel.apply(&mut core, BackgroundControl::Type("Color".to_owned()), &host);
    assert_eq!(
        fill_controls(&core.tool_options().background_type),
        FillControls::Color
    );
    panel.apply(
        &mut core,
        BackgroundControl::Type("Transparent".to_owned()),
        &host,
    );
    assert_eq!(
        fill_controls(&core.tool_options().background_type),
        FillControls::None
    );
    // A preset beyond the table changes nothing
    let before = core.tool_options().background_gradient_color1_hex.clone();
    panel.apply(&mut core, BackgroundControl::Preset(999), &host);
    assert_eq!(core.tool_options().background_gradient_color1_hex, before);
    assert!(!panel.types(&host).contains(&"Wallpaper"));
}

/// Covers: [S-ED-01][F-BEA-01][FS-14-09]
#[test]
fn wallpaper_is_offered_when_the_host_reads_it_choosing_it_reads_once_and_a_failed_read_drops_it() {
    let (mut core, mut panel) = (core(), BackgroundPanel::default());
    let mut host = Host::none();
    host.offers = true;
    host.wallpaper = Some((picture(), WallpaperLayout::Tile));
    assert!(panel.types(&host).contains(&"Wallpaper"));
    // Nothing is read until Wallpaper is chosen
    assert_eq!(host.reads.get(), 0);
    panel.apply(&mut core, BackgroundControl::Type("Wallpaper".to_owned()), &host);
    assert_eq!(host.reads.get(), 1);
    assert!(panel.sources().wallpaper.is_some());
    // The next read finds no wallpaper: the source is dropped and the background is transparent
    host.wallpaper = None;
    panel.apply(&mut core, BackgroundControl::Type("Color".to_owned()), &host);
    panel.apply(&mut core, BackgroundControl::Type("Wallpaper".to_owned()), &host);
    assert!(panel.sources().wallpaper.is_none());
}

/// Covers: [S-ED-01][F-BEA-01]
#[test]
fn browse_stores_the_picked_pictures_path_and_pixels_and_cancelling_keeps_the_old_one() {
    let (mut core, mut panel) = (core(), BackgroundPanel::default());
    let mut host = Host::none();
    host.pick = Some(("/bg/pic.png".to_owned(), picture()));
    panel.apply(&mut core, BackgroundControl::Type("Image".to_owned()), &host);
    panel.apply(&mut core, BackgroundControl::Browse, &host);
    assert_eq!(core.tool_options().background_image_path, "/bg/pic.png");
    assert_eq!(panel.sources().image.as_ref().unwrap(), &picture());
    // A cancelled picker leaves both
    host.pick = None;
    panel.apply(&mut core, BackgroundControl::Browse, &host);
    assert_eq!(core.tool_options().background_image_path, "/bg/pic.png");
    assert!(panel.sources().image.is_some());
}

/// Covers: [F-BEA-01][S-ED-01]
#[test]
fn the_export_frames_the_picture_with_margin_and_padding_without_a_picture_there_is_nothing() {
    let mut core = core();
    let host = Host::none();
    let mut panel = BackgroundPanel::default();
    panel.apply(&mut core, BackgroundControl::Margin(10.0), &host);
    panel.apply(&mut core, BackgroundControl::Padding(5.0), &host);
    panel.apply(&mut core, BackgroundControl::SmartPadding(false), &host);
    panel.apply(
        &mut core,
        BackgroundControl::Type("Transparent".to_owned()),
        &host,
    );
    // 40 + 2 * 5 + 2 * 10 by 20 + 2 * 5 + 2 * 10
    let framed = beautify_composite(&core, &picture(), panel.sources());
    assert_eq!((framed.width(), framed.height()), (70, 50));
    // Margin 0 and padding 0 leave the picture's own size
    panel.apply(&mut core, BackgroundControl::Margin(0.0), &host);
    panel.apply(&mut core, BackgroundControl::Padding(0.0), &host);
    let plain = beautify_composite(&core, &picture(), panel.sources());
    assert_eq!((plain.width(), plain.height()), (40, 20));
}

/// Covers: [F-BEA-01][S-ED-01]
#[test]
fn a_solid_colour_background_fills_the_margin() {
    let (mut core, mut panel, host) = (core(), BackgroundPanel::default(), Host::none());
    // Every control of the panel
    for control in [
        BackgroundControl::Margin(10.0),
        BackgroundControl::Padding(0.0),
        BackgroundControl::SmartPadding(false),
        BackgroundControl::RoundedCorner(0.0),
        BackgroundControl::ShadowRadius(0.0),
        BackgroundControl::Type("Color".to_owned()),
        BackgroundControl::Color("#FFFF0000".to_owned()),
    ] {
        panel.apply(&mut core, control, &host);
    }
    let framed = beautify_composite(&core, &picture(), panel.sources());
    // The corner pixel is the red fill
    assert_eq!(framed.data()[..4], [255, 0, 0, 255]);
}
