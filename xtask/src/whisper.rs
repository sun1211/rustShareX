//! `cargo xtask whisper [profile]`: builds the speech program of the Studio from its pinned source and puts it beside the app in
//! `target/<profile>` (`release` when none is given). For macOS only: whisper.cpp publishes no program for it. Needs `git`, `cmake` and
//! the command line tools of Xcode.
//!
//! Original: none (deviation X19, plan v8 U-37, owner's answer to Q-WHISPER-MAC).

use std::path::{Path, PathBuf};
use std::process::Command;

/// Where the source is.
const SOURCE: &str = "https://github.com/ggml-org/whisper.cpp";
/// Version 1.9.6, the same as the published programs of the other systems (`program_for` in the Studio). Git checks what it gets
/// against this number.
const COMMIT: &str = "96ec4d9823e9d0211944172da35f9f29134af990";
/// Name of the program.
const PROGRAM: &str = "whisper-cli";
/// The oldest macOS the app runs on (convention §1).
const OLDEST_MACOS: &str = "12.0";

/// Settings of the build: one file that needs nothing but macOS and runs on every Mac of its processor family.
fn settings() -> Vec<String> {
    [
        "CMAKE_BUILD_TYPE=Release",
        &format!("CMAKE_OSX_DEPLOYMENT_TARGET={OLDEST_MACOS}"),
        "BUILD_SHARED_LIBS=OFF",
        // Otherwise it uses instructions that only the processor of this computer may have
        "GGML_NATIVE=OFF",
        // Would need a library from Homebrew
        "GGML_OPENMP=OFF",
        "WHISPER_BUILD_TESTS=OFF",
        "WHISPER_BUILD_SERVER=OFF",
    ]
    .iter()
    .map(|setting| format!("-D{setting}"))
    .collect()
}

/// Runs a program and gives what it printed.
pub fn call(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program).args(args).output();
    // Most likely it is not installed
    let output = output.map_err(|error| format!("{program} is needed and could not be started: {error}"))?;
    // Its own words say why
    if !output.status.success() {
        let words = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{program} {} failed: {words}", args.join(" ")));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The libraries in the answer of `otool -L` that are not part of macOS.
fn foreign_libraries(listing: &str) -> Vec<String> {
    listing
        .lines()
        // The first line names the file itself
        .skip(1)
        .filter_map(|line| line.split_whitespace().next())
        .filter(|path| !path.starts_with("/usr/lib/") && !path.starts_with("/System/Library/"))
        .map(str::to_owned)
        .collect()
}

/// Gets the pinned source into `folder`.
fn fetch(folder: &str) -> Result<(), String> {
    call("git", &["init", "--quiet", folder])?;
    // Nothing to download when an earlier run has it
    if call("git", &["-C", folder, "cat-file", "-e", COMMIT]).is_err() {
        call(
            "git",
            &["-C", folder, "fetch", "--quiet", "--depth", "1", SOURCE, COMMIT],
        )?;
    }
    call("git", &["-C", folder, "checkout", "--quiet", "--force", COMMIT])?;
    Ok(())
}

/// Builds the program and puts it into `target/<profile>`.
pub fn build(target: &Path, profile: &str) -> Result<PathBuf, String> {
    // Said before the download and not after it
    call("cmake", &["--version"])?;
    let source = target.join("whisper/source").to_string_lossy().into_owned();
    let made = target.join("whisper/build").to_string_lossy().into_owned();
    fetch(&source)?;
    let settings = settings();
    let mut args = vec!["-S", &source, "-B", &made];
    args.extend(settings.iter().map(String::as_str));
    call("cmake", &args)?;
    call("cmake", &["--build", &made, "--target", PROGRAM, "--parallel"])?;
    let program = target.join("whisper/build/bin").join(PROGRAM);
    let built = program.to_string_lossy().into_owned();
    let foreign = foreign_libraries(&call("otool", &["-L", &built])?);
    // It would start here and on no other Mac
    if !foreign.is_empty() {
        return Err(format!(
            "{PROGRAM} needs libraries that are not part of macOS: {}",
            foreign.join(", ")
        ));
    }
    let folder = target.join(profile);
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let place = folder.join(PROGRAM);
    let placed = place.to_string_lossy().into_owned();
    call("strip", &["-o", &placed, &built])?;
    // Without the names the old signature is wrong; the release signs again with the certificate of the owner
    call("codesign", &["--force", "--sign", "-", &placed])?;
    Ok(place)
}

/// Runs the command.
pub fn run(args: &[String]) -> Result<(), String> {
    // The app downloads the published program on the other systems
    if !cfg!(target_os = "macos") {
        return Err("only macOS needs this; the app downloads the program on the other systems".to_owned());
    }
    let profile = args.first().map_or("release", String::as_str);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let place = build(&target, profile)?;
    let size = std::fs::metadata(&place)
        .map_err(|error| error.to_string())?
        .len();
    println!("xtask whisper: {} ({size} bytes)", place.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// U-37: a library from Homebrew is found, those of macOS are not reported. Covers: [F-RL-LK-13]
    #[test]
    fn a_library_from_homebrew_is_foreign() {
        let listing = "/x/whisper-cli:\n\t/usr/lib/libSystem.B.dylib (compatibility version 1.0.0)\n\
            \t/System/Library/Frameworks/Metal.framework/Versions/A/Metal (compatibility version 1.0.0)\n\
            \t/opt/homebrew/opt/libomp/lib/libomp.dylib (compatibility version 5.0.0)\n\
            \t@rpath/libggml.dylib (compatibility version 0.0.0)\n";
        let foreign = foreign_libraries(listing);
        assert_eq!(
            foreign,
            [
                "/opt/homebrew/opt/libomp/lib/libomp.dylib",
                "@rpath/libggml.dylib"
            ]
        );
    }

    /// U-37: a missing tool is named, so that nobody ships an app without the program by mistake. Covers: [F-RL-LK-13]
    #[test]
    fn a_missing_tool_is_named() {
        let said = call("no-such-cmake", &["--version"]).err().unwrap_or_default();
        assert!(said.starts_with("no-such-cmake is needed"), "{said}");
    }
}
