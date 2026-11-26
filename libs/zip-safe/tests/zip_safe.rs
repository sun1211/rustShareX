//! Ported from `$TS packages/core/test/image-effects/framework.test.ts` (.sxie), `services/settings-service.test.ts`
//! (zip and `.sxb` cases) plus hostile-archive cases of the Rust API.

use std::io::{Cursor, Write};

use proptest::prelude::*;
use sx_zip_safe::{
    DEFAULT_MAX_ZIP_BYTES, HISTORY_ENTRY, MAX_ENTRY_COUNT, ReadZipOptions, SECRETS_ENTRY,
    SXIE_MAX_TOTAL_BYTES, SxbContents, SxieAsset, SxieErrorCode, SxiePackage, ZipEntry, ZipError,
    is_image_file_name, is_path_in_folder, is_safe_package_entry_name, is_safe_zip_path, read_sxb, read_sxie,
    read_zip, write_sxb, write_sxie, write_zip,
};
use zip::write::SimpleFileOptions;

/// Builds a raw archive with the zip crate, keeping names exactly as given (hostile names included).
fn make(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    // One stored-with-deflate entry per file
    for (name, data) in files {
        assert!(writer.start_file(*name, SimpleFileOptions::default()).is_ok());
        assert!(writer.write_all(data).is_ok());
    }
    writer.finish().map(Cursor::into_inner).unwrap_or_default()
}

/// Entry with a name and bytes.
fn entry(name: &str, data: &[u8]) -> ZipEntry {
    ZipEntry {
        name: name.to_owned(),
        data: data.to_vec(),
    }
}

/// Sorted names of the entries.
fn names(entries: &[ZipEntry]) -> Vec<String> {
    let mut out: Vec<String> = entries.iter().map(|e| e.name.clone()).collect();
    out.sort();
    out
}

const PNG: &[u8] = &[137, 80, 78, 71];
const CONFIG: &[u8] = br#"{"Name":"x"}"#;

// ---- zip (settings-service.test.ts) -----------------------------------------------------------------------------

// Ported: settings-service.test.ts "round-trips entries and filters by extension"
/// Covers: [F-SET-15]
#[test]
fn round_trips_entries_and_filters_by_extension() {
    let zip = write_zip(&[entry("a.json", &[1]), entry("b.db", &[2])]).unwrap_or_default();
    // Without a filter both entries come back
    let all = read_zip(&zip, &ReadZipOptions::default()).unwrap_or_default();
    assert_eq!(names(&all), ["a.json", "b.db"]);
    // With the json filter only a.json does (the .db entry is skipped unread)
    let options = ReadZipOptions {
        extensions: Some(vec!["json".to_owned()]),
        ..ReadZipOptions::default()
    };
    let only = read_zip(&zip, &options).unwrap_or_default();
    assert_eq!(only, [entry("a.json", &[1])]);
}

// Ported: settings-service.test.ts "rejects oversize and invalid archives, skips unsafe paths"
/// Covers: [F-SET-15]
#[test]
fn rejects_oversize_and_invalid_archives() {
    let zip = write_zip(&[entry("a.json", &[0; 100])]).unwrap_or_default();
    let small = ReadZipOptions {
        max_total_bytes: 10,
        ..ReadZipOptions::default()
    };
    assert_eq!(read_zip(&zip, &small), Err(ZipError::TooLarge { limit: 10 }));
    // The message keeps the original wording
    assert!(
        ZipError::TooLarge { limit: 10 }
            .to_string()
            .contains("larger than")
    );
    assert_eq!(
        read_zip(&[1, 2, 3], &ReadZipOptions::default()),
        Err(ZipError::NotAZip)
    );
    assert!(ZipError::NotAZip.to_string().contains("valid zip"));
}

// Ported: settings-service.test.ts "rejects oversize and invalid archives, skips unsafe paths"
/// Covers: [F-SET-15]
#[test]
fn skips_unsafe_paths_and_keeps_the_rest() {
    let zip = make(&[("../evil.json", &[1]), ("ok.json", &[1])]);
    let read = read_zip(&zip, &ReadZipOptions::default()).unwrap_or_default();
    assert_eq!(names(&read), ["ok.json"]);
}

