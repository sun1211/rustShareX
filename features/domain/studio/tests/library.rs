//! The library (plan v8 U-40, U-43 and U-44): recent projects and their pictures, the order, the folders, and removals with a way back,
//! over real files. Only the system's Trash is a folder of the test.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stderr, clippy::panic)]

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use sx_contracts::origin::Origin;
use sx_feature_studio::hub::StudioHub;
use sx_feature_studio::library_model::{Entry, MediaInfo, Shelf, Sort, compare, still_key};
use sx_feature_studio::{Studio, StudioState, StudioStatus};
use sx_kernel::KernelBuilder;
use sx_kernel::testing::{TestKernel, fake_platform};
use sx_platform::error::PlatformResult;
use sx_platform::fs::{DirEntry, FileStat, FileSystem};
use sx_platform::native::shell::files::NativeFileSystem;
use sx_platform::native::shell::process::NativeProcessRunner;

/// The real files with a Trash of their own, so that the Trash of the user stays as it is.
struct Disk {
    bin: PathBuf,
}

impl FileSystem for Disk {
    fn read(&self, path: &Path) -> PlatformResult<Vec<u8>> {
        NativeFileSystem.read(path)
    }
    fn write_atomic(&self, path: &Path, bytes: &[u8], keep_backup: bool) -> PlatformResult<()> {
        NativeFileSystem.write_atomic(path, bytes, keep_backup)
    }
    fn write_if_absent(&self, path: &Path, bytes: &[u8]) -> PlatformResult<bool> {
        NativeFileSystem.write_if_absent(path, bytes)
    }
    fn append(&self, path: &Path, bytes: &[u8]) -> PlatformResult<()> {
        NativeFileSystem.append(path, bytes)
    }
    fn copy(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        NativeFileSystem.copy(from, to)
    }
    fn list(&self, path: &Path) -> PlatformResult<Vec<DirEntry>> {
        NativeFileSystem.list(path)
    }
    fn stat(&self, path: &Path) -> PlatformResult<FileStat> {
        NativeFileSystem.stat(path)
    }
    fn rename(&self, from: &Path, to: &Path) -> PlatformResult<()> {
        NativeFileSystem.rename(from, to)
    }
    fn delete(&self, path: &Path) -> PlatformResult<()> {
        NativeFileSystem.delete(path)
    }
    fn trash(&self, path: &Path) -> PlatformResult<()> {
        NativeFileSystem.rename(path, &self.bin.join(path.file_name().unwrap()))
    }
    fn create_dir_all(&self, path: &Path) -> PlatformResult<()> {
        NativeFileSystem.create_dir_all(path)
    }
    fn free_space(&self, path: &Path) -> PlatformResult<u64> {
        NativeFileSystem.free_space(path)
    }
}

struct Rig {
    k: TestKernel,
    hub: Arc<StudioHub>,
    /// The personal folder.
    folder: PathBuf,
}

/// The feature over a folder of its own; `start` again reads what the last one kept.
fn start(folder: &Path, ffmpeg: Option<&'static str>) -> Rig {
    // Like a computer that has them already
    for one in ["bin", "takes", "StudioProjects"] {
        std::fs::create_dir_all(folder.join(one)).unwrap();
    }
    let disk = Arc::new(Disk {
        bin: folder.join("bin"),
    });
    let find = Arc::new(move |_: Option<&str>| ffmpeg.map(str::to_owned));
    let hub = StudioHub::new(Arc::new(NativeProcessRunner), disk, find);
    let studio = Studio::new(Arc::clone(&hub))
        .with_personal_folder(folder)
        .with_recordings(folder.join("takes"));
    let k = TestKernel::with(KernelBuilder::new().add(studio))
        .platform(fake_platform())
        .start()
        .unwrap();
    Rig {
        k,
        hub,
        folder: folder.to_path_buf(),
    }
}

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("sx-studio-library-{}-{name}", std::process::id()))
}

/// Real FFmpeg, from one of its usual places.
fn find_ffmpeg() -> Option<&'static str> {
    let places = [
        "/opt/homebrew/bin/ffmpeg",
        "/usr/local/bin/ffmpeg",
        "/usr/bin/ffmpeg",
    ];
    let found = places.into_iter().find(|path| Path::new(path).is_file());
    // The skip must be visible in the log
    if found.is_none() {
        eprintln!("skipped: no FFmpeg installed");
    }
    found
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/studio")
        .join(name)
}

