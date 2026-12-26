//! `cargo xtask resource --scenario size`: the per-crate code size of a symbol build and the ratchet on the binary's size.
//!
//! Spec: plan v6 card Z1 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md` §5.6): "a tiny binary built in the test with
//! two crates of known sizes: attribution within 10 %"; the ratchet rejects growth over 100 KB and accepts a shrink.
//! Run: `cargo test -p xtask --test resource_size`.
// The harness module is compiled into this test crate straight from its source: `xtask` is a binary crate, so a test
// cannot link it. The parts the tests do not call (the runners) are unused here.
#![allow(
    dead_code,
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

#[path = "../src/resource/mod.rs"]
mod resource;

/// The cases, in a module whose name holds `resource_size` so `cargo test -p xtask resource_size` runs them.
mod resource_size_cases {
    use super::resource::report::check_in_scope;
    use super::resource::size::{attribute, crate_of, text_range, update_ratchet};
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// A fresh folder for the fixture's files.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sx-size-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Source of a crate with `functions` functions that each do a different amount of arithmetic, so the crate has a
    /// code size of its own; none can be inlined or removed.
    fn crate_source(functions: usize) -> String {
        let mut src = String::new();
        // One function per index, each with its own constants so no two are merged by the linker
        for i in 0..functions {
            src.push_str(&format!(
                "#[inline(never)]\nfn f{i}(x: u64) -> u64 {{\n    let mut acc = x.wrapping_mul({}) ^ {};\n    for k in 0..(x % {}) {{\n        acc = acc.rotate_left((k % 13) as u32).wrapping_add(k ^ {});\n    }}\n    std::hint::black_box(acc)\n}}\n",
                i * 7 + 3,
                i * 131 + 17,
                i + 5,
                i * 31 + 1
            ));
        }
        // The entry point calls every function, so the linker keeps them all
        src.push_str("pub fn run(x: u64) -> u64 {\n    let mut total = 0_u64;\n");
        // One function per index, each with its own constants so no two are merged by the linker
        for i in 0..functions {
            src.push_str(&format!("    total = total.wrapping_add(f{i}(x));\n"));
        }
        src.push_str("    total\n}\n");
        src
    }

