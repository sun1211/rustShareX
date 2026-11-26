//! Ported from `$TS packages/core/test/tools/hash-translator.test.ts`.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use sx_tools_data::hash::*;
use sx_tools_data::translator::*;

type Files = HashMap<String, Vec<Vec<u8>>>;

/// Test file source; `on_chunk` runs before each chunk is handed out.
struct Source {
    files: Files,
    on_chunk: Rc<dyn Fn(usize)>,
    fail: bool,
}

struct Reader {
    chunks: Vec<Vec<u8>>,
    next: usize,
    on_chunk: Rc<dyn Fn(usize)>,
    fail: bool,
}

impl HashFile for Reader {
    fn size(&self) -> u64 {
        self.chunks.iter().map(|c| c.len() as u64).sum()
    }
    fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, String> {
        // End of the stream
        if self.next >= self.chunks.len() {
            // A broken disk fails after the data
            return if self.fail {
                Err("disk gone".into())
            } else {
                Ok(None)
            };
        }
        (self.on_chunk)(self.next);
        self.next += 1;
        Ok(self.chunks.get(self.next - 1).cloned())
    }
}

impl HashFileSource for Source {
    fn open(&self, path: &str) -> Option<Box<dyn HashFile>> {
        let chunks = self.files.get(path)?.clone();
        Some(Box::new(Reader {
            chunks,
            next: 0,
            on_chunk: self.on_chunk.clone(),
            fail: self.fail,
        }))
    }
}

fn src(files: &[(&str, &[&str])], on_chunk: Rc<dyn Fn(usize)>) -> Source {
    Source {
        files: files
            .iter()
            .map(|(p, c)| ((*p).to_owned(), c.iter().map(|s| s.as_bytes().to_vec()).collect()))
            .collect(),
        on_chunk,
        fail: false,
    }
}

fn noop() -> Rc<dyn Fn(usize)> {
    Rc::new(|_| {})
}

const ABC: &[(&str, &[&str])] = &[("/a.bin", &["a", "bc"]), ("/empty.bin", &[])];

fn check(source: &Source, path: &str, t: HashType) -> Option<String> {
    check_file_hash(source, &|| 0, path, t, &mut |_| {}, &StopFlag::new())
}