#[test]
fn skips_folder_entries() {
    // A folder entry followed by a file inside it
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    assert!(writer.add_directory("dir/", SimpleFileOptions::default()).is_ok());
    assert!(
        writer
            .start_file("dir/a.json", SimpleFileOptions::default())
            .is_ok()
    );
    let bytes = writer.finish().map(Cursor::into_inner).unwrap_or_default();
    let read = read_zip(&bytes, &ReadZipOptions::default()).unwrap_or_default();
    assert_eq!(names(&read), ["dir/a.json"]);
}

#[test]
fn a_later_entry_with_the_same_name_replaces_the_earlier_one() {
    let zip = write_zip(&[
        entry("a.json", &[1]),
        entry("b.json", &[2]),
        entry("a.json", &[3]),
    ])
    .unwrap_or_default();
    let read = read_zip(&zip, &ReadZipOptions::default()).unwrap_or_default();
    // The replaced entry keeps its first position, like a JS object key
    assert_eq!(read, [entry("a.json", &[3]), entry("b.json", &[2])]);
}

#[test]
fn zip_slip_names_are_unsafe() {
    // Traversal, absolute, drive-letter and backslash forms are all unsafe
    for name in ["../a", "a/../../b", "/abs", "C:/x", "c:\\x", "a\\..\\b", "..\\x"] {
        assert!(!is_safe_zip_path(name), "{name}");
    }
    // Dots inside a segment are fine
    for name in ["a.json", "dir/a.json", "a..b/c", "..a/b"] {
        assert!(is_safe_zip_path(name), "{name}");
    }
}

#[test]
fn refuses_symlink_entries() {
    // A normal file followed by a symlink to a system file
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    assert!(writer.start_file("ok.json", SimpleFileOptions::default()).is_ok());
    assert!(
        writer
            .add_symlink("link", "/etc/passwd", SimpleFileOptions::default())
            .is_ok()
    );
    let bytes = writer.finish().map(Cursor::into_inner).unwrap_or_default();
    assert_eq!(
        read_zip(&bytes, &ReadZipOptions::default()),
        Err(ZipError::Symlink {
            name: "link".to_owned()
        })
    );
}

#[test]
fn rejects_archives_with_too_many_entries() {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    // One more entry than the cap, all empty so the archive stays small
    for i in 0..=MAX_ENTRY_COUNT {
        assert!(
            writer
                .start_file(format!("f{i}"), SimpleFileOptions::default())
                .is_ok()
        );
    }
    let bytes = writer.finish().map(Cursor::into_inner).unwrap_or_default();
    assert_eq!(
        read_zip(&bytes, &ReadZipOptions::default()),
        Err(ZipError::TooManyEntries {
            limit: MAX_ENTRY_COUNT
        })
    );
}

#[test]
fn the_default_size_cap_is_one_gigabyte() {
    assert_eq!(DEFAULT_MAX_ZIP_BYTES, 1024 * 1024 * 1024);
    assert_eq!(ReadZipOptions::default().max_total_bytes, DEFAULT_MAX_ZIP_BYTES);
}

#[test]
fn a_cap_equal_to_the_total_is_accepted() {
    let zip = write_zip(&[entry("a.json", &[0; 100])]).unwrap_or_default();
    let exact = ReadZipOptions {
        max_total_bytes: 100,
        ..ReadZipOptions::default()
    };
    assert_eq!(read_zip(&zip, &exact).map(|e| e.len()), Ok(1));
}

#[test]
fn a_header_that_lies_about_its_size_never_yields_more_than_the_cap() {
    let mut zip = write_zip(&[entry("a.json", &[0; 4000])]).unwrap_or_default();
    // Central directory record: signature, then the uncompressed size at offset 24
    let sig = [0x50, 0x4b, 0x01, 0x02];
    let at = zip.windows(4).position(|w| w == sig);
    assert!(at.is_some());
    let size_at = at.unwrap_or_default() + 24;
    // Declare 10 bytes while 4000 are really stored
    assert!(zip.get_mut(size_at..size_at + 4).is_some());
    // Patch the declared size in place
    if let Some(field) = zip.get_mut(size_at..size_at + 4) {
        field.copy_from_slice(&10u32.to_le_bytes());
    }
    let capped = ReadZipOptions {
        max_total_bytes: 100,
        ..ReadZipOptions::default()
    };
    // Either refused or truncated to the cap; never more than the cap in memory
    match read_zip(&zip, &capped) {
        Ok(entries) => assert!(entries.iter().all(|e| e.data.len() <= 100)),
        Err(error) => assert!(matches!(error, ZipError::TooLarge { .. } | ZipError::NotAZip)),
    }
}

