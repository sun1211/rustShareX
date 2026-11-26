//! Ported from `$TS packages/core/test/tools/qr.test.ts`.
use sx_tools_data::qr::*;
use sx_tools_data::ruler::PixelImage;

fn px(img: &PixelImage, x: i32, y: i32) -> i32 {
    img.data
        .get(((y * img.width + x) * 4) as usize)
        .map_or(-1, |v| i32::from(*v))
}

/// Pastes the pieces into a white canvas.
fn canvas(width: i32, height: i32, pieces: &[(&PixelImage, i32, i32)]) -> PixelImage {
    let mut data = vec![255u8; (width * height * 4) as usize];
    // Paste each piece into the white canvas
    for (img, x, y) in pieces {
        for r in 0..img.height {
            for c in 0..img.width {
                let from = ((r * img.width + c) * 4) as usize;
                let to = (((y + r) * width + x + c) * 4) as usize;
                data[to..to + 4].copy_from_slice(&img.data[from..from + 4]);
            }
        }
    }
    PixelImage { width, height, data }
}

fn rotate90(img: &PixelImage) -> PixelImage {
    let mut data = vec![0u8; img.data.len()];
    // Rotate by moving every pixel: (x, y) -> (height - 1 - y, x)
    for y in 0..img.height {
        for x in 0..img.width {
            let from = ((y * img.width + x) * 4) as usize;
            let to = ((x * img.height + (img.height - 1 - y)) * 4) as usize;
            data[to..to + 4].copy_from_slice(&img.data[from..from + 4]);
        }
    }
    PixelImage {
        width: img.height,
        height: img.width,
        data,
    }
}

fn invert(img: &PixelImage) -> PixelImage {
    let mut data = img.data.clone();
    // Invert the colour channels, keep alpha
    for px in data.as_chunks_mut::<4>().0 {
        px[0] = 255 - px[0];
        px[1] = 255 - px[1];
        px[2] = 255 - px[2];
    }
    PixelImage {
        width: img.width,
        height: img.height,
        data,
    }
}

fn code(text: &str, size: i32) -> PixelImage {
    // A missing code makes an empty image, which fails the caller's assertions
    generate_qr_code(text, size).unwrap_or(PixelImage {
        width: 0,
        height: 0,
        data: Vec::new(),
    })
}

fn scan(img: &PixelImage) -> Option<Vec<String>> {
    scan_qr_codes(img, &QrScanOptions::default())
}

/// Covers: [F-T-02]
#[test]
fn accepts_1_to_2952_utf8_bytes() {
    assert!(!check_qr_content(Some("")));
    assert!(!check_qr_content(None));
    assert!(check_qr_content(Some(&"a".repeat(2952))));
    assert!(!check_qr_content(Some(&"a".repeat(2953))));
    // 1000 x 3-byte characters = 3000 bytes: the limit counts bytes, not characters
    assert!(!check_qr_content(Some(&"€".repeat(1000))));
    assert!(check_qr_content(Some(&"€".repeat(984))));
}

/// Covers: [F-T-02]
#[test]
fn picks_the_smallest_version_21_modules_for_short_numeric_alphanumeric_and_byte_text() {
    // Short numeric, alphanumeric and byte text all fit version 1
    assert_eq!(encode_qr_matrix("12345").map(|m| m.len()), Some(21));
    assert_eq!(encode_qr_matrix("HELLO WORLD").map(|m| m.len()), Some(21));
    assert_eq!(encode_qr_matrix("hello").map(|m| m.len()), Some(21));
    assert!(encode_qr_matrix(&"a".repeat(100)).is_some_and(|m| m.len() > 21));
    assert_eq!(encode_qr_matrix(""), None);
}

/// Covers: [F-T-02]
#[test]
fn draws_the_finder_patterns_in_the_corners_of_the_matrix() {
    let m = encode_qr_matrix("HELLO WORLD").unwrap();
    // 7x7 finder pattern: dark ring, light ring, 3x3 dark centre; top-left, top-right, bottom-left
    for (r0, c0) in [(0usize, 0usize), (0, 14), (14, 0)] {
        assert!(m[r0][c0]);
        assert!(!m[r0 + 1][c0 + 1]);
        assert!(m[r0 + 3][c0 + 3]);
    }
}

