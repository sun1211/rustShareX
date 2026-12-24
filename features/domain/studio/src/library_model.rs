//! The library as data: what the projects folder and the recordings folder hold, its order, its folders, and removals that can be taken
//! back. No window and no kernel here.
//!
//! Original: none (deviation X19, plan v8 U-40, U-43 and U-44; order, colours and the folder model cited from `$RL`
//! `dashboard/librarySort.ts:31-52` and `dashboard/useProjectFolders.ts:4-41`).

use crate::kept::Stored;
use crate::open::{display_name, is_project, read_project};
use crate::timeline_model::total_of;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use sx_cursor_telemetry::telemetry_path;
use sx_platform::fs::FileSystem;

/// The colours a folder can have.
pub const COLORS: [&str; 6] = ["#929292", "#de85ac", "#d6ad58", "#70ad8a", "#759bd2", "#a68ccc"];
/// How many projects are remembered (`$RL` `electron/ipc/constants.ts:9`).
pub const RECENT: usize = 16;
/// The end of the name of a project's picture (`$RL` `electron/ipc/constants.ts:5`).
const PREVIEW: &str = ".preview.png";
/// Videos a recording folder can hold.
const VIDEOS: [&str; 4] = ["mkv", "mp4", "mov", "webm"];
/// The end of the name of a recording's description.
const SESSION: &str = ".session.json";
/// The end of the name of the camera's file.
const CAMERA: &str = ".webcam.mkv";
/// Where removed files wait, beside where they were, so that nothing is copied.
const REMOVED: &str = ".removed";

/// The order of the library.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    /// Edited last.
    #[default]
    Recent,
    /// Made last.
    Created,
    /// By name.
    Name,
    /// By length.
    Duration,
    /// With or without sound.
    Audio,
}

impl Sort {
    /// Whether the largest comes first until the user turns it round.
    pub fn is_descending(self) -> bool {
        self != Self::Name
    }
}

/// What is known about a video only after it was read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MediaInfo {
    /// Its length.
    pub duration_ms: Option<i64>,
    /// It has sound.
    pub has_audio: Option<bool>,
}

/// A project or a recording.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// What `studio.open` takes.
    pub path: String,
    /// The video of a recording, which is what is shown and removed.
    pub video: String,
    /// The name; a recording shows its whole file name.
    pub name: String,
    /// It was changed last, in milliseconds since 1970.
    pub updated_ms: u64,
    /// Bytes of the file.
    pub size: u64,
    /// A recording, not a project.
    pub raw: bool,
    /// What the file itself says.
    pub info: MediaInfo,
}

/// Compares two entries; equal ones are in the order edited last, name, path. What is not known comes last in both directions.
pub fn compare(a: &Entry, b: &Entry, sort: Sort, descending: bool) -> Ordering {
    let recent = || {
        b.updated_ms
            .cmp(&a.updated_ms)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.path.cmp(&b.path))
    };
    // The direction turns only what is known
    let turned = |order: Ordering| if descending { order.reverse() } else { order };
    // An unknown value has no place in the order
    let known = |a: Option<i64>, b: Option<i64>| match (a, b) {
        (Some(a), Some(b)) => turned(a.cmp(&b)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };
    // One value each
    let order = match sort {
        // The file system does not say when a file was made, so the last change stands for it
        Sort::Recent | Sort::Created => turned(a.updated_ms.cmp(&b.updated_ms)),
        Sort::Name => turned(a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        Sort::Duration => known(a.info.duration_ms, b.info.duration_ms),
        Sort::Audio => known(a.info.has_audio.map(i64::from), b.info.has_audio.map(i64::from)),
    };
    order.then_with(recent)
}

/// A folder of the library. The files stay where they are.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// One of [`COLORS`].
    pub color: String,
    /// The projects in it.
    pub paths: Vec<String>,
}

/// A removed file and where it waits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Staged {
    /// Where it was.
    pub from: String,
    /// Where it is.
    pub to: String,
}

/// What is kept about the library.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Shelf {
    /// The folders.
    pub folders: Vec<Folder>,
    /// The projects opened or saved last, the newest first.
    pub recent: Vec<String>,
    /// The order.
    pub sort: Sort,
    /// The largest comes first.
    pub descending: bool,
    /// Removed files that can still be taken back.
    pub staged: Vec<Staged>,
}

/// A change of the folders.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum FolderOp {
    /// A new one with the next colour.
    Add {
        /// Its name.
        name: String,
    },
    /// Another colour.
    Color {
        /// Which one.
        id: String,
        /// One of [`COLORS`].
        color: String,
    },
    /// It goes; its projects stay.
    Delete {
        /// Which one.
        id: String,
    },
    /// Puts a project into it, or with `None` into no folder.
    Assign {
        /// The project.
        path: String,
        /// Which one.
        id: Option<String>,
    },
}