// ---- .sxb layout (archive.ts) ------------------------------------------------------------------------------------

// Ported: settings-service.test.ts "exports the three files, optional history, and secrets only with a password"
/// Covers: [F-SET-14][FS-02-06]
#[test]
fn backup_writes_the_three_configs_in_order_and_optional_entries() {
    let plain = SxbContents {
        application_config: Some("{\"a\":1}".to_owned()),
        uploaders_config: Some("{}".to_owned()),
        hotkeys_config: Some("{\"h\":[]}".to_owned()),
        ..SxbContents::default()
    };
    let bytes = write_sxb(&plain).unwrap_or_default();
    let listed = read_zip(&bytes, &ReadZipOptions::default()).unwrap_or_default();
    assert_eq!(
        listed.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(),
        [
            "ApplicationConfig.json",
            "UploadersConfig.json",
            "HotkeysConfig.json"
        ]
    );
    // History and the (already encrypted) secrets bundle are added after the configs
    let full = SxbContents {
        history: Some(vec![9, 9]),
        secrets_blob: Some(vec![7]),
        ..plain
    };
    let listed =
        read_zip(&write_sxb(&full).unwrap_or_default(), &ReadZipOptions::default()).unwrap_or_default();
    let tail: Vec<&str> = listed.iter().skip(3).map(|e| e.name.as_str()).collect();
    assert_eq!(tail, [HISTORY_ENTRY, SECRETS_ENTRY]);
}

#[test]
fn a_history_only_backup_has_no_config_entries() {
    let history = SxbContents {
        history: Some(vec![1]),
        ..SxbContents::default()
    };
    let listed = read_zip(
        &write_sxb(&history).unwrap_or_default(),
        &ReadZipOptions::default(),
    )
    .unwrap_or_default();
    assert_eq!(names(&listed), [HISTORY_ENTRY]);
}

// Ported: settings-service.test.ts "imports files, history and secrets; reports a missing password"
/// Covers: [F-SET-15][FS-02-06]
#[test]
fn backup_round_trips_and_sorts_entries() {
    let original = SxbContents {
        application_config: Some("{\"a\":1}".to_owned()),
        uploaders_config: Some("{}".to_owned()),
        hotkeys_config: Some("{\"h\":[]}".to_owned()),
        history: Some(vec![9]),
        secrets_blob: Some(vec![1, 2, 3]),
        skipped: Vec::new(),
    };
    let read = read_sxb(&write_sxb(&original).unwrap_or_default());
    assert_eq!(read, Ok(original));
}

// Ported: settings-service.test.ts "lists unknown entries as skipped"
/// Covers: [F-SET-15]
#[test]
fn backup_lists_unknown_entries_as_skipped() {
    let zip =
        write_zip(&[entry("ApplicationConfig.json", b"{}"), entry("notes.txt", &[0])]).unwrap_or_default();
    let read = read_sxb(&zip).unwrap_or_default();
    assert_eq!(read.skipped, ["notes.txt"]);
    assert_eq!(read.application_config.as_deref(), Some("{}"));
}

#[test]
fn backup_rejects_non_zip_bytes() {
    assert_eq!(read_sxb(b"not a zip"), Err(ZipError::NotAZip));
}

// ---- .sxie (framework.test.ts) ----------------------------------------------------------------------------------

