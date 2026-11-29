//! Contract suites for `FileSystem` and `FileWatcher`.

use crate::error::PlatformError;
use crate::fs::{FileSystem, FileWatcher, WatchEvent, WatchKind, WatchSpec};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// `root` is a fresh absolute directory the implementation may use freely.
pub fn file_system(fs: &dyn FileSystem, root: &Path) {
    let at = |rel: &str| -> PathBuf { root.join(rel) };

    // writes with missing parents, reads bytes back
    let path = at("a/b/f.txt");
    fs.write_atomic(&path, "héllo".as_bytes(), false).unwrap();
    assert_eq!(fs.read(&path).unwrap(), "héllo".as_bytes());
    assert_eq!(fs.read(&path).unwrap().len(), 6);

    // stat distinguishes files, directories and missing paths
    fs.write_atomic(&at("d/f.bin"), &[1, 2, 3], false).unwrap();
    let file = fs.stat(&at("d/f.bin")).unwrap();
    assert!(!file.is_dir && file.size == 3);
    assert!(fs.stat(&at("d")).unwrap().is_dir);
    assert!(matches!(fs.stat(&at("missing")), Err(PlatformError::NotFound(_))));

    // lists a directory, sorted, with the directory flag
    fs.write_atomic(&at("x/one.txt"), b"1", false).unwrap();
    fs.create_dir_all(&at("x/sub")).unwrap();
    let names: Vec<String> = fs
        .list(&at("x"))
        .unwrap()
        .iter()
        .map(|e| format!("{}:{}", e.name, e.is_dir))
        .collect();
    assert_eq!(names, ["one.txt:false", "sub:true"]);
    assert!(fs.list(&at("nope")).is_err());

    // write_if_absent creates a missing file and leaves an existing one untouched
    let once = at("n/once.txt");
    assert!(fs.write_if_absent(&once, b"first").unwrap());
    assert!(!fs.write_if_absent(&once, b"second").unwrap());
    assert_eq!(fs.read(&once).unwrap(), b"first");

    // rename replaces an existing target and removes the source
    fs.write_atomic(&at("a.tmp"), b"new", false).unwrap();
    fs.write_atomic(&at("a.json"), b"old", false).unwrap();
    fs.rename(&at("a.tmp"), &at("a.json")).unwrap();
    assert_eq!(fs.read(&at("a.json")).unwrap(), b"new");
    assert!(fs.stat(&at("a.tmp")).is_err());

    // append, copy and delete (a missing path is fine)
    fs.append(&at("log.txt"), b"a").unwrap();
    fs.append(&at("log.txt"), b"b").unwrap();
    assert_eq!(fs.read(&at("log.txt")).unwrap(), b"ab");
    fs.copy(&at("log.txt"), &at("copy.txt")).unwrap();
    assert_eq!(fs.read(&at("copy.txt")).unwrap(), b"ab");
    fs.delete(&at("copy.txt")).unwrap();
    fs.delete(&at("copy.txt")).unwrap();
    assert!(fs.stat(&at("copy.txt")).is_err());

    // reading a missing file fails with NotFound
    assert!(matches!(fs.read(&at("nope")), Err(PlatformError::NotFound(_))));

    // the backup keeps the previous content
    fs.write_atomic(&at("s.json"), b"one", true).unwrap();
    fs.write_atomic(&at("s.json"), b"two", true).unwrap();
    assert_eq!(fs.read(&at("s.json")).unwrap(), b"two");
    assert_eq!(fs.read(&at("s.json.bak")).unwrap(), b"one");

    // a non-empty directory is not deleted
    assert!(fs.delete(&at("x")).is_err());
    assert!(fs.free_space(root).unwrap() > 0);
}

/// `touch` creates a file in `folder` the way the OS would (the implementation under test sees it).
pub fn file_watcher(watcher: &dyn FileWatcher, folder: &Path, touch: &dyn Fn(&Path)) {
    let seen: Arc<Mutex<Vec<WatchEvent>>> = Arc::default();
    let sink = seen.clone();
    let handle = watcher
        .watch(
            folder,
            &WatchSpec::new("*.PNG"),
            Box::new(move |e| sink.lock().unwrap().push(e)),
        )
        .unwrap();

    // a matching file is reported, a non-matching one is not
    touch(&folder.join("a.png"));
    touch(&folder.join("b.txt"));
    let events = seen.lock().unwrap().clone();
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].path, folder.join("a.png"));
    assert!(matches!(events[0].kind, WatchKind::Created | WatchKind::Changed));

    // after the handle is dropped nothing more arrives
    drop(handle);
    touch(&folder.join("c.png"));
    assert_eq!(seen.lock().unwrap().len(), 1);
}

/// A recursive watch reports files in subfolders; a flat watch does not. `touch` creates the file and its parents.
pub fn file_watcher_recursive(watcher: &dyn FileWatcher, folder: &Path, touch: &dyn Fn(&Path)) {
    let deep = Arc::new(Mutex::new(Vec::<WatchEvent>::new()));
    let flat = Arc::new(Mutex::new(Vec::<WatchEvent>::new()));
    let (d, f) = (deep.clone(), flat.clone());
    let spec = WatchSpec::new("shot?.png");
    // one watch per mode over the same folder
    let _deep = watcher
        .watch(
            folder,
            &spec.clone().recursive(true),
            Box::new(move |e| d.lock().unwrap().push(e)),
        )
        .unwrap();
    let _flat = watcher
        .watch(folder, &spec, Box::new(move |e| f.lock().unwrap().push(e)))
        .unwrap();

    // a nested match and a nested non-match (`?` is exactly one char)
    touch(&folder.join("sub").join("shot1.png"));
    touch(&folder.join("sub").join("shot12.png"));
    let deep_events = deep.lock().unwrap().clone();
    assert_eq!(deep_events.len(), 1, "{deep_events:?}");
    assert_eq!(deep_events[0].path, folder.join("sub").join("shot1.png"));
    assert!(flat.lock().unwrap().is_empty(), "a flat watch ignores subfolders");
}