/// Covers: [F-T-05]
#[test]
fn hashes_a_file_with_each_algorithm() {
    // Every algorithm against its known digest
    let s = src(ABC, noop());
    assert_eq!(check(&s, "/a.bin", HashType::Crc32).as_deref(), Some("352441c2"));
    assert_eq!(
        check(&s, "/a.bin", HashType::Md5).as_deref(),
        Some("900150983cd24fb0d6963f7d28e17f72")
    );
    assert_eq!(
        check(&s, "/a.bin", HashType::Sha1).as_deref(),
        Some("a9993e364706816aba3e25717850c26c9cd0d89d")
    );
    assert_eq!(
        check(&s, "/a.bin", HashType::Sha256).as_deref(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert_eq!(check(&s, "/a.bin", HashType::Sha384).map(|h| h.len()), Some(96));
    assert_eq!(check(&s, "/a.bin", HashType::Sha512).map(|h| h.len()), Some(128));
    assert_eq!(
        check(&s, "/empty.bin", HashType::Sha256).as_deref(),
        Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
    );
}

/// Covers: [F-T-05]
#[test]
fn missing_file_or_empty_path_has_no_hash() {
    let s = src(ABC, noop());
    assert_eq!(check(&s, "/nope", HashType::Md5), None);
    assert_eq!(check(&s, "", HashType::Md5), None);
}

/// Covers: [F-T-05]
#[test]
fn progress_is_throttled_to_200ms_and_ends_at_100() {
    // A fake clock moves with each chunk read
    let clock = Rc::new(Cell::new(1000u64));
    let steps = [150u64, 150, 10, 10];
    let c2 = clock.clone();
    let s = src(
        &[("/f", &["1111", "2222", "3333", "4444"])],
        Rc::new(move |i| c2.set(c2.get() + steps[i])),
    );
    let mut reports = Vec::new();
    let c3 = clock.clone();
    check_file_hash(
        &s,
        &move || c3.get(),
        "/f",
        HashType::Md5,
        &mut |p| reports.push(p),
        &StopFlag::new(),
    );
    assert_eq!(reports, vec![50.0, 100.0]);
}

/// Covers: [F-T-05]
#[test]
fn progress_exactly_200ms_after_the_last_report_is_not_reported() {
    // Boundary: the throttle is strictly greater than 200 ms
    let clock = Rc::new(Cell::new(0u64));
    let c2 = clock.clone();
    let s = src(&[("/f", &["1111"])], Rc::new(move |_| c2.set(c2.get() + 200)));
    let mut reports = Vec::new();
    let c3 = clock.clone();
    check_file_hash(
        &s,
        &move || c3.get(),
        "/f",
        HashType::Md5,
        &mut |p| reports.push(p),
        &StopFlag::new(),
    );
    // Only the final 100% is reported
    assert_eq!(reports, vec![100.0]);
}

/// Covers: [F-T-05]
#[test]
fn stopping_reports_zero_and_returns_nothing() {
    // The stop flag is raised while the second chunk is read
    let stop = StopFlag::new();
    let s2 = stop.clone();
    let s = src(
        &[("/f", &["1", "2", "3"])],
        Rc::new(move |i| {
            // Raise the flag on the second chunk
            if i == 1 {
                s2.request()
            }
        }),
    );
    let mut reports = Vec::new();
    let r = check_file_hash(&s, &|| 0, "/f", HashType::Sha1, &mut |p| reports.push(p), &stop);
    assert_eq!(r, None);
    assert_eq!(reports, vec![0.0]);
}

const FILES: &[(&str, &[&str])] = &[
    ("/one.txt", &["abc"]),
    ("/two.txt", &["abc"]),
    ("/three.txt", &["abd"]),
];

fn session(initial: &str) -> HashCheckSession {
    HashCheckSession::new(Box::new(src(FILES, noop())), Box::new(|| 0), initial)
}

fn key(s: &HashCheckSession) -> Option<HashStatusKey> {
    s.state().status.as_ref().map(|x| x.key)
}

/// Covers: [FS-15-05]
#[test]
fn defaults_to_sha256_and_checks_one_file() {
    // One file, default algorithm
    let mut s = session("/one.txt");
    assert_eq!(s.state().algorithm, HashType::Sha256);
    s.check();
    assert_eq!(
        s.state().result_hash,
        "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
    );
    assert_eq!(s.state().progress, 100.0);
    assert!(!s.state().is_working);
    assert_eq!(key(&s), Some(HashStatusKey::HashComplete));
}

/// Covers: [FS-15-05]
#[test]
fn typed_target_hash_compares_case_insensitively_after_trim() {
    // Padding and case do not matter
    let mut s = session("/one.txt");
    s.set_algorithm(HashType::Md5);
    s.check();
    s.set_target_hash("  900150983cd24fb0d6963f7d28e17f72 ");
    assert!(hashes_match(s.state()));
    s.set_target_hash("900150983cd24fb0d6963f7d28e17f73");
    assert!(!hashes_match(s.state()));
    assert!(hashes_differ(s.state()));
    s.set_target_hash("   ");
    assert!(!hashes_match(s.state()));
    assert!(!hashes_differ(s.state()));
}

/// Covers: [FS-15-05]
#[test]
fn compares_two_files() {
    // Equal files match, different ones do not
    let mut s = session("/one.txt");
    s.set_compare_two_files(true);
    s.set_second_file("/two.txt");
    s.check();
    assert_eq!(key(&s), Some(HashStatusKey::FilesMatchingHashes));
    assert_eq!(s.state().target_hash, s.state().result_hash);
    s.set_second_file("/three.txt");
    s.check();
    assert_eq!(key(&s), Some(HashStatusKey::FilesDifferentHashes));
}

/// Covers: [FS-15-05]
#[test]
fn refuses_to_start_without_existing_files() {
    // A missing file blocks the check
    let mut one = session("/missing");
    assert!(!one.can_check());
    one.check();
    assert_eq!(key(&one), Some(HashStatusKey::SelectExistingFile));
    let mut two = session("/one.txt");
    two.set_compare_two_files(true);
    two.check();
    assert_eq!(key(&two), Some(HashStatusKey::SelectTwoExistingFiles));
}

/// Covers: [FS-15-05]
#[test]
fn a_stop_ends_the_run_with_the_stopped_message() {
    // The stop is requested mid-read
    let holder: Rc<RefCell<Option<StopFlag>>> = Rc::new(RefCell::new(None));
    let h2 = holder.clone();
    let source = src(
        &[("/big", &["1", "2", "3"])],
        Rc::new(move |i| {
            // Stop once the second chunk is read
            if let (1, Some(f)) = (i, h2.borrow().as_ref()) {
                f.request();
            }
        }),
    );
    let mut s = HashCheckSession::new(Box::new(source), Box::new(|| 0), "/big");
    *holder.borrow_mut() = Some(s.stop_flag());
    s.check();
    assert!(!s.state().is_working);
    assert_eq!(s.state().result_hash, "");
    assert_eq!(key(&s), Some(HashStatusKey::HashCheckStopped));
}

/// Covers: [FS-15-05]
#[test]
fn a_read_failure_reports_its_message() {
    // The reader fails after its data
    let mut source = src(&[("/x", &["x"])], noop());
    source.fail = true;
    let mut s = HashCheckSession::new(Box::new(source), Box::new(|| 0), "/x");
    s.check();
    assert!(!s.state().is_working);
    assert_eq!(s.state().progress, 0.0);
    let st = s.state().status.clone();
    assert_eq!(st.as_ref().map(|x| x.key), Some(HashStatusKey::HashFailed));
    assert_eq!(st.and_then(|x| x.arg).as_deref(), Some("disk gone"));
}

/// Covers: [FS-15-05]
#[test]
fn subscribers_see_working_then_idle_and_auto_start_needs_a_file() {
    // Record every published state
    // Then the auto-start gate with and without a file
    let seen = Rc::new(RefCell::new(Vec::new()));
    let s2 = seen.clone();
    let mut s = session("/one.txt");
    s.subscribe(Box::new(move |st| s2.borrow_mut().push(st.is_working)));
    s.check();
    assert_eq!(seen.borrow().first(), Some(&true));
    assert_eq!(seen.borrow().last(), Some(&false));
    let mut present = session("/one.txt");
    present.start_automatically();
    assert_ne!(present.state().result_hash, "");
    let mut absent = session("/missing");
    absent.start_automatically();
    assert!(absent.state().status.is_none());
}

/// Covers: [F-T-05]
#[test]
fn encodes_text_into_every_representation() {
    // One text, every encoding
    let r = encode_text("Hello").expect("non-empty");
    assert_eq!(r.binary.join(" "), "01001000 01100101 01101100 01101100 01101111");
    assert_eq!(r.hexadecimal.join(" "), "48 65 6c 6c 6f");
    assert_eq!(r.ascii, vec![72, 101, 108, 108, 111]);
    assert_eq!(r.base64, "SGVsbG8=");
    assert_eq!(r.crc32, "F7D18982");
    assert_eq!(r.md5, "8B1A9953C4611296A827ABF8C47804D7");
    assert_eq!(r.sha1, "F7FF9E8B7BB2E09B70935A5D785E0CC5D9D0ABF0");
    assert_eq!(
        r.sha256,
        "185F8DB32271FE25F561A6FC938B2E264306EC304EDA518007D1764826381969"
    );
    assert_eq!(r.sha384.len(), 96);
    assert_eq!(r.sha512.len(), 128);
}

/// Covers: [F-T-05]
#[test]
fn prints_like_translator_to_string() {
    // The printed forms
    let r = encode_text("Hi").expect("non-empty");
    let text = translator_to_string(&r, "\n");
    let lines: Vec<&str> = text.split('\n').take(6).collect();
    assert_eq!(
        lines[..5],
        [
            "Text: Hi",
            "Binary: 01001000 01101001",
            "Hexadecimal: 48 69",
            "ASCII: 72 105",
            "Base64: SGk="
        ]
    );
    assert_eq!(lines[5], format!("CRC-32: {}", r.crc32));
}

/// Covers: [F-T-05]
#[test]
fn empty_text_has_no_result() {
    assert!(encode_text("").is_none());
}

/// Covers: [F-T-05]
#[test]
fn keeps_the_binary_and_ascii_quirks() {
    // Binary keeps the low byte, ASCII replaces
    assert_eq!(text_to_binary("é€"), ["11101001", "10101100"]);
    assert_eq!(byte_to_binary(5), "00000101");
    assert_eq!(text_to_ascii("aé"), vec![97, 63]);
    assert_eq!(text_to_hexadecimal("é"), ["c3", "a9"]);
    assert_eq!(text_to_base64("é"), "w6k=");
}

/// Covers: [F-T-05]
#[test]
fn decodes_binary_hex_and_ascii() {
    // Decode each representation back
    assert_eq!(binary_to_text("01001000 01101001"), "Hi");
    assert_eq!(binary_to_text("0100100001101001101"), "Hi");
    assert_eq!(decode_binary("0101"), None);
    assert_eq!(decode_binary(""), None);
    assert_eq!(hexadecimal_to_text("48 65-6C,6c 6F"), "Hello");
    assert_eq!(hexadecimal_to_text("486"), "H");
    assert_eq!(hexadecimal_to_text("c3 a9"), "é");
    assert_eq!(decode_hex("zz"), None);
    assert_eq!(ascii_to_text("72, 101 108-108;111"), "Hello");
    assert_eq!(ascii_to_text("72 300 105"), "Hi");
    assert_eq!(ascii_to_text("0072 233"), "H?");
    assert_eq!(decode_ascii("abc"), None);
}

/// Covers: [F-T-05]
#[test]
fn decodes_base64_like_convert_from_base64_string() {
    // Valid, padded, and invalid input
    assert_eq!(decode_base64("SGVs\r\nbG8=").as_deref(), Some("Hello"));
    assert_eq!(decode_base64("w6k=").as_deref(), Some("é"));
    assert_eq!(decode_base64("SGVsbG8"), None);
    assert_eq!(decode_base64("SGV$bG8="), None);
    assert_eq!(decode_base64("=GVsbG8="), None);
    assert_eq!(decode_base64(""), None);
}

/// Covers: [F-T-05]
#[test]
fn invalid_utf8_becomes_replacement_and_bom_is_kept() {
    assert_eq!(hexadecimal_to_text("ff"), "\u{FFFD}");
    assert_eq!(hexadecimal_to_text("efbbbf41"), "\u{FEFF}A");
}