/// Covers: [F-T-02]
#[test]
fn lays_the_code_out_in_exactly_the_requested_size_with_a_quiet_zone() {
    // Original: ZXing QRCodeWriter.renderResult: largest whole multiple that fits, centred, white padding
    let img = generate_qr_code("HELLO WORLD", 400).unwrap();
    assert_eq!((img.width, img.height), (400, 400));
    // 21 modules + 2 quiet = 23; 400 / 23 = 17 px per module; padding (400 - 21*17) / 2 = 21
    assert_eq!(px(&img, 20, 20), 255);
    assert_eq!(px(&img, 21, 21), 0);
    assert_eq!(px(&img, 21 + 16, 21 + 16), 0);
    assert_eq!(px(&img, 21 + 17, 21 + 17), 255);
    // Only pure black and white, fully opaque
    let mut values: Vec<u8> = img.data.clone();
    values.sort_unstable();
    values.dedup();
    assert_eq!(values, [0, 255]);
}

/// Covers: [F-T-02]
#[test]
fn never_makes_the_image_smaller_than_the_code_with_its_quiet_zone() {
    let small = generate_qr_code("HELLO WORLD", 10).unwrap();
    assert_eq!((small.width, small.height), (23, 23));
    assert_eq!(generate_qr_code("12345", 1).map(|i| i.width), Some(23));
}

/// Covers: [F-T-02]
#[test]
fn returns_nothing_for_empty_or_oversized_content() {
    assert_eq!(generate_qr_code("", 200), None);
    assert_eq!(generate_qr_code(&"a".repeat(2953), 200), None);
}