impl Shelf {
    /// The projects before anything was chosen.
    fn first() -> Self {
        Self {
            descending: Sort::default().is_descending(),
            ..Self::default()
        }
    }

    /// Puts a project in front of the recent ones.
    pub fn remember(&mut self, path: &str) {
        self.recent.retain(|one| one != path);
        self.recent.insert(0, path.to_owned());
        self.recent.truncate(RECENT);
    }

    /// Changes the folders; answers whether anything changed.
    pub fn edit(&mut self, op: FolderOp) -> bool {
        let before = self.folders.clone();
        // One change each
        match op {
            FolderOp::Add { name } => self.add(name.trim()),
            FolderOp::Color { id, color } => {
                let folder = self.folders.iter_mut().find(|folder| folder.id == id);
                // Only the colours of the picker
                if let Some(folder) = folder.filter(|_| COLORS.contains(&color.as_str())) {
                    folder.color = color;
                }
            }
            FolderOp::Delete { id } => self.folders.retain(|folder| folder.id != id),
            FolderOp::Assign { path, id } => {
                // A project is in one folder at most
                for folder in &mut self.folders {
                    folder.paths.retain(|one| *one != path);
                    // The wanted one gets it, the others lose it
                    if Some(&folder.id) == id.as_ref() {
                        folder.paths.push(path.clone());
                    }
                }
            }
        }
        self.folders != before
    }

    /// A folder called `name`, unless that is empty.
    fn add(&mut self, name: &str) {
        // Nobody could tell it from the others
        if name.is_empty() {
            return;
        }
        let numbers = self
            .folders
            .iter()
            .filter_map(|folder| folder.id.parse::<u64>().ok());
        let id = numbers.max().unwrap_or_default() + 1;
        let color = COLORS
            .get(self.folders.len() % COLORS.len())
            .copied()
            .unwrap_or("#929292");
        self.folders.push(Folder {
            id: id.to_string(),
            name: name.to_owned(),
            color: color.to_owned(),
            paths: Vec::new(),
        });
    }
}

impl Stored for Shelf {
    fn read(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_else(|_| Self::first())
    }

