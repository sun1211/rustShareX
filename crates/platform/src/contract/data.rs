//! Contract suites for the data-side traits: clipboard, secure store, history database, HTTP client.
//!
//! Ported from: `$TS packages/core/src/testing/contracts/` (clipboard, history-store, secure-store, http-client).

use crate::clipboard::Clipboard;
use crate::history_db::{HistoryDb, HistoryFilter, HistoryItem};
use crate::net::{HttpClient, HttpOptions, HttpRequest};
use crate::secure_store::SecureStore;
use std::sync::Mutex;

/// Covers: [F-CLIPBOARD-CONTRACT] text round trip, replace across kinds, clear.
pub fn clipboard(c: &dyn Clipboard) {
    // Nothing written yet reads as absent.
    c.clear().unwrap();
    assert_eq!(c.read_text().unwrap(), None, "a cleared clipboard holds no text");
    // Text round-trips, unicode included.
    c.write_text("héllo 😀").unwrap();
    assert_eq!(c.read_text().unwrap().as_deref(), Some("héllo 😀"));
    // A later write of a different kind replaces the text.
    if c.supports().contains(&crate::clipboard::ClipboardKind::Html) {
        c.write_html("<b>x</b>").unwrap();
        assert_eq!(c.read_text().unwrap(), None, "an html write replaces the text");
        assert_eq!(c.read_html().unwrap().as_deref(), Some("<b>x</b>"));
    }
    // Clear empties.
    c.write_text("again").unwrap();
    c.clear().unwrap();
    assert_eq!(c.read_text().unwrap(), None);
    assert!(c.read_files().unwrap().is_empty());
}

/// Covers: [F-SECURE-STORE-CONTRACT] missing, unicode round trip, idempotent delete, empty value, `set_many` order.
pub fn secure_store(s: &dyn SecureStore) {
    assert_eq!(s.get("absent").unwrap(), None);
    // Unicode round trip.
    s.set("k", "pässwörd-😀").unwrap();
    assert_eq!(s.get("k").unwrap().as_deref(), Some("pässwörd-😀"));
    // The empty string is a value, not absence.
    s.set("empty", "").unwrap();
    assert_eq!(s.get("empty").unwrap().as_deref(), Some(""));
    // Deleting twice is fine.
    s.delete("k").unwrap();
    s.delete("k").unwrap();
    assert_eq!(s.get("k").unwrap(), None);
    // A key in both lists ends up written.
    s.set_many(&[("both".into(), "v".into())], &["both".into()])
        .unwrap();
    assert_eq!(s.get("both").unwrap().as_deref(), Some("v"));
}

fn item(name: &str, date: &str, kind: &str, host: &str) -> HistoryItem {
    HistoryItem {
        file_name: name.into(),
        file_path: format!("/p/{name}"),
        date_time: date.into(),
        item_type: kind.into(),
        host: host.into(),
        url: format!("https://x/{name}"),
        ..HistoryItem::default()
    }
}

/// Covers: [F-HISTORY-CONTRACT] increasing ids, newest first, filters then cap, update/delete, `by_ids`, legacy import.
pub fn history_db(db: &dyn HistoryDb) {
    let a = db
        .add(&item("f1.png", "2024-01-01T10:00:00", "Image", "imgur"))
        .unwrap();
    let b = db
        .add(&item("f2.png", "2024-01-02T10:00:00", "Image", "imgur"))
        .unwrap();
    let c = db
        .add(&item("f3.png", "2024-01-03T10:00:00", "Image", "imgur"))
        .unwrap();
    assert!(a < b && b < c, "ids increase");
    // Newest first.
    let all = db.query(&HistoryFilter::default()).unwrap();
    assert_eq!(all.iter().map(|r| r.id).collect::<Vec<_>>(), vec![c, b, a]);
    // `?` matches one character, unanchored, case-insensitive.
    let q = |f: &str, max| {
        db.query(&HistoryFilter {
            filename: f.into(),
            max_item_count: max,
            ..HistoryFilter::default()
        })
        .unwrap()
    };
    assert_eq!(q("F?.PNG", 0).len(), 3);
    assert_eq!(q("f2*", 0).len(), 1);
    // The cap applies after filtering and sorting.
    let capped = q("f?.png", 2);
    assert_eq!(capped.iter().map(|r| r.id).collect::<Vec<_>>(), vec![c, b]);
    // Update and the host filter.
    let mut rec = db.by_ids(&[b]).unwrap().remove(0);
    rec.item.host = "other".into();
    db.update(&rec).unwrap();
    let hosts = db
        .query(&HistoryFilter {
            filter_host: true,
            host: "other".into(),
            ..HistoryFilter::default()
        })
        .unwrap();
    assert_eq!(hosts.len(), 1);
    // `by_ids` keeps the requested order and skips unknown ids.
    let got = db.by_ids(&[c, 999, a]).unwrap();
    assert_eq!(got.iter().map(|r| r.id).collect::<Vec<_>>(), vec![c, a]);
    // Delete.
    db.delete(&[a]).unwrap();
    assert_eq!(db.query(&HistoryFilter::default()).unwrap().len(), 2);
    // Legacy import skips rows already present (file_path|url|date_time).
    let dup = item("f3.png", "2024-01-03T10:00:00", "Image", "imgur");
    let fresh = item("old.png", "2020-01-01T00:00:00", "Image", "x");
    db.import_legacy(&[dup, fresh.clone()]).unwrap();
    db.import_legacy(&[fresh]).unwrap();
    assert_eq!(db.query(&HistoryFilter::default()).unwrap().len(), 3);
}

/// Covers: [F-HTTP-CONTRACT] status/headers/body, 4xx is data, upload progress ends at the total.
/// `ok_url` answers 200 with body `ok`; `missing_url` answers 404; `echo_url` accepts a POST.
pub fn http_client(h: &dyn HttpClient, ok_url: &str, missing_url: &str, echo_url: &str) {
    let get = |url: &str| HttpRequest {
        method: "GET".into(),
        url: url.into(),
        follow_redirects: true,
        ..HttpRequest::default()
    };
    let ok = h.request(&get(ok_url), &HttpOptions::default()).unwrap();
    assert_eq!(ok.status, 200);
    assert_eq!(ok.body, b"ok");
    // A 4xx status is data, not an error.
    assert_eq!(
        h.request(&get(missing_url), &HttpOptions::default())
            .unwrap()
            .status,
        404
    );
    // Upload progress ends with sent == total.
    let seen = Mutex::new(Vec::new());
    let progress = |sent: u64, total: u64| seen.lock().unwrap().push((sent, total));
    let post = HttpRequest {
        method: "POST".into(),
        url: echo_url.into(),
        body: b"abcdef".to_vec().into(),
        ..HttpRequest::default()
    };
    h.request(
        &post,
        &HttpOptions {
            on_upload_progress: Some(&progress),
            ..HttpOptions::default()
        },
    )
    .unwrap();
    assert_eq!(seen.lock().unwrap().last().copied(), Some((6, 6)));
}