/// Covers: [F-T-02]
#[test]
fn writes_an_svg_with_one_square_per_dark_module_and_the_quiet_zone() {
    // Ported: $TS qr/encode.ts generateQrSvg (no $TS case; edge cases here)
    let svg = generate_qr_svg("12345", 100).unwrap();
    assert!(svg.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg "));
    assert!(svg.contains("width=\"100\" height=\"100\" viewBox=\"0 0 23 23\""));
    // The top-left finder module sits one module in from the corner
    assert!(svg.contains("M1,1h1v1h-1z"));
    assert_eq!(generate_qr_svg("", 100), None);
    // A request below the code size grows to the code plus quiet zone
    assert!(
        generate_qr_svg("12345", 5)
            .unwrap()
            .contains("width=\"23\" height=\"23\"")
    );
}

/// Covers: [F-T-02][FS-15-03]
#[test]
fn decodes_what_it_encoded() {
    let samples = [
        "12345678901234567890",
        "HELLO WORLD 123 $%*+-./:",
        "https://getsharex.com/path?query=1&x=ü",
        "Zażółć gęślą jaźń ✓ 日本語 😀",
        "line one\nline two\ttabbed",
        &"a".repeat(1000),
    ];
    // Every sample is decoded at every size
    for text in samples {
        // Each size renders a different module scale
        for size in [200, 400, 777] {
            let img = code(text, size);
            assert_eq!(scan(&img), Some(vec![text.to_string()]), "{text} at {size}");
        }
    }
}

/// Covers: [F-T-02]
#[test]
fn holds_the_maximum_content() {
    let text = "a".repeat(2952);
    let img = code(&text, 1200);
    assert_eq!(scan(&img), Some(vec![text]));
}

/// Covers: [F-T-02][FS-15-03]
#[test]
fn reads_a_code_inside_a_larger_screenshot_like_image() {
    let c = code("inside", 220);
    let shot = canvas(900, 600, &[(&c, 333, 201)]);
    assert_eq!(scan(&shot), Some(vec!["inside".to_string()]));
}

/// Covers: [F-T-02][FS-15-03]
#[test]
fn reads_rotated_and_light_on_dark_codes() {
    // AutoRotate and TryInverted of the original
    let rotated = rotate90(&code("rotated", 220));
    assert_eq!(scan(&rotated), Some(vec!["rotated".to_string()]));
    let upside = rotate90(&rotate90(&code("upside down", 220)));
    assert_eq!(scan(&upside), Some(vec!["upside down".to_string()]));
    let inverted = invert(&code("inverted", 220));
    assert_eq!(scan(&inverted), Some(vec!["inverted".to_string()]));
}

/// Covers: [F-T-02][FS-15-03]
#[test]
fn finds_several_codes_in_one_image() {
    // Three codes on one canvas, found in any order
    let (a, b, c) = (code("first", 220), code("second code", 220), code("third", 220));
    let shot = canvas(1000, 500, &[(&a, 20, 20), (&b, 400, 150), (&c, 740, 260)]);
    let mut found = scan(&shot).unwrap();
    found.sort();
    assert_eq!(found, ["first", "second code", "third"]);
}

/// Covers: [F-T-02]
#[test]
fn returns_none_when_there_is_no_code_and_stops_at_max_codes() {
    // A blank canvas has no code
    let blank = canvas(300, 300, &[]);
    assert_eq!(scan(&blank), None);
    // Two codes, limited to one
    let (a, b) = (code("a", 220), code("b", 220));
    let two = canvas(600, 300, &[(&a, 10, 40), (&b, 330, 40)]);
    let one = QrScanOptions {
        max_codes: Some(1),
        ..QrScanOptions::default()
    };
    assert_eq!(scan_qr_codes(&two, &one).map(|v| v.len()), Some(1));
    let only_qr = QrScanOptions {
        scan_qr_code_only: true,
        ..QrScanOptions::default()
    };
    assert_eq!(scan_qr_codes(&two, &only_qr).map(|v| v.len()), Some(2));
}

/// Covers: [F-T-02]
#[test]
fn rejects_an_image_whose_buffer_does_not_match_its_size() {
    // Edge: a malformed frame must not panic
    let bad = PixelImage {
        width: 10,
        height: 10,
        data: vec![0; 12],
    };
    assert_eq!(scan(&bad), None);
    let empty = PixelImage {
        width: 0,
        height: 0,
        data: vec![],
    };
    assert_eq!(scan(&empty), None);
}

/// Covers: [F-T-02][S-TOOL-11]
#[test]
fn computes_the_effective_and_available_sizes() {
    // Zero means the default, small values clamp to the minimum
    assert_eq!(effective_qr_size(0, 400), 400);
    assert_eq!(effective_qr_size(300, 400), 300);
    assert_eq!(effective_qr_size(0, 10), 64);
    assert_eq!(effective_qr_size(20, 400), 64);
    assert_eq!(available_qr_size(500.9, 300.2), 300);
    assert_eq!(available_qr_size(10.0, 10.0), 64);
}

/// Covers: [F-T-02][S-TOOL-11]
#[test]
fn reports_content_problems_only_for_non_empty_oversized_text() {
    assert_eq!(
        qr_content_status(""),
        QrContentStatus {
            valid: false,
            status: None
        }
    );
    assert_eq!(
        qr_content_status("ok"),
        QrContentStatus {
            valid: true,
            status: None
        }
    );
    assert_eq!(
        qr_content_status(&"a".repeat(2953)),
        QrContentStatus {
            valid: false,
            status: Some(QrStatusKey::ContentTooLarge)
        }
    );
}

/// Covers: [F-T-02][S-TOOL-11]
#[test]
fn joins_scan_results_with_a_blank_line_and_counts_them() {
    assert_eq!(
        describe_scan_results(None, "\r\n"),
        ScanDescription {
            text: String::new(),
            status: QrStatusKey::NoQrCode,
            count: 0
        }
    );
    assert_eq!(
        describe_scan_results(Some(&[]), "\r\n").status,
        QrStatusKey::NoQrCode
    );
    assert_eq!(
        describe_scan_results(Some(&["one".to_string()]), "\n"),
        ScanDescription {
            text: "one".to_string(),
            status: QrStatusKey::DecodedOne,
            count: 1
        }
    );
    assert_eq!(
        describe_scan_results(Some(&["a".to_string(), "b".to_string()]), "\n"),
        ScanDescription {
            text: "a\n\nb".to_string(),
            status: QrStatusKey::DecodedMany,
            count: 2
        }
    );
}

/// Covers: [F-T-02][S-TOOL-11]
#[test]
fn prefills_from_the_clipboard_only_when_no_text_was_given_and_it_fits() {
    // Typed text wins, then a clipboard that fits, else nothing
    assert_eq!(
        initial_qr_text(Some("typed"), Some("clip")).as_deref(),
        Some("typed")
    );
    assert_eq!(initial_qr_text(None, Some("clip")).as_deref(), Some("clip"));
    assert_eq!(initial_qr_text(None, Some("")), None);
    assert_eq!(initial_qr_text(None, Some(&"a".repeat(2953))), None);
    assert_eq!(initial_qr_text(None, None), None);
}

/// Covers: [F-T-02][S-TOOL-11]
#[test]
fn the_status_keys_name_the_original_strings() {
    // The UI resolves these by key from the original's QRCodeViewModel_* strings
    assert_eq!(
        QrStatusKey::ContentTooLarge.key(),
        "QRCodeViewModel_Content_too_large"
    );
    assert_eq!(QrStatusKey::DecodedOne.key(), "QRCodeViewModel_Decoded_one");
    assert_eq!(QrStatusKey::DecodedMany.key(), "QRCodeViewModel_Decoded_many");
    assert_eq!(QrStatusKey::NoQrCode.key(), "QRCodeViewModel_No_QR_code");
    assert_eq!(
        QrStatusKey::UnableGenerate.key(),
        "QRCodeViewModel_Unable_generate"
    );
    assert_eq!(QrStatusKey::Saved.key(), "QRCodeViewModel_QRCode_saved");
}
