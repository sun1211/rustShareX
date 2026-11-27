//! `$TS` `uploaders/destinations/object-storage.test.ts` "range reads" ported, plus the stream edge cases and the
//! progress-reporting wrapper of `request.ts` (`withProgress`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::cell::RefCell;

use sx_uploaders::stream::{BytesStream, ChunkIter, UploadStream, open_range_of, read_all, with_progress};

/// A stream that hands out its bytes three at a time and has no seekable range reader.
struct Chunked(Vec<u8>);

impl UploadStream for Chunked {
    fn length(&self) -> u64 {
        self.0.len() as u64
    }

    fn open(&self) -> ChunkIter<'_> {
        Box::new(self.0.chunks(3).map(<[u8]>::to_vec))
    }
}

/// The text of a range read through `open_range_of`.
fn read(stream: &dyn UploadStream, position: u64, length: u64) -> String {
    String::from_utf8(read_all(open_range_of(stream, position, length))).unwrap()
}

/// Covers: [F-UP-03]
#[test]
fn a_stream_without_open_range_is_cut_from_its_chunks_one_with_it_reads_just_the_range() {
    // Ported: object-storage.test.ts "a stream without openRange is cut from its chunks; one with it reads just the range"
    let chunked = Chunked(b"0123456789".to_vec());
    // Inside one chunk, across chunks, to the end, and empty
    let got = [
        read(&chunked, 1, 1),
        read(&chunked, 2, 5),
        read(&chunked, 8, 2),
        read(&chunked, 4, 0),
    ];
    assert_eq!(got, ["1", "23456", "89", ""]);
    // A seekable stream answers the range itself
    let seekable = BytesStream::new(b"0123456789".to_vec());
    assert_eq!(read(&seekable, 2, 5), "23456");
}

/// Covers: [F-UP-03]
#[test]
fn a_range_past_the_end_is_cut_short_and_one_beyond_it_is_empty() {
    // Edge: the same cut for both kinds of stream
    let chunked = Chunked(b"0123456789".to_vec());
    let seekable = BytesStream::new(b"0123456789".to_vec());
    // Both the chunked and the seekable source must agree
    for stream in [&chunked as &dyn UploadStream, &seekable] {
        // A length past the end stops at the end
        assert_eq!(read(stream, 7, 100), "789");
        // A start at or past the end has nothing to send
        assert_eq!(read(stream, 10, 3), "");
        assert_eq!(read(stream, 99, 3), "");
        // The whole stream
        assert_eq!(read(stream, 0, stream.length()), "0123456789");
    }
}

/// Covers: [F-UP-03]
#[test]
fn a_chunked_range_stops_reading_once_the_range_is_complete() {
    // Edge: the source is not read past the range, so a large file is not read to the end for a small range
    let pulled = RefCell::new(0usize);
    let source = (0..100).map(|i| {
        *pulled.borrow_mut() += 1;
        vec![i as u8; 4]
    });
    let bytes = read_all(sx_uploaders::stream::slice_chunks(source, 5, 6));
    assert_eq!(bytes, [1, 1, 1, 2, 2, 2]);
    // Chunks 0 to 2 cover bytes 5..11 and nothing further is pulled
    assert_eq!(*pulled.borrow(), 3);
}

/// Covers: [F-UP-03]
#[test]
fn progress_is_reported_after_each_chunk_that_is_worth_showing_and_at_the_end() {
    // Ported: request.ts `withProgress` (the tracker decides which chunks report; the end always does)
    let times = RefCell::new(vec![0u64, 100, 300, 301, 600].into_iter());
    let clock = || times.borrow_mut().next().unwrap_or(1_000);
    let reports = RefCell::new(Vec::new());
    let source: ChunkIter<'_> =
        Box::new(vec![vec![0u8; 2], vec![0u8; 2], vec![0u8; 2], vec![0u8; 2]].into_iter());
    let out = read_all(with_progress(source, 8, &clock, &|info| {
        reports.borrow_mut().push(info.position)
    }));
    // Every byte still passes through
    assert_eq!(out.len(), 8);
    // The first report is the first 250 ms sample (at 300 ms), the last is the end
    assert_eq!(reports.borrow().first().copied(), Some(4));
    assert_eq!(reports.borrow().last().copied(), Some(8));
}

/// Covers: [F-UP-03]
#[test]
fn an_empty_stream_reports_nothing_and_passes_nothing() {
    // Edge: no chunk means no update, so no report
    let reports = RefCell::new(0);
    let source: ChunkIter<'_> = Box::new(std::iter::empty());
    let out = read_all(with_progress(source, 0, &|| 0, &|_| *reports.borrow_mut() += 1));
    assert!(out.is_empty());
    assert_eq!(*reports.borrow(), 0);
}