// Ported: framework.test.ts "[F-FX-06] round-trips a package with Config.json and image assets"
/// Covers: [F-FX-06][FS-14-10]
#[test]
fn sxie_round_trips_config_and_image_assets() {
    let package = SxiePackage {
        config_json: "{\"Name\":\"x\"}".to_owned(),
        assets: vec![
            SxieAsset {
                name: "Assets/logo.png".to_owned(),
                data: PNG.to_vec(),
            },
            SxieAsset {
                name: "Assets\\sub\\a.JPG".to_owned(),
                data: PNG.to_vec(),
            },
        ],
    };
    let bytes = write_sxie(&package).unwrap_or_default();
    let read = read_sxie(&bytes, SXIE_MAX_TOTAL_BYTES);
    // The package must read back
    let Ok(read) = read else {
        panic!("package should read back");
    };
    assert_eq!(read.config_json, "{\"Name\":\"x\"}");
    let mut asset_names: Vec<&str> = read.assets.iter().map(|a| a.name.as_str()).collect();
    asset_names.sort_unstable();
    assert_eq!(asset_names, ["Assets/logo.png", "Assets/sub/a.JPG"]);
    assert_eq!(read.assets.first().map(|a| a.data.as_slice()), Some(PNG));
    // Config.json is the first entry, as the original writes it
    let listed = read_zip(&bytes, &ReadZipOptions::default()).unwrap_or_default();
    assert_eq!(listed.first().map(|e| e.name.as_str()), Some("Config.json"));
}

// Ported: framework.test.ts "finds Config.json case-insensitively and strips a byte order mark"
/// Covers: [F-FX-06][FS-14-10]
#[test]
fn sxie_finds_config_case_insensitively_and_strips_a_bom() {
    let mut with_bom = vec![0xef, 0xbb, 0xbf];
    with_bom.extend_from_slice(CONFIG);
    let read = read_sxie(&make(&[("config.JSON", &with_bom)]), SXIE_MAX_TOTAL_BYTES);
    assert_eq!(read.map(|p| p.config_json), Ok("{\"Name\":\"x\"}".to_owned()));
}

// Ported: framework.test.ts "rejects ../ entries, absolute paths, drive letters and UNC/device names ..."
/// Covers: [FS-14-10]
#[test]
fn sxie_rejects_unsafe_entry_names_with_the_path_code() {
    // Each hostile name sits next to a valid config
    for name in [
        "../evil.png",
        "a/../../evil.png",
        "/abs/evil.png",
        "C:/evil.png",
        "\\\\server\\share\\evil.png",
        "\\\\.\\COM1\\evil.png",
    ] {
        let bytes = make(&[("Config.json", CONFIG), (name, PNG)]);
        let error = read_sxie(&bytes, SXIE_MAX_TOTAL_BYTES).err();
        assert_eq!(error.map(|e| e.code), Some(SxieErrorCode::UnsafePath), "{name}");
    }
}

// Ported: framework.test.ts "rejects a non-image asset, a missing config, non-zip bytes, bad UTF-8 and an oversize total"
/// Covers: [FS-14-10]
#[test]
fn sxie_rejects_bad_packages_with_specific_codes() {
    let code = |bytes: &[u8], cap: u64| read_sxie(bytes, cap).err().map(|e| e.code);
    assert_eq!(
        code(
            &make(&[("Config.json", CONFIG), ("run.exe", PNG)]),
            SXIE_MAX_TOTAL_BYTES
        ),
        Some(SxieErrorCode::NonImageAsset)
    );
    assert_eq!(
        code(&make(&[("a.png", PNG)]), SXIE_MAX_TOTAL_BYTES),
        Some(SxieErrorCode::NoConfig)
    );
    assert_eq!(
        code(&[1, 2, 3], SXIE_MAX_TOTAL_BYTES),
        Some(SxieErrorCode::NotAZip)
    );
    assert_eq!(
        code(
            &make(&[("Config.json", &[0xff, 0xfe, 0xfd])]),
            SXIE_MAX_TOTAL_BYTES
        ),
        Some(SxieErrorCode::InvalidConfig)
    );
    // Highly compressible content: tiny zip, large when inflated, over a small cap
    let big = vec![0u8; 5000];
    assert_eq!(
        code(&make(&[("Config.json", CONFIG), ("big.png", &big)]), 1000),
        Some(SxieErrorCode::TooLarge)
    );
    assert_eq!(SXIE_MAX_TOTAL_BYTES, 100_000_000);
}

#[test]
fn sxie_error_message_names_the_entry() {
    let bytes = make(&[("Config.json", CONFIG), ("run.exe", PNG)]);
    let message = read_sxie(&bytes, SXIE_MAX_TOTAL_BYTES)
        .err()
        .map(|e| e.to_string());
    assert_eq!(
        message.as_deref(),
        Some("Invalid image effect package: NonImageAsset (run.exe)")
    );
}

