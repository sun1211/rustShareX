//! Where FFmpeg comes from: the download table per OS and CPU, the file name, checksum text and archive paths.
//!
//! Original: `FFmpegDownloader` (the original ships a fixed GitHub build). Ported from: `$TS packages/core/src/
//! services/ffmpeg-service.ts` (`ffmpegSourceFor`, `ffmpegFileName`) and `packages/node/src/ffmpeg-installer.ts`
//! (`checksumFrom`, `matchesBinaryPattern`). The source table is a `$TS` addition (X10), see the R8-01 handoff.

use sx_contracts::os::Os;

/// The CPU families the download table knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    /// 64-bit x86.
    X64,
    /// 64-bit ARM.
    Arm64,
    /// 32-bit x86.
    Ia32,
}

/// How a download is packed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveKind {
    /// A zip, unpacked in memory.
    Zip,
    /// A `tar.xz`, unpacked by the system `tar`.
    TarXz,
}

/// The checksum the publisher gives next to the archive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChecksumKind {
    /// SHA-256.
    Sha256,
    /// MD5 (the Linux static builds only publish this).
    Md5,
}

/// One downloadable FFmpeg build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FfmpegSource {
    /// Who publishes it.
    pub provider: &'static str,
    /// The archive.
    pub url: &'static str,
    /// Archive format.
    pub archive: ArchiveKind,
    /// The text file with the checksum, when the publisher has one.
    pub checksum_url: Option<String>,
    /// Which digest the checksum file holds.
    pub checksum: Option<ChecksumKind>,
    /// Where the binary sits inside the archive (`*` is one folder name).
    pub binary_pattern: &'static str,
    /// Download size shown in the prompt, in megabytes.
    pub size_mb: u32,
    /// The licence of the build, shown in the prompt.
    pub license: &'static str,
}

/// `ffmpeg.exe` on Windows, `ffmpeg` elsewhere.
pub fn ffmpeg_file_name(os: Os) -> &'static str {
    // Only Windows adds the extension
    match os {
        Os::Windows => "ffmpeg.exe",
        Os::Macos | Os::Linux => "ffmpeg",
    }
}

/// The download for this system; `None` when the table has no build (Windows ARM, 32-bit Linux).
pub fn source_for(os: Os, arch: Arch) -> Option<FfmpegSource> {
    // One row per supported system
    match (os, arch) {
        (Os::Windows, Arch::X64) => {
            let url = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";
            Some(FfmpegSource {
                provider: "gyan.dev",
                url,
                archive: ArchiveKind::Zip,
                checksum_url: Some(format!("{url}.sha256")),
                checksum: Some(ChecksumKind::Sha256),
                binary_pattern: "*/bin/ffmpeg.exe",
                size_mb: 100,
                license: "GPL v3",
            })
        }
        // evermeet.cx serves Intel builds that also run on Apple silicon; it publishes no checksum
        (Os::Macos, Arch::X64 | Arch::Arm64) => Some(FfmpegSource {
            provider: "evermeet.cx",
            url: "https://evermeet.cx/ffmpeg/getrelease/zip",
            archive: ArchiveKind::Zip,
            checksum_url: None,
            checksum: None,
            binary_pattern: "ffmpeg",
            size_mb: 25,
            license: "GPL v3",
        }),
        (Os::Linux, Arch::X64) => Some(linux_source(
            "https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-amd64-static.tar.xz",
        )),
        (Os::Linux, Arch::Arm64) => Some(linux_source(
            "https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-arm64-static.tar.xz",
        )),
        // Every other pair has no build
        (Os::Windows, Arch::Arm64 | Arch::Ia32) | (Os::Macos, Arch::Ia32) | (Os::Linux, Arch::Ia32) => None,
    }
}

/// The static Linux build at `url` (an md5 file sits next to it).
fn linux_source(url: &'static str) -> FfmpegSource {
    FfmpegSource {
        provider: "johnvansickle.com",
        url,
        archive: ArchiveKind::TarXz,
        checksum_url: Some(format!("{url}.md5")),
        checksum: Some(ChecksumKind::Md5),
        binary_pattern: "*/ffmpeg",
        size_mb: 40,
        license: "GPL v3",
    }
}

/// The digest in a checksum file: the first run of 32 to 64 hex digits, lower-cased. `None` when there is none.
pub fn checksum_from(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut start = 0;
    // Walk the text one maximal run of hex digits at a time
    while start < bytes.len() {
        // Skip characters that cannot start a digest
        if !bytes[start].is_ascii_hexdigit() {
            start += 1;
            continue;
        }
        // Extend over the whole run, so seventy digits are one too-long run and not a digest
        let mut end = start;
        // Walk to the end of the hex run
        while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
            end += 1;
        }
        // A word boundary on both sides: letters or digits next to the run make it part of a longer word
        let before_ok = start == 0 || !is_word_byte(bytes[start - 1]);
        let after_ok = end == bytes.len() || !is_word_byte(bytes[end]);
        // 32 hex digits is MD5, 64 is SHA-256
        if (32..=64).contains(&(end - start)) && before_ok && after_ok {
            return Some(text[start..end].to_ascii_lowercase());
        }
        start = end;
    }
    None
}

/// A byte of a "word" in the regex sense (`\w`).
fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Whether the archive path `relative` is the binary `pattern` names. `*` stands for exactly one folder name; the
/// whole path must match; backslashes count as slashes.
pub fn matches_binary_pattern(relative: &str, pattern: &str) -> bool {
    let path = relative.replace('\\', "/");
    let wanted: Vec<&str> = pattern.split('/').collect();
    let actual: Vec<&str> = path.split('/').collect();
    // A different depth can never match
    if wanted.len() != actual.len() {
        return false;
    }
    // Every part must be the star (any non-empty name) or equal
    wanted
        .iter()
        .zip(actual.iter())
        .all(|(w, a)| if *w == "*" { !a.is_empty() } else { w == a }) // `*` matches any non-empty part
}
