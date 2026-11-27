//! Ports of `$TS packages/core/test/image-effects/package-assets.test.ts`, plus `.sxie` import/export of a preset.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::wildcard_enum_match_arm,
    clippy::print_stdout,
    clippy::match_single_binding
)]

mod common;

mod framework {
    use super::common::obj;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use sx_effects::{
        EffectAssetReader, EffectError, ImagePreset, PackageAssetReader, PresetEntry, export_preset_package,
        import_preset_package,
    };
    use sx_raster::RgbaImage;
    use sx_zip_safe::{SxieAsset, SxieErrorCode, SxiePackage, write_sxie};

    /// A decoder where the first byte is the width of a 1-pixel-high picture; byte 0 is unreadable.
    fn fake_reader(assets: Vec<SxieAsset>, decodes: Arc<AtomicUsize>) -> PackageAssetReader {
        PackageAssetReader::new(
            assets,
            Arc::new(move |bytes: &[u8]| {
                decodes.fetch_add(1, Ordering::SeqCst);
                let width = u32::from(*bytes.first()?);
                // A zero first byte plays a file the backend cannot read
                if width == 0 {
                    return None;
                }
                RgbaImage::new(width, 1, vec![0; width as usize * 4]).ok()
            }),
        )
    }

    fn asset(name: &str, width: u8) -> SxieAsset {
        SxieAsset {
            name: name.into(),
            data: vec![width],
        }
    }

    fn width_of(reader: &PackageAssetReader, path: &str) -> Option<u32> {
        reader.read_image(path).map(|image| image.width())
    }

    /// Covers: [F-FX-02]
    #[test]
    fn resolves_the_packagers_paths_variable_windows_absolute_relative_to_the_package_entry_once_decoded() {
        let decodes = Arc::new(AtomicUsize::new(0));
        let reader = fake_reader(vec![asset("Logo/logo.png", 3)], decodes.clone());
        // The %ShareXImageEffects% form, an absolute path into the effects folder, any case, and the entry name itself
        assert_eq!(width_of(&reader, "%ShareXImageEffects%\\Logo\\logo.png"), Some(3));
        assert_eq!(
            width_of(
                &reader,
                "C:\\Users\\me\\Documents\\ShareX\\ImageEffects\\LOGO\\Logo.PNG"
            ),
            Some(3)
        );
        assert_eq!(width_of(&reader, "Logo/logo.png"), Some(3));
        // The picture is decoded once however often it is asked for
        assert_eq!(decodes.load(Ordering::SeqCst), 1);
        // A path that only shares the file name, or a picture outside the package, is not found
        assert_eq!(width_of(&reader, "C:\\Other\\logo.png"), None);
        assert_eq!(width_of(&reader, ""), None);
    }

    /// Covers: [F-FX-02]
    #[test]
    fn the_longest_entry_wins_and_an_unreadable_picture_stays_undefined() {
        let reader = fake_reader(
            vec![
                asset("A/logo.png", 1),
                asset("B/A/logo.png", 2),
                asset("B/broken.png", 0),
            ],
            Arc::new(AtomicUsize::new(0)),
        );
        // `B/A/logo.png` matches both; the longer, more specific entry is the one meant
        assert_eq!(width_of(&reader, "%ShareXImageEffects%\\B\\A\\logo.png"), Some(2));
        assert_eq!(width_of(&reader, "x/A/logo.png"), Some(1));
        assert_eq!(width_of(&reader, "B/broken.png"), None);
    }