    fn text(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    fn first() -> Self {
        Self::first()
    }
}

/// The picture of the project at `path`.
pub fn preview_path(path: &str) -> PathBuf {
    Path::new(path).with_file_name(format!("{}{PREVIEW}", display_name(path)))
}

/// `path` as text.
fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The entry of the project at `path`; `None` when it is not there.
fn read_entry(fs: &dyn FileSystem, path: &Path) -> Option<Entry> {
    let stat = fs.stat(path).ok()?;
    let path = text(path);
    // A project that cannot be read is still shown; opening it says why
    let project = read_project(fs, &path).unwrap_or_default();
    let length = total_of(&project.editor, project.source_ms);
    let has_sound = project
        .editor
        .audio
        .iter()
        .any(|sound| sound.volume > 0.0 && sound.end_ms > sound.start_ms);
    Some(Entry {
        name: display_name(&path),
        video: project.video_path,
        updated_ms: stat.modified_ms,
        size: stat.size,
        raw: false,
        info: MediaInfo {
            duration_ms: Some(length).filter(|length| *length > 0),
            has_audio: has_sound.then_some(true),
        },
        path,
    })
}

/// The projects in `folder` and the ones that were opened elsewhere.
pub fn scan_projects(fs: &dyn FileSystem, folder: &Path, recent: &[String]) -> Vec<Entry> {
    let listed = fs.list(folder).unwrap_or_default();
    let mut paths: Vec<PathBuf> = listed
        .into_iter()
        .filter(|file| !file.is_dir && is_project(&file.name))
        .map(|file| folder.join(file.name))
        .chain(recent.iter().map(PathBuf::from))
        .collect();
    // One that is in both lists is shown once
    paths.sort();
    paths.dedup();
    paths.iter().filter_map(|path| read_entry(fs, path)).collect()
}

/// The videos in one folder.
fn scan_folder(fs: &dyn FileSystem, folder: &Path, out: &mut Vec<Entry>) {
    let files = fs.list(folder).unwrap_or_default();
    // A video with a description is opened by that
    for file in files.iter().filter(|file| !file.is_dir) {
        let path = folder.join(&file.name);
        let ending = path.extension().map(|one| one.to_string_lossy().to_lowercase());
        let is_video = ending.is_some_and(|one| VIDEOS.contains(&one.as_str()));
        // The picture of the camera belongs to a recording and is none itself
        let is_camera = file.name.ends_with(CAMERA);
        let stat = (is_video && !is_camera).then(|| fs.stat(&path).ok()).flatten();
        // Another kind of file, or one that has just gone
        let Some(stat) = stat else {
            continue;
        };
        let session = format!("{}{SESSION}", display_name(&file.name));
        let opened = files
            .iter()
            .find(|one| one.name == session)
            .map_or_else(|| path.clone(), |one| folder.join(&one.name));
        out.push(Entry {
            path: text(&opened),
            video: text(&path),
            name: file.name.clone(),
            updated_ms: stat.modified_ms,
            size: stat.size,
            raw: true,
            info: MediaInfo::default(),
        });
    }
}

/// The recordings in `folder` and in the folders of the months below it.
pub fn scan_recordings(fs: &dyn FileSystem, folder: &Path) -> Vec<Entry> {
    let mut out = Vec::new();
    scan_folder(fs, folder, &mut out);
    let below = fs.list(folder).unwrap_or_default();
    // Hidden folders hold what was removed
    for one in below
        .iter()
        .filter(|one| one.is_dir && !one.name.starts_with('.'))
    {
        scan_folder(fs, &folder.join(&one.name), &mut out);
    }
    out
}

/// The files that belong to the recording `video` and are there: the video, its description, its pointer and its camera. Nothing else, or
/// another recording with a similar name would go too.
fn files_of(fs: &dyn FileSystem, video: &Path) -> Vec<PathBuf> {
    let pointer = PathBuf::from(telemetry_path(&text(video)));
    let around = ["session.json", "webcam.mkv"].map(|end| video.with_extension(end));
    std::iter::once(video.to_path_buf())
        .chain(around)
        .chain(std::iter::once(pointer))
        .filter(|file| fs.stat(file).is_ok())
        .collect()
}

/// Moves the recordings aside. Answers what was moved; a file that cannot be moved stays where it is and is told by `false`.
pub fn stage(fs: &dyn FileSystem, videos: &[String]) -> (Vec<Staged>, bool) {
    let mut staged = Vec::new();
    let mut whole = true;
    // Every file on its own disk, so that a move copies nothing
    for file in videos.iter().flat_map(|video| files_of(fs, Path::new(video))) {
        let folder = file.with_file_name(REMOVED);
        let to = folder.join(file.file_name().unwrap_or_default());
        let moved = fs.create_dir_all(&folder).and_then(|()| fs.rename(&file, &to));
        // The others can still go
        if moved.is_ok() {
            staged.push(Staged {
                from: text(&file),
                to: text(&to),
            });
        } else {
            whole = false;
        }
    }
    (staged, whole)
}

/// Moves the files back. Answers what is still aside: a file whose place was taken meanwhile, which is never written over.
pub fn restore(fs: &dyn FileSystem, staged: Vec<Staged>) -> Vec<Staged> {
    staged
        .into_iter()
        .filter(|one| {
            let from = Path::new(&one.from);
            fs.stat(from).is_ok() || fs.rename(Path::new(&one.to), from).is_err()
        })
        .collect()
}

/// Sends the files to the system's Trash. Answers what could not go there; it stays aside and is never deleted.
pub fn discard(fs: &dyn FileSystem, staged: Vec<Staged>) -> Vec<Staged> {
    staged
        .into_iter()
        .filter(|one| {
            let to = Path::new(&one.to);
            // One that is gone already needs nothing
            fs.stat(to).is_ok() && fs.trash(to).is_err()
        })
        .collect()
}

/// The name of the still of `entry` in the cache: another file, another change or another size is another still.
pub fn still_key(path: &str, updated_ms: u64, size: u64) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    (path, updated_ms, size).hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Which entries are wanted.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wanted<'a> {
    /// Recordings instead of projects.
    pub raw: bool,
    /// Only the projects of this folder.
    pub folder: Option<&'a str>,
    /// Only names with this text.
    pub query: &'a str,
    /// Only what was changed since then.
    pub since_ms: u64,
}

/// The wanted entries in the order of the shelf.
pub fn select_entries(
    entries: impl Iterator<Item = Entry>,
    shelf: &Shelf,
    wanted: &Wanted<'_>,
) -> Vec<Entry> {
    let query = wanted.query.trim().to_lowercase();
    let folder = wanted
        .folder
        .and_then(|id| shelf.folders.iter().find(|folder| folder.id == id));
    let mut chosen: Vec<Entry> = entries
        .filter(|entry| entry.raw == wanted.raw && entry.updated_ms >= wanted.since_ms)
        .filter(|entry| entry.name.to_lowercase().contains(&query))
        .filter(|entry| folder.is_none_or(|folder| folder.paths.contains(&entry.path)))
        .collect();
    // The rest is in the order the user has chosen
    chosen.sort_by(|a, b| compare(a, b, shelf.sort, shelf.descending));
    chosen
}
