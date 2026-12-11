//! `sharex effects apply`: an image effect preset package (`.sxie`) over a picture.
//!
//! Ported from: `$TS` `apps/cli/test/effects.test.ts` (4 cases). The packages are written here as the original writes
//! them (`Config.json` first, then the picture assets).

use crate::support::{Cli, EXIT_FAILED, EXIT_NOT_FOUND, EXIT_OK, png, rgb_at, sxie};
use serde_json::json;

/// The `Inverse` effect of the original's image effects library.
fn inverse() -> serde_json::Value {
    json!({ "$type": "ShareX.ImageEffectsLib.Inverse, ShareX.ImageEffectsLib", "Enabled": true })
}

/// A preset package named `Invert it` with these effects and no assets.
fn invert_preset(effects: &[serde_json::Value]) -> Vec<u8> {
    sxie(&json!({ "Name": "Invert it", "Effects": effects }), &[])
}

/// Covers: [F-FX-01][FS-14-04]
/// Ported: $TS apps/cli/test/effects.test.ts:19
/// "applies the preset of a package to a picture and writes the result in the format of the output extension"
#[test]
fn applies_the_preset_of_a_package_and_writes_the_format_of_the_output_extension() {
    // Scenario: invert a red picture into a PNG
    let cli = Cli::new();
    // The preset and the input live in the working directory
    cli.write("invert.sxie", invert_preset(&[inverse()]));
    cli.write("in.png", png(4, 4, 255, 0, 0));
    cli.run(&["effects", "apply", "invert.sxie", "in.png", "out.png"])
        .exits(EXIT_OK)
        .stdout_is("Applied \"Invert it\" and saved out.png\n");
    // Red inverted is cyan
    assert_eq!(rgb_at(&cli, "out.png", 0), [0, 255, 255]);
    // --json names the preset and the size of the written file, in the format of the extension
    let json = cli
        .run(&["effects", "apply", "invert.sxie", "in.png", "out.jpg", "--json"])
        .json();
    assert_eq!(json["preset"], "Invert it");
    assert!(json["bytes"].as_f64().unwrap_or(0.0) > 0.0, "{json}");
    assert_eq!(&cli.read("out.jpg")[..2], [0xff, 0xd8]);
}

/// Covers: [F-FX-01][FS-14-04]
/// Ported: $TS apps/cli/test/effects.test.ts:35
/// "wrong arguments are a usage error, missing files exit 3, and an unusable package fails with a reason"
#[test]
fn wrong_arguments_are_usage_errors_missing_files_exit_3_and_an_unusable_package_fails() {
    // Scenario: usage, missing, empty and corrupt packages
    let cli = Cli::new();
    // Arrange a picture, an empty preset and a corrupt package
    cli.write("in.png", png(4, 4, 1, 2, 3));
    cli.write("empty.sxie", invert_preset(&[]));
    cli.write("bad.sxie", "not a zip");
    // No action, and `apply` without its paths, are usage errors of `effects`
    cli.run(&["effects"]).usage_error("effects");
    cli.run(&["effects", "apply", "a.sxie", "b.png"])
        .usage_error("effects");
    // A missing preset or picture is a missing input
    cli.run(&["effects", "apply", "missing.sxie", "in.png", "out.png"])
        .exits(EXIT_NOT_FOUND);
    cli.run(&["effects", "apply", "empty.sxie", "missing.png", "out.png"])
        .exits(EXIT_NOT_FOUND);
    // A package without effects has nothing to apply
    cli.run(&["effects", "apply", "empty.sxie", "in.png", "out.png"])
        .exits(EXIT_FAILED)
        .stderr_has("no image effects");
    // A package that is not a zip fails with a reason
    let bad = cli.run(&["effects", "apply", "bad.sxie", "in.png", "out.png"]);
    bad.exits(EXIT_FAILED);
    assert!(!bad.stderr.is_empty(), "{}", bad.describe());
}

/// Covers: [F-FX-02]
/// Ported: $TS apps/cli/test/effects.test.ts:62
/// "[F-FX-02] a watermark (DrawImage) named as on the packager's machine is drawn from the package"
#[test]
fn a_watermark_named_as_on_the_packagers_machine_is_drawn_from_the_package() {
    // Scenario: a 2x2 blue logo stored as Logo/logo.png, referenced through %ShareXImageEffects%
    let cli = Cli::new();
    let draw_image = json!({
        "$type": "ShareX.ImageEffectsLib.DrawImage, ShareX.ImageEffectsLib", "Enabled": true,
        "ImageLocation": "%ShareXImageEffects%\\Logo\\logo.png", "Placement": "TopLeft", "Opacity": 100
    });
    cli.write(
        "logo.sxie",
        sxie(
            &json!({ "Name": "Logo", "Effects": [draw_image] }),
            &[("Logo/logo.png", png(2, 2, 0, 0, 255))],
        ),
    );
    cli.write("in.png", png(4, 4, 255, 0, 0));
    cli.run(&["effects", "apply", "logo.sxie", "in.png", "out.png"])
        .exits(EXIT_OK);
    // Top-left pixel: the logo's blue; bottom-right pixel (index 15 of 16): still the picture's red
    assert_eq!(rgb_at(&cli, "out.png", 0), [0, 0, 255]);
    assert_eq!(rgb_at(&cli, "out.png", 15), [255, 0, 0]);
}

/// Covers: [F-FX-05]
/// Ported: $TS apps/cli/test/effects.test.ts:77
/// "[F-FX-05] particles (DrawParticles) take the pictures of the package's folder"
#[test]
fn particles_take_the_pictures_of_the_packages_folder() {
    // Scenario: one green 4x4 particle in Snow/, covering the 4x4 picture
    let cli = Cli::new();
    let particles = json!({
        "$type": "ShareX.ImageEffectsLib.DrawParticles, ShareX.ImageEffectsLib", "Enabled": true,
        "ImageFolder": "%ShareXImageEffects%\\Snow", "ImageCount": 1
    });
    cli.write(
        "snow.sxie",
        sxie(
            &json!({ "Name": "Snow", "Effects": [particles] }),
            &[("Snow/flake.png", png(4, 4, 0, 255, 0))],
        ),
    );
    cli.write("in.png", png(4, 4, 255, 0, 0));
    cli.run(&["effects", "apply", "snow.sxie", "in.png", "out.png"])
        .exits(EXIT_OK);
    // The particle is as large as the picture, so it covers it wherever it lands
    assert_eq!(rgb_at(&cli, "out.png", 0), [0, 255, 0]);
}