impl Rig {
    fn run(&mut self, id: &str, params: Value) {
        self.k.dispatch_as(Origin::Ui, id, params).unwrap();
        self.k.settle().unwrap();
    }

    fn state(&self) -> StudioState {
        self.k.view().get::<StudioState>().unwrap().clone()
    }

    /// The names in a folder below the personal one, hidden ones too.
    fn names(&self, folder: &str) -> Vec<String> {
        let listed = std::fs::read_dir(self.folder.join(folder)).map(|files| {
            files
                .map(|file| file.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        });
        let mut names: Vec<String> = listed.unwrap_or_default();
        // The system lists them in any order
        names.sort();
        names
    }
}

/// U-U40-1: a 17th project pushes the oldest out. Covers: [F-RL-AP-03]
#[test]
fn a_seventeenth_project_drops_the_oldest() {
    let mut shelf = Shelf::default();
    // One after the other
    for number in 1..=17 {
        shelf.remember(&format!("/{number}.sxstudio"));
    }
    let expected: Vec<String> = (2..=17)
        .rev()
        .map(|number| format!("/{number}.sxstudio"))
        .collect();
    assert_eq!(shelf.recent, expected);
}

/// U-U40-2 and IT-U40-3: a project that is opened again comes first, also after a restart; its picture is beside it after a save and shows
/// what the preview shows. Covers: [F-RL-AP-03]
#[test]
fn recent_projects_have_the_picture_of_the_preview() {
    // Nothing to test without FFmpeg
    let Some(ffmpeg) = find_ffmpeg() else { return };
    let folder = folder("recent");
    let mut r = start(&folder, Some(ffmpeg));
    std::fs::copy(fixture("screen-720p30-10s.mkv"), folder.join("take.mkv")).unwrap();
    let paths = ["a", "b"].map(|name| {
        let project = json!({ "version": 1, "projectId": name, "videoPath": "take.mkv", "editor": {} });
        let path = folder.join(format!("{name}.sxstudio"));
        std::fs::write(&path, project.to_string()).unwrap();
        path.to_string_lossy().into_owned()
    });
    let [a, b] = &paths;
    // `a` is opened twice
    for path in [a, b, a] {
        r.run("studio.open", json!({ "path": path }));
        assert_eq!(r.state().status, StudioStatus::Ready);
    }
    assert_eq!(r.state().library.shelf.recent, [a.clone(), b.clone()]);
    r.run("studio.edit", json!({ "op": "splitClip", "at": 4000 }));
    r.run("studio.save", json!({}));
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    // The preview is drawn by a thread of its own
    while r.hub.preview().is_none() {
        assert!(std::time::Instant::now() < deadline, "no preview");
        std::thread::sleep(Duration::from_millis(5));
    }
    r.k.advance(Duration::from_secs(3)).unwrap();
    r.k.settle().unwrap();
    let stored = std::fs::read(folder.join("a.preview.png")).unwrap();
    let stored = sx_codecs::decode_image_raw(&stored).unwrap();
    let shown = r.hub.preview().unwrap().picture;
    assert_eq!(stored.width().max(stored.height()), 640);
    // The mean colour of each of 8 x 8 parts of both pictures
    let means = |picture: &sx_raster::RgbaImage| -> Vec<f64> {
        let (width, height) = (picture.width() as usize, picture.height() as usize);
        let mut sums = vec![(0.0, 0.0); 64 * 3];
        // Every pixel belongs to one part
        for (index, pixel) in picture.data().as_chunks::<4>().0.iter().enumerate() {
            let part = (index / width * 8 / height) * 8 + index % width * 8 / width;
            // Red, green and blue
            for (channel, value) in pixel.iter().take(3).enumerate() {
                let sum = &mut sums[part * 3 + channel];
                *sum = (sum.0 + f64::from(*value), sum.1 + 1.0);
            }
        }
        sums.iter().map(|(sum, count)| sum / count).collect()
    };
    let (stored, shown) = (means(&stored), means(&shown));
    let most = stored
        .iter()
        .zip(&shown)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max);
    assert!(most < 3.0, "a part differs by {most}");
    // The picture is not one flat colour, or any other flat one would do
    assert!(shown.iter().copied().fold(0.0, f64::max) - shown.iter().copied().fold(255.0, f64::min) > 40.0);
    drop(r);
    let mut r = start(&folder, Some(ffmpeg));
    r.run("studio.open", json!({}));
    assert_eq!(r.state().library.shelf.recent, [a.clone(), b.clone()]);
}