    /// Runs `rustc` with `args`, panicking with its message on failure.
    fn rustc(args: &[&str], dir: &Path) {
        let program = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
        let out = Command::new(program)
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "rustc {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// The `__text` size of an object file, from `size -m`.
    fn text_size(object: &Path) -> u64 {
        let out = Command::new("size")
            .args(["-m", &object.to_string_lossy()])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        // An object file prints `Section (__TEXT, __text): 1234`
        let line = text.lines().find(|l| l.contains("__text")).unwrap();
        line.rsplit(':').next().unwrap().trim().parse().unwrap()
    }

    /// Builds the fixture with rustc's default symbol mangling (v0 on this toolchain, the one the workspace's own build has)
    /// and returns (attribution of the binary, `__text` of crate A's object, `__text` of crate B's object).
    fn build() -> (BTreeMap<String, u64>, u64, u64) {
        let dir = scratch("fixture");
        std::fs::write(dir.join("crate_a_big.rs"), crate_source(60)).unwrap();
        std::fs::write(dir.join("crate_b_small.rs"), crate_source(8)).unwrap();
        std::fs::write(
            dir.join("main.rs"),
            "fn main() {\n    let x = std::env::args().count() as u64;\n    println!(\"{}\", crate_a_big::run(x) ^ crate_b_small::run(x));\n}\n",
        )
        .unwrap();
        // No mangling flag: the default is what the toolchain's own libraries use too
        let mangle: Vec<&str> = Vec::new();
        // The libraries (one code unit each, so their objects are what the binary links) and their objects
        for name in ["crate_a_big", "crate_b_small"] {
            let file = format!("{name}.rs");
            let object = format!("{name}.o");
            let mut rlib = vec![
                "--edition=2021",
                "--crate-type=rlib",
                "--crate-name",
                name,
                "-C",
                "opt-level=1",
                "-C",
                "codegen-units=1",
            ];
            rlib.extend(&mangle);
            rlib.push(&file);
            rustc(&rlib, &dir);
            let mut obj = vec![
                "--edition=2021",
                "--crate-type=rlib",
                "--crate-name",
                name,
                "-C",
                "opt-level=1",
                "-C",
                "codegen-units=1",
            ];
            obj.extend(&mangle);
            obj.extend(["--emit=obj", "-o", &object, &file]);
            rustc(&obj, &dir);
        }
        // The binary, with its symbols kept
        let mut bin = vec![
            "--edition=2021",
            "-C",
            "opt-level=1",
            "-C",
            "codegen-units=1",
            "-C",
            "strip=none",
        ];
        bin.extend(&mangle);
        bin.extend([
            "--extern",
            "crate_a_big=libcrate_a_big.rlib",
            "--extern",
            "crate_b_small=libcrate_b_small.rlib",
            "main.rs",
        ]);
        rustc(&bin, &dir);
        let nm = Command::new("nm")
            .args(["-n", &dir.join("main").to_string_lossy()])
            .output()
            .unwrap();
        let size = Command::new("size")
            .args(["-m", "-l", &dir.join("main").to_string_lossy()])
            .output()
            .unwrap();
        let range = text_range(&String::from_utf8_lossy(&size.stdout)).unwrap();
        let attribution = attribute(&String::from_utf8_lossy(&nm.stdout), range);
        (
            attribution,
            text_size(&dir.join("crate_a_big.o")),
            text_size(&dir.join("crate_b_small.o")),
        )
    }

    /// Covers: [Z1-1] the code size attributed to each crate of a symbol build matches the size of the crate's own object
    /// within 10 %.
    // `size -m` and the symbols it reads are those of macOS programs
    #[cfg(not(target_os = "linux"))]
    #[test]
    fn sections_and_crate_attribution_from_a_fixture() {
        let (attributed, truth_a, truth_b) = build();
        let got_a = attributed.get("crate_a_big").copied().unwrap_or(0);
        let got_b = attributed.get("crate_b_small").copied().unwrap_or(0);
        // Each crate's share is within 10 % of the `__text` of its object file
        let within = |got: u64, truth: u64| (got as f64 - truth as f64).abs() <= truth as f64 * 0.10;
        assert!(
            within(got_a, truth_a),
            "crate_a_big attributed {got_a}, its object has {truth_a}: {attributed:?}"
        );
        assert!(
            within(got_b, truth_b),
            "crate_b_small attributed {got_b}, its object has {truth_b}: {attributed:?}"
        );
        // The language's own crates are attributed too (their code is in the binary)
        assert!(attributed.get("std").copied().unwrap_or(0) > 0, "{attributed:?}");
    }

    /// Covers: [Z1-2] the crate named in a symbol: the first crate of a v0 path, the first segment of a legacy path (older
    /// toolchains, and the plan's §2.1 table), and a name that is neither is a C, Objective-C or system symbol.
    #[test]
    fn a_symbol_names_its_defining_crate() {
        // The v0 path starts with the first crate, a generic keeps the crate that defines it, a legacy path starts with its first segment
        assert_eq!(
            crate_of("__RNvNtNtNtCs2v6UdAmUiM1_10sx_effects7filters6batch7effects"),
            "sx_effects"
        );
        assert_eq!(
            crate_of("__RINvNtCs6eGy9mWPo3p_5alloc3vec3VecNtCs2v6UdAmUiM1_10sx_effects4PixelE4push"),
            "alloc"
        );
        assert_eq!(
            crate_of("__ZN4core3ptr13drop_in_place17h0123456789abcdefE"),
            "core"
        );
        assert_eq!(crate_of("__ZN4Skia5Paint5resetEv"), "(C, ObjC, system)");
        assert_eq!(crate_of("_objc_msgSend"), "(C, ObjC, system)");
    }

    /// The budget of the ratchet cases: T4d is the ratchet on T4a with a tolerance of 0.1 MB (100 KB).
    const BUDGET: &str = "[[gate]]\nid = \"T4d\"\nmetric = \"T4a\"\nwhat = \"no size regression\"\nunit = \"MB\"\nratchet = 50.0\ntolerance = 0.1\n";

    /// The verdict of `check` for a binary of `mb` megabytes.
    fn verdict(mb: f64) -> (u8, String) {
        let result = format!("{{\"scenario\":\"size\",\"median\":{{\"T4a\":{mb}}}}}");
        let v = check_in_scope(BUDGET, &[result], None).unwrap();
        (v.exit_code, v.lines.join("\n"))
    }

    /// Covers: [Z1-3] growth over the ratchet by more than 100 KB fails and names the gate; growth within it, no change and
    /// a shrink pass.
    #[test]
    fn the_ratchet_rejects_growth_and_accepts_shrinking() {
        // 150 KB over: refused
        let (code, text) = verdict(50.15);
        assert_eq!(code, 1, "{text}");
        assert!(text.contains("FAIL  T4d"), "{text}");
        // 90 KB over, the same size, and smaller: accepted
        for mb in [50.09, 50.0, 49.2] {
            let (code, text) = verdict(mb);
            assert_eq!(code, 0, "{mb}: {text}");
        }
    }

    /// Covers: [Z1-4] `--update-ratchet` lowers the stored size, sets it when there is none, and never raises it.
    #[test]
    fn update_ratchet_lowers_sets_and_never_raises() {
        // Lowering rewrites the number and keeps the rest of the file
        let lowered = update_ratchet(BUDGET, 49.5).unwrap();
        assert!(lowered.contains("ratchet = 49.5"), "{lowered}");
        assert!(lowered.contains("tolerance = 0.1"), "{lowered}");
        // A larger value is refused
        assert!(update_ratchet(BUDGET, 51.0).is_err());
        // A row without a ratchet gets one
        let bare = "[[gate]]\nid = \"T4d\"\nmetric = \"T4a\"\nunit = \"MB\"\n";
        assert!(update_ratchet(bare, 54.4).unwrap().contains("ratchet = 54.4"));
    }
}
