//! `cargo xtask package`: builds `target/package/ShareX.app` for the processor of this Mac: the app, the program for the browsers, the
//! speech program of the Studio, icon and licences, signed for this computer. A signature that other Macs accept needs the certificate of
//! the owner (card R9-12).
//!
//! Ported from: `$TS apps/desktop/electron-builder.yml`, `apps/desktop/build/mac`, `apps/desktop/scripts/verify-mac-signature.mjs`
//! (macOS app only; part of card R9-11).

use crate::whisper::{self, call};
use std::path::{Path, PathBuf};

/// The programs of the workspace that go into the app; the first one is the app.
const PROGRAMS: [&str; 2] = ["sharex-desktop", "sharex-native-host"];
/// Texts that travel with every copy.
const LICENCES: [&str; 2] = ["LICENSE", "NOTICE"];

/// Copies a file; the error names it.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::copy(from, to)
        .map(|_| ())
        .map_err(|error| format!("{}: {error}", from.display()))
}

/// `Info.plist` with the version in it.
fn info(template: &str, version: &str) -> String {
    template.replace("@VERSION@", version)
}

/// Puts the files of the app into the folder `app`; every file of `programs` becomes a program of it.
fn assemble(root: &Path, app: &Path, programs: &[PathBuf], version: &str) -> Result<(), String> {
    let contents = app.join("Contents");
    let folders = [contents.join("MacOS"), contents.join("Resources/licenses")];
    // A file of an older build must not stay in the app
    if app.exists() {
        std::fs::remove_dir_all(app).map_err(|error| error.to_string())?;
    }
    // Parents come along
    for folder in &folders {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    let [macos, licences] = folders;
    // The app finds the other programs beside itself
    for program in programs {
        copy(program, &macos.join(program.file_name().unwrap_or_default()))?;
    }
    // Under their own names
    for text in LICENCES {
        copy(&root.join(text), &licences.join(text))?;
    }
    let parts = root.join("packaging/macos");
    copy(&parts.join("icon.icns"), &contents.join("Resources/icon.icns"))?;
    let template = std::fs::read_to_string(parts.join("Info.plist")).map_err(|error| error.to_string())?;
    std::fs::write(contents.join("Info.plist"), info(&template, version)).map_err(|error| error.to_string())
}

/// Signs the programs inside first, then the app over them, and checks the result as macOS does at the start.
fn sign(root: &Path, app: &Path, programs: &[PathBuf]) -> Result<(), String> {
    let name = |path: &Path| path.to_string_lossy().into_owned();
    let whole = name(app);
    let hardened = ["--force", "--options", "runtime", "--sign", "-"];
    // The first program is the app itself, which is signed with the whole
    for program in programs.iter().skip(1) {
        let inside = app
            .join("Contents/MacOS")
            .join(program.file_name().unwrap_or_default());
        call("codesign", &[&hardened[..], &[&name(&inside)]].concat())?;
    }
    let rights = name(&root.join("packaging/macos/entitlements.plist"));
    call(
        "codesign",
        &[&hardened[..], &["--entitlements", &rights, &whole]].concat(),
    )?;
    call("codesign", &["--verify", "--deep", "--strict", &whole]).map(|_| ())
}

/// Runs the command.
pub fn run() -> Result<(), String> {
    // The other systems get installers of their own kind (card R9-11)
    if !cfg!(target_os = "macos") {
        return Err("only the macOS app can be packaged so far (card R9-11)".to_owned());
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let mut build = vec!["build", "--release"];
    // Each is a package of its own
    for program in PROGRAMS {
        build.extend(["-p", program]);
    }
    println!("xtask package: cargo {}", build.join(" "));
    call("cargo", &build)?;
    let release = target.join("release");
    let mut programs = PROGRAMS.map(|program| release.join(program)).to_vec();
    programs.push(whisper::build(&target, "release")?);
    let app = target.join("package/ShareX.app");
    assemble(&root, &app, &programs, env!("CARGO_PKG_VERSION"))?;
    sign(&root, &app, &programs)?;
    println!("xtask package: {}", app.display());
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// R9-11, macOS app: every part is where macOS and the app look for it, the version is in it, a file of an older build is gone, and
    /// a changed app does not pass the check of its signature. Covers: [F-RL-LK-13]
    #[cfg(target_os = "macos")]
    #[test]
    fn the_app_is_complete_and_signed() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let folder = std::env::temp_dir().join(format!("sx-package-{}", std::process::id()));
        let app = folder.join("ShareX.app");
        std::fs::create_dir_all(app.join("Contents/MacOS/old")).unwrap();
        // Any two programs do
        let programs = ["sharex-desktop", "whisper-cli"].map(|name| folder.join(name));
        // Programs of the system stand in for the built ones
        for program in &programs {
            std::fs::copy("/usr/bin/true", program).unwrap();
        }
        assemble(&root, &app, &programs, "1.2.3").unwrap();
        sign(&root, &app, &programs).unwrap();
        let plist = app.join("Contents/Info.plist").to_string_lossy().into_owned();
        let said = |key: &str| {
            let value = call("plutil", &["-extract", key, "raw", &plist]).unwrap();
            value.trim().to_owned()
        };
        // What macOS reads
        assert_eq!(said("CFBundleShortVersionString"), "1.2.3");
        assert_eq!(said("CFBundleExecutable"), "sharex-desktop");
        assert!(app.join("Contents/Resources/icon.icns").is_file());
        assert!(app.join("Contents/Resources/licenses/NOTICE").is_file());
        assert!(!app.join("Contents/MacOS/old").exists());
        let whole = app.to_string_lossy().into_owned();
        let rights = call("codesign", &["-d", "--entitlements", "-", "--xml", &whole]).unwrap();
        assert!(rights.contains("com.apple.security.device.camera"), "{rights}");
        std::fs::write(app.join("Contents/Resources/licenses/NOTICE"), "changed").unwrap();
        assert!(call("codesign", &["--verify", "--deep", "--strict", &whole]).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