/// U-U43-1: every order in both directions; equal ones by the last change; what is unknown stays last in both. Covers: [F-RL-AP-04]
#[test]
fn every_order_goes_both_ways() {
    let entry = |name: &str, updated_ms, duration_ms, has_audio| Entry {
        path: format!("/{name}"),
        name: name.to_owned(),
        updated_ms,
        info: MediaInfo {
            duration_ms,
            has_audio,
        },
        ..Entry::default()
    };
    let entries = [
        entry("beta", 30, Some(5000), Some(false)),
        entry("Alpha", 10, Some(9000), Some(true)),
        entry("gamma", 20, None, None),
    ];
    let order = |sort, descending| {
        let mut sorted = entries.clone();
        sorted.sort_by(|a, b| compare(a, b, sort, descending));
        sorted
            .map(|entry| entry.name.chars().next().unwrap())
            .iter()
            .collect::<String>()
    };
    // Order, ascending, descending
    for (sort, up, down) in [
        (Sort::Recent, "Agb", "bgA"),
        (Sort::Created, "Agb", "bgA"),
        (Sort::Name, "Abg", "gbA"),
        (Sort::Duration, "bAg", "Abg"),
        (Sort::Audio, "bAg", "Abg"),
    ] {
        assert_eq!(
            (order(sort, false).as_str(), order(sort, true).as_str()),
            (up, down),
            "{sort:?}"
        );
    }
    let usual = [
        Sort::Recent,
        Sort::Created,
        Sort::Name,
        Sort::Duration,
        Sort::Audio,
    ]
    .map(Sort::is_descending);
    assert_eq!(usual, [true, true, false, true, true]);
}

/// U-U43-2: folders, their colours and what is in them are there after a restart; a project is in one folder at most, and a deleted folder
/// leaves the projects alone. Covers: [F-RL-AP-04]
#[test]
fn folders_are_kept() {
    let folder = folder("folders");
    let mut r = start(&folder, None);
    r.run("studio.open", json!({}));
    // An empty name makes no folder
    for name in ["Work", "Home", "  "] {
        r.run("studio.folder", json!({ "op": "add", "name": name }));
    }
    let ids: Vec<String> = r
        .state()
        .library
        .shelf
        .folders
        .iter()
        .map(|one| one.id.clone())
        .collect();
    // The empty name is not among them
    let [work, home] = ids.as_slice() else {
        panic!("{ids:?}")
    };
    let path = folder.join("StudioProjects/trip.sxstudio");
    std::fs::write(
        &path,
        json!({ "version": 1, "projectId": "t", "videoPath": "x.mkv", "editor": {} }).to_string(),
    )
    .unwrap();
    r.run(
        "studio.folder",
        json!({ "op": "assign", "path": path, "id": work }),
    );
    r.run(
        "studio.folder",
        json!({ "op": "assign", "path": path, "id": home }),
    );
    r.run(
        "studio.folder",
        json!({ "op": "color", "id": home, "color": "#70ad8a" }),
    );
    // The next start reads the files
    drop(r);
    let mut r = start(&folder, None);
    r.run("studio.open", json!({}));
    let shown = |r: &Rig| -> Vec<(String, String, usize)> {
        let state = r.state();
        let folders = state.library.shelf.folders.iter();
        folders
            .map(|one| (one.name.clone(), one.color.clone(), one.paths.len()))
            .collect()
    };
    let row = |name: &str, color: &str, count| (name.to_owned(), color.to_owned(), count);
    assert_eq!(shown(&r), [row("Work", "#929292", 0), row("Home", "#70ad8a", 1)]);
    r.run("studio.folder", json!({ "op": "delete", "id": home }));
    assert_eq!(shown(&r), [row("Work", "#929292", 0)]);
    assert!(path.is_file());
    let names: Vec<String> = r
        .state()
        .library
        .entries
        .iter()
        .map(|one| one.name.clone())
        .collect();
    assert_eq!(names, ["trip"]);
}

