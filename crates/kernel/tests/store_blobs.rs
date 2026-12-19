//! R1-04 acceptance: copy-on-write transactions, ownership, documents and blob reference counts.

// The shared `store()` helper is not a #[test] fn, so clippy.toml does not cover its unwraps.
#![allow(clippy::unwrap_used)]

use serde::Serialize;
use std::sync::Arc;
use sx_contracts::ids::TaskId;
use sx_kernel::blobs::BlobData;
use sx_kernel::{DocSource, Store, StoreError};

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Counter {
    n: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Tasks {
    names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Canvas {
    strokes: u32,
}

fn pixels(w: u32, h: u32) -> BlobData {
    BlobData::Rgba {
        width: w,
        height: h,
        bytes: Arc::from(vec![0; (w * h * 4) as usize]),
    }
}

fn store() -> Store {
    let mut s = Store::new();
    s.register("settings", false, Counter { n: 0 }).unwrap();
    s.register("tasks", true, Tasks { names: vec![] }).unwrap();
    s
}

#[test]
fn store_rollback_restores_every_slice_and_blob_count() {
    let mut s = store();
    // Commit a baseline with one blob.
    let mut t = s.begin();
    let keep = t.blob_insert(pixels(2, 2));
    t.write::<Counter, _>("settings", |c| c.n = 5).unwrap();
    s.commit(t).unwrap();
    let before = s.view();
    // A second transaction changes two slices, adds and releases blobs, opens a document, then is dropped.
    let mut t = s.begin();
    t.write::<Counter, _>("settings", |c| c.n = 99).unwrap();
    t.write::<Tasks, _>("tasks", |x| x.names.push("a".into()))
        .unwrap();
    t.blob_insert(pixels(1, 1));
    assert!(t.blob_release(keep).unwrap());
    t.doc_create(DocSource::Clipboard, "doc");
    drop(t);
    // Everything is exactly as before: slices, version, blobs and documents.
    let after = s.view();
    assert_eq!(after.get::<Counter>(), Some(&Counter { n: 5 }));
    assert_eq!(after.get::<Tasks>().unwrap().names.len(), 0);
    assert_eq!(after.version(), before.version());
    assert_eq!(after.blob_count(), 1);
    assert_eq!(after.blob_refs(keep), 1);
    assert!(after.documents().is_empty());
}

#[test]
fn store_commit_bumps_version_and_old_snapshots_keep_their_value() {
    let mut s = store();
    let old = s.view();
    let mut t = s.begin();
    t.write::<Counter, _>("settings", |c| c.n += 1).unwrap();
    // The transaction sees its own write before commit; the store does not.
    assert_eq!(t.read::<Counter>("settings").unwrap().n, 1);
    assert_eq!(s.view().get::<Counter>().unwrap().n, 0);
    assert_eq!(s.commit(t).unwrap(), 1);
    // The snapshot taken before the commit is isolated from it.
    assert_eq!(old.get::<Counter>().unwrap().n, 0);
    assert_eq!(s.view().get::<Counter>().unwrap().n, 1);
    assert_eq!(s.version(), 1);
}

#[test]
fn store_non_owner_write_is_rejected_and_changes_nothing() {
    let mut s = store();
    let mut t = s.begin();
    let err = t.write::<Counter, _>("tasks", |c| c.n = 7).unwrap_err();
    assert!(matches!(err, StoreError::NotOwner { owner: "settings", ref writer, .. } if writer == "tasks"));
    // A shared slice is still write-protected for non-owners.
    assert!(matches!(
        t.write::<Tasks, _>("settings", |_| ()),
        Err(StoreError::NotOwner { .. })
    ));
    s.commit(t).unwrap();
    assert_eq!(s.view().get::<Counter>().unwrap().n, 0);
}

#[test]
fn store_private_slices_are_owner_readable_and_shared_slices_open() {
    let s = store();
    let t = s.begin();
    // Owner reads its private slice; a stranger does not.
    assert!(t.read::<Counter>("settings").is_ok());
    assert!(matches!(
        t.read::<Counter>("tasks"),
        Err(StoreError::PrivateSlice { .. })
    ));
    // A shared slice is readable by anyone, through the snapshot too.
    assert!(t.read::<Tasks>("capture").is_ok());
    assert!(s.view().read_as::<Tasks>("capture").is_ok());
    assert!(s.view().read_as::<Counter>("capture").is_err());
    // An unregistered type is its own error.
    assert!(matches!(t.read::<Canvas>("x"), Err(StoreError::UnknownSlice(_))));
}

#[test]
fn store_duplicate_registration_and_stale_commit_fail() {
    let mut s = store();
    assert!(matches!(
        s.register("other", false, Counter { n: 1 }),
        Err(StoreError::DuplicateSlice(_))
    ));
    // Two transactions from the same base: the second commit is stale.
    let a = s.begin();
    let b = s.begin();
    s.commit(a).unwrap();
    assert_eq!(s.commit(b), Err(StoreError::Stale { began: 0, current: 1 }));
}

#[test]
fn store_since_lists_only_slices_changed_after_a_version() {
    let mut s = store();
    let mut t = s.begin();
    t.write::<Counter, _>("settings", |c| c.n = 1).unwrap();
    s.commit(t).unwrap();
    let mut t = s.begin();
    t.write::<Tasks, _>("tasks", |x| x.names.push("x".into()))
        .unwrap();
    s.commit(t).unwrap();
    let view = s.view();
    // Version 0 sees both changes, version 1 only the tasks change, version 2 nothing.
    assert_eq!(view.since(0).len(), 2);
    assert_eq!(view.since(1).len(), 1);
    assert!(view.since(1)[0].ends_with("Tasks"));
    assert!(view.since(2).is_empty());
}

#[test]
fn store_documents_have_meta_owned_slices_and_an_active_fallback() {
    let mut s = store();
    let mut t = s.begin();
    let a = t.doc_create(DocSource::Task(TaskId(3)), "shot");
    let b = t.doc_create(DocSource::File("x.png".into()), "file");
    t.doc_put(a, "editor", Canvas { strokes: 1 }).unwrap();
    t.doc_write::<Canvas, _>(a, "editor", |c| c.strokes += 1).unwrap();
    // Another feature cannot touch the editor's per-document slice.
    assert!(matches!(
        t.doc_write::<Canvas, _>(a, "tasks", |_| ()),
        Err(StoreError::NotOwner { .. })
    ));
    assert!(matches!(
        t.doc_put(a, "tasks", Canvas { strokes: 0 }),
        Err(StoreError::NotOwner { .. })
    ));
    t.doc_set_dirty(a, true).unwrap();
    s.commit(t).unwrap();
    let v = s.view();
    assert_eq!(v.documents().len(), 2);
    assert_eq!(v.active(), Some(b));
    assert_eq!(v.doc_get::<Canvas>(a), Some(&Canvas { strokes: 2 }));
    assert!(v.doc(a).unwrap().dirty);
    // Closing the active document falls back to the remaining one; a missing id is an error.
    let mut t = s.begin();
    t.doc_close(b).unwrap();
    assert_eq!(t.doc_close(b), Err(StoreError::UnknownDocument(b)));
    assert!(t.doc_activate(b).is_err());
    t.doc_activate(a).unwrap();
    s.commit(t).unwrap();
    assert_eq!(s.view().active(), Some(a));
    assert!(s.view().doc_get::<Canvas>(b).is_none());
}

#[test]
fn blobs_are_freed_when_the_last_reference_is_released() {
    let mut s = store();
    let mut t = s.begin();
    let id = t.blob_insert(pixels(2, 1));
    // A second holder (for example a job) retains it.
    t.blob_retain(id).unwrap();
    s.commit(t).unwrap();
    assert_eq!(s.view().blob_refs(id), 2);
    let mut t = s.begin();
    // First release keeps the data alive, the second frees it.
    assert!(!t.blob_release(id).unwrap());
    assert!(t.blob_release(id).unwrap());
    // A third release is a caller bug and reported.
    assert_eq!(t.blob_release(id), Err(StoreError::UnknownBlob(id)));
    assert_eq!(t.blob_retain(id), Err(StoreError::UnknownBlob(id)));
    s.commit(t).unwrap();
    assert_eq!(s.view().blob_count(), 0);
    assert!(s.view().blob(id).is_none());
}

#[test]
fn blobs_inspect_shows_metadata_but_never_bytes() {
    // One pixel blob and one encoded blob.
    let mut s = store();
    let mut t = s.begin();
    t.blob_insert(pixels(3, 2));
    t.blob_insert(BlobData::Encoded {
        format: "png".into(),
        bytes: Arc::new(vec![1, 2, 3]),
    });
    s.commit(t).unwrap();
    // Metadata is listed in id order with sizes in bytes (3*2*4 = 24).
    let json = s.view().inspect();
    let blobs = json["blobs"].as_array().unwrap();
    assert_eq!(blobs.len(), 2);
    assert_eq!(blobs[0]["kind"], "rgba");
    assert_eq!(blobs[0]["width"], 3);
    assert_eq!(blobs[0]["bytes"], 24);
    assert_eq!(blobs[1]["kind"], "encoded");
    // No byte array leaks into the inspect output.
    assert!(!json.to_string().contains("[0,0,0,0"));
    assert_eq!(json["version"], 1);
}

/// Covers: [L2] an RGBA blob shares the buffer it was given: the capture's `Arc` gains one owner and no byte is copied.
#[test]
fn an_rgba_blob_shares_the_buffer_it_was_given() {
    let mut s = store();
    // The pixels as a capture frame holds them (`Arc<[u8]>`, plan v6 card L2)
    let frame: Arc<[u8]> = Arc::from(vec![9_u8; 4 * 4 * 4]);
    let mut t = s.begin();
    let id = t.blob_insert(BlobData::Rgba {
        width: 4,
        height: 4,
        bytes: Arc::clone(&frame),
    });
    s.commit(t).unwrap();
    // The blob holds the very same allocation, so the count rose by one
    assert_eq!(Arc::strong_count(&frame), 2);
    let blob = s.view().blob(id).unwrap();
    // Only a pixel blob has a buffer to compare
    let BlobData::Rgba { bytes, .. } = &*blob else {
        panic!("not an RGBA blob");
    };
    assert!(Arc::ptr_eq(bytes, &frame), "the blob copied the pixels");
}