    /// Covers: [F-FX-05]
    #[test]
    fn lists_the_pictures_directly_inside_a_particle_folder_which_read_back_by_their_listed_names() {
        let reader = fake_reader(
            vec![
                asset("Snow/a.png", 1),
                asset("Snow/b.JPG", 2),
                asset("Snow/readme.txt", 1),
                asset("Snow/deep/c.png", 1),
                asset("top.png", 1),
            ],
            Arc::new(AtomicUsize::new(0)),
        );
        // Only the .png / .jpg / .jpeg files of the folder itself (Original: DrawParticles)
        let files = reader.list_image_files("%ShareXImageEffects%\\Snow\\");
        assert_eq!(files, ["Snow/a.png", "Snow/b.JPG"]);
        // Each listed name reads back
        assert_eq!(width_of(&reader, &files[1]), Some(2));
        // An unknown folder has no pictures
        assert!(reader.list_image_files("Rain").is_empty());
    }

    /// Covers: [F-FX-06]
    #[test]
    fn a_real_png_asset_decodes_through_the_codecs() {
        // A 2x1 PNG written by the codecs crate
        let source = RgbaImage::new(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 255]).unwrap();
        let png = sx_codecs::encode_png(&source, &sx_codecs::PngOptions::default())
            .unwrap()
            .bytes
            .unwrap();
        let reader = PackageAssetReader::with_codecs(vec![SxieAsset {
            name: "Logo/a.png".into(),
            data: png,
        }]);
        let image = reader.read_image("Logo/a.png").unwrap();
        assert_eq!(
            (image.width(), image.height(), image.data()),
            (2, 1, source.data())
        );
        // Bytes that are no picture stay undefined
        let broken = PackageAssetReader::with_codecs(vec![SxieAsset {
            name: "x.png".into(),
            data: vec![1, 2, 3],
        }]);
        assert!(broken.read_image("x.png").is_none());
    }

    fn preset() -> ImagePreset {
        ImagePreset {
            name: "Mine".into(),
            effects: vec![PresetEntry::new(
                "legacy.Canvas",
                obj(r#"{"Margin":"0, 0, 0, 30"}"#),
            )],
        }
    }

    /// Covers: [F-FX-06]
    #[test]
    fn a_preset_and_its_assets_round_trip_through_a_sxie_package() {
        let assets = vec![asset("Mine/logo.png", 4)];
        let bytes = export_preset_package(&preset(), &assets).unwrap();
        // Import brings back the name, the assets and the entry as written
        let imported = import_preset_package(&bytes).unwrap();
        assert_eq!(imported.preset.name, "Mine");
        assert_eq!(imported.assets, assets);
        assert_eq!(imported.preset.effects.len(), 1);
        assert_eq!(imported.preset.effects[0].effect_id, "legacy.Canvas");
        assert_eq!(
            imported.preset.effects[0].params,
            obj(r#"{"Margin":"0, 0, 0, 30"}"#)
        );
    }

    /// Covers: [F-FX-06]
    #[test]
    fn an_import_without_effects_or_with_a_bad_package_is_refused_with_the_reason() {
        // No effects: the original ignores such a preset
        let empty = write_sxie(&SxiePackage {
            config_json: r#"{"Name":"x","Effects":[]}"#.into(),
            assets: vec![],
        })
        .unwrap();
        assert!(matches!(
            import_preset_package(&empty),
            Err(EffectError::NoEffects)
        ));
        // A config that is not JSON
        let bad = write_sxie(&SxiePackage {
            config_json: "not json".into(),
            assets: vec![],
        })
        .unwrap();
        assert!(matches!(
            import_preset_package(&bad),
            Err(EffectError::PackageConfig(_))
        ));
        // Not a zip at all: the zip rule's code is kept
        match import_preset_package(&[1, 2, 3]) {
            Err(EffectError::Package(error)) => assert_eq!(error.code, SxieErrorCode::NotAZip),
            other => panic!("{other:?}"),
        }
        // Lower-case member names are read too
        let lower = write_sxie(&SxiePackage {
            config_json: r#"{"name":"low","effects":[{"$type":"Blur"}]}"#.into(),
            assets: vec![],
        })
        .unwrap();
        assert_eq!(import_preset_package(&lower).unwrap().preset.name, "low");
    }
}