/// U-U44-1: a file that was changed, or another file, gets another still. Covers: [F-RL-AP-05]
#[test]
fn a_changed_recording_gets_a_new_still() {
    let key = still_key("/a.mkv", 1, 2);
    assert_eq!(key, still_key("/a.mkv", 1, 2));
    // Time, size and path
    for other in [
        still_key("/a.mkv", 9, 2),
        still_key("/a.mkv", 1, 9),
        still_key("/b.mkv", 1, 2),
    ] {
        assert_ne!(key, other);
    }
}

/// U-U44-2: a removed recording is set aside with the files that belong to it and no others, comes back with Undo, and goes to the Trash with
/// the next removal or when the app ends. Nothing is deleted. Covers: [F-RL-AP-05]
#[test]
fn removed_recordings_can_be_taken_back() {
    let folder = folder("removed");
    let mut r = start(&folder, None);
    let files = [
        "one.mkv",
        "one.session.json",
        "one.webcam.mkv",
        "one-2.mkv",
        "two.mkv",
    ];
    // Each file holds its own name
    for name in files {
        // A session is read, the others are not
        let text = if name.ends_with("json") {
            json!({ "version": 2, "videoFileName": "one.mkv" }).to_string()
        } else {
            name.to_owned()
        };
        std::fs::write(folder.join("takes").join(name), text).unwrap();
    }
    r.run("studio.open", json!({}));
    let mut listed: Vec<String> = r
        .state()
        .library
        .entries
        .iter()
        .map(|one| one.name.clone())
        .collect();
    listed.sort();
    // The camera is a part of its recording
    assert_eq!(listed, ["one-2.mkv", "one.mkv", "two.mkv"]);
    let remove = |r: &mut Rig, name: &str| {
        let video = r.folder.join("takes").join(name);
        r.run("studio.library_remove", json!({ "videos": [video] }));
    };
    remove(&mut r, "one.mkv");
    assert_eq!(r.names("takes"), [".removed", "one-2.mkv", "two.mkv"]);
    assert!(r.state().library.can_restore);
    r.run("studio.library_restore", json!({}));
    let mut all = files.map(str::to_owned).to_vec();
    all.push(".removed".to_owned());
    all.sort();
    assert_eq!(r.names("takes"), all);
    assert_eq!(
        std::fs::read_to_string(folder.join("takes/one.mkv")).unwrap(),
        "one.mkv"
    );
    assert!(!r.state().library.can_restore);
    remove(&mut r, "one.mkv");
    assert!(r.names("bin").is_empty());
    remove(&mut r, "two.mkv");
    // The first removal is in the Trash now, the second one still waits
    assert_eq!(r.names("bin"), ["one.mkv", "one.session.json", "one.webcam.mkv"]);
    assert_eq!(r.names("takes/.removed"), ["two.mkv"]);
    r.run("studio.library_empty", json!({}));
    assert_eq!(
        r.names("bin"),
        ["one.mkv", "one.session.json", "one.webcam.mkv", "two.mkv"]
    );
    // A file that is not in the list cannot be removed
    remove(&mut r, "../StudioLibrary.json");
    assert!(folder.join("StudioLibrary.json").is_file());
}

/// Undo never writes over a file that took the place meanwhile. Covers: [F-RL-AP-05]
#[test]
fn undo_keeps_a_new_file_of_the_same_name() {
    let folder = folder("taken");
    let mut r = start(&folder, None);
    let video = folder.join("takes/one.mkv");
    std::fs::write(&video, "old").unwrap();
    r.run("studio.open", json!({}));
    r.run("studio.library_remove", json!({ "videos": [video] }));
    // Another recording takes the name
    std::fs::write(&video, "new").unwrap();
    r.run("studio.library_restore", json!({}));
    assert_eq!(std::fs::read_to_string(&video).unwrap(), "new");
    assert_eq!(
        std::fs::read_to_string(folder.join("takes/.removed/one.mkv")).unwrap(),
        "old"
    );
    assert_eq!(r.state().notice, Some("studio-clips-not-moved"));
}