#[test]
fn sxie_refuses_symlink_entries() {
    // A config plus an image-named symlink
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    assert!(
        writer
            .start_file("Config.json", SimpleFileOptions::default())
            .is_ok()
    );
    assert!(
        writer
            .add_symlink("a.png", "/etc/passwd", SimpleFileOptions::default())
            .is_ok()
    );
    let bytes = writer.finish().map(Cursor::into_inner).unwrap_or_default();
    let code = read_sxie(&bytes, SXIE_MAX_TOTAL_BYTES).err().map(|e| e.code);
    assert_eq!(code, Some(SxieErrorCode::NotAZip));
}

// Ported: framework.test.ts "the writer refuses unsafe or non-image assets"
/// Covers: [FS-14-10]
#[test]
fn sxie_writer_refuses_unsafe_or_non_image_assets() {
    let package = |name: &str| SxiePackage {
        config_json: "{}".to_owned(),
        assets: vec![SxieAsset {
            name: name.to_owned(),
            data: PNG.to_vec(),
        }],
    };
    assert_eq!(
        write_sxie(&package("../x.png")).err().map(|e| e.code),
        Some(SxieErrorCode::UnsafePath)
    );
    assert_eq!(
        write_sxie(&package("x.txt")).err().map(|e| e.code),
        Some(SxieErrorCode::NonImageAsset)
    );
}

// Ported: framework.test.ts "checks names and folder containment the way the original path helpers do"
/// Covers: [FS-14-10]
#[test]
fn sxie_path_helpers_match_the_original() {
    assert!(is_safe_package_entry_name("Assets/a.png"));
    assert!(!is_safe_package_entry_name("a/../b.png"));
    assert!(!is_safe_package_entry_name(""));
    assert!(!is_safe_package_entry_name("a\0.png"));
    assert!(is_image_file_name("a.PNG"));
    assert!(!is_image_file_name("a.txt"));
    assert!(!is_image_file_name("a."));
    assert!(!is_image_file_name("png"));
    // Equal or below the folder (case-insensitive) is inside
    assert!(is_path_in_folder(
        "C:\\Data\\ImageEffects\\a\\b.png",
        "c:/data/imageeffects"
    ));
    assert!(is_path_in_folder("/home/u/ImageEffects", "/home/u/ImageEffects"));
    // Siblings with a shared prefix, climbing paths, UNC and relative paths are not
    assert!(!is_path_in_folder(
        "C:\\Data\\ImageEffects2\\a.png",
        "C:\\Data\\ImageEffects"
    ));
    assert!(!is_path_in_folder(
        "C:\\Data\\ImageEffects\\..\\x.png",
        "C:\\Data\\ImageEffects"
    ));
    assert!(!is_path_in_folder(
        "\\\\server\\ImageEffects\\a.png",
        "\\\\server\\ImageEffects"
    ));
    assert!(!is_path_in_folder("a.png", "/home/u"));
}

#[test]
fn sxie_rejects_an_empty_archive_as_no_config() {
    let code = read_sxie(&make(&[]), SXIE_MAX_TOTAL_BYTES).err().map(|e| e.code);
    assert_eq!(code, Some(SxieErrorCode::NoConfig));
}

// ---- robustness -------------------------------------------------------------------------------------------------

proptest! {
    // Hostile or random bytes never panic; they are errors or valid archives
    #[test]
    fn random_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
        let _ = read_zip(&bytes, &ReadZipOptions::default());
        let _ = read_sxie(&bytes, SXIE_MAX_TOTAL_BYTES);
        let _ = read_sxb(&bytes);
    }

    // A truncated valid archive never panics either
    #[test]
    fn truncated_archives_never_panic(cut in 0usize..400) {
        let zip = write_zip(&[entry("a.json", &[7; 200]), entry("b.png", &[1; 50])]).unwrap_or_default();
        let end = cut.min(zip.len());
        let _ = read_zip(zip.get(..end).unwrap_or_default(), &ReadZipOptions::default());
    }

    // Written entries read back unchanged
    #[test]
    fn written_entries_read_back(data in proptest::collection::vec(any::<u8>(), 0..300)) {
        let zip = write_zip(&[entry("x/y.bin", &data)]).unwrap_or_default();
        let read = read_zip(&zip, &ReadZipOptions::default()).unwrap_or_default();
        prop_assert_eq!(read, vec![entry("x/y.bin", &data)]);
    }
}
