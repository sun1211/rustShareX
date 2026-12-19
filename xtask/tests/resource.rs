//! `cargo xtask resource`: the parsers of the OS tools, the gate check, the launch arguments and the seeded state.
//!
//! Spec: plan v6 card P1 (`docs/plan/v6/PLAN_v6_improve_resource_consume.md` §5.1). The fixtures are real output: the
//! `footprint -p` text is the research report's A.1 excerpt, the `top` rows are the ones of plan §2.2 (Appendix A).
//! Run: `cargo test -p xtask --test resource`.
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

/// The cases, in a module whose name holds `resource` so `cargo test -p xtask resource` (the plan's command) runs them.
mod resource_cases {
    use super::resource::report::check;
    use super::resource::sample::{parse_footprint, parse_top_samples, wakeups_in_window};
    use super::resource::scenario::{Scenario, idle_matrix_args, launch_args, seed_personal_folder};

    /// One mebibyte: `footprint` prints its sizes in powers of 1024.
    const MIB: u64 = 1024 * 1024;

    /// `footprint -p` of the windowed release app 25 s after the start (research report A.1, cut to the rows that matter).
    const FOOTPRINT_A1: &str = "\
sharex-desktop [70968]: 64-bit    Footprint: 105 MB (16384 bytes per page)
======================================================================

  Dirty      Clean  Reclaimable    Regions    Category
    ---        ---          ---        ---    ---
  58 MB        0 B          0 B          5    Malloc Large
  26 MB        0 B      1152 KB         18    Malloc Small
5216 KB        0 B          0 B          5    IOSurface
2272 KB        0 B          0 B         15    Owned physical footprint (unmapped) (graphics)
 8630 B        0 B          0 B         32    __DATA
    0 B      21 MB          0 B       1147    __TEXT
    ---        ---          ---        ---    ---
 105 MB     21 MB      1152 KB       2432    TOTAL
";

    /// The last lines of `top -l 2 -s 10 -pid <pid> -stats pid,cpu,idlew,power,threads,ports` (plan §2.2): the first row is the
    /// sample since the launch, the second the 10 s window the gate reads.
    const TOP_WINDOW: &str = "\
Processes: 812 total, 3 running, 809 sleeping, 4120 threads
Load Avg: 2.1, 2.3, 2.4

PID    %CPU IDLEW POWER #TH #PORTS
46864  3.1  40    0.4   25  251
Processes: 812 total, 2 running, 810 sleeping, 4118 threads

PID    %CPU IDLEW POWER #TH #PORTS
46864  0.0  2     0.0   19  249
";

    /// Covers: [T1a] the footprint line gives the total and the categories give their own bytes
    #[test]
    fn reads_the_footprint_and_malloc_large_from_footprint_output() {
        let footprint = parse_footprint(FOOTPRINT_A1).unwrap();
        // The headline total is 105 MB and the Malloc Large row is 58 MB (the plan's two numbers)
        assert_eq!(footprint.total_bytes / MIB, 105, "total: {footprint:?}");
        assert_eq!(
            footprint.categories.get("Malloc Large").copied(),
            Some(58 * MIB),
            "categories: {:?}",
            footprint.categories
        );
        // Units other than MB: KB is 1024 bytes and a bare `B` is a byte count
        assert_eq!(footprint.categories.get("IOSurface").copied(), Some(5216 * 1024));
        assert_eq!(footprint.categories.get("__DATA").copied(), Some(8630));
        // A category name may hold spaces and brackets
        assert!(
            footprint
                .categories
                .contains_key("Owned physical footprint (unmapped) (graphics)")
        );
    }

    /// Covers: [T2a][T2b][T2d] the second `top` row is the window: cpu 0.0, idle wake-ups 2, threads 19; a growing counter
    /// keeps its number
    #[test]
    fn reads_cpu_wakeups_and_power_from_a_top_window() {
        // The second sample of `top -l 2` is the last row printed
        let row = parse_top_samples(TOP_WINDOW).unwrap().pop().unwrap();
        assert_eq!(row.pid, 46864);
        assert!((row.cpu_percent - 0.0).abs() < f64::EPSILON, "{row:?}");
        assert_eq!(row.idle_wakeups, 2, "{row:?}");
        assert!((row.power - 0.0).abs() < f64::EPSILON, "{row:?}");
        assert_eq!(row.threads, 19, "{row:?}");
        assert_eq!(row.ports, 249, "{row:?}");
        // `top` prints a `+` after a counter that is still growing (`110+` in the real launch of plan §2.2)
        let growing = "PID %CPU IDLEW POWER #TH #PORTS\n49971  0.1  110+  0.1   21  327\n";
        assert_eq!(parse_top_samples(growing).unwrap()[0].idle_wakeups, 110);
    }

    /// The budget of the check tests: T1a with the hard gate `hard` and the goal 30.
    fn budget(hard: u32) -> String {
        format!(
            "[[gate]]\nid = \"T1a\"\nwhat = \"physical footprint of the tray idle state\"\nunit = \"MB\"\nhard = {hard}.0\ngoal = 30.0\n"
        )
    }

    /// A results file of the scenario `idle-real` whose median T1a is 47.
    const RESULTS_47: &str = r#"{"scenario":"idle-real","commit":"x","os":"x","machine":"x","runs":[],"median":{"T1a":47.0},"p50":{},"p95":{}}"#;

    /// Covers: [T1a][T4d] `--check` names the metric that breaks a hard gate and exits 1; at a looser gate it exits 0
    #[test]
    fn check_names_the_metric_that_breaks_a_hard_gate() {
        let broken = check(&budget(40), &[RESULTS_47.to_owned()]).unwrap();
        // 47 MB against a hard gate of 40 MB: exit 1 and a line that starts with the gate id
        assert_eq!(broken.exit_code, 1, "{:?}", broken.lines);
        assert!(
            broken
                .lines
                .iter()
                .any(|l| l.contains("T1a") && l.contains("FAIL")),
            "{:?}",
            broken.lines
        );
        // The same results against a hard gate of 50 MB pass, and the goal miss is only a warning
        let loose = check(&budget(50), &[RESULTS_47.to_owned()]).unwrap();
        assert_eq!(loose.exit_code, 0, "{:?}", loose.lines);
        assert!(
            loose
                .lines
                .iter()
                .any(|l| l.contains("T1a") && l.contains("warn")),
            "{:?}",
            loose.lines
        );
    }

    /// Covers: [T2b] the four launch argument sets of `idle-matrix` are the four combinations, each once
    #[test]
    fn idle_matrix_runs_each_flag_combination_exactly_once() {
        let sets = idle_matrix_args();
        assert_eq!(sets.len(), 4, "{sets:?}");
        // Reduce every set to (has -multi, has -NSAppSleepDisabled YES): the pairs must be all four, none twice
        let mut pairs: Vec<(bool, bool)> = sets
            .iter()
            .map(|args| {
                (
                    args.iter().any(|a| a == "-multi"),
                    args.windows(2)
                        .any(|w| w[0] == "-NSAppSleepDisabled" && w[1] == "YES"),
                )
            })
            .collect();
        pairs.sort_unstable();
        assert_eq!(
            pairs,
            vec![(false, false), (false, true), (true, false), (true, true)],
            "{sets:?}"
        );
        // Every set is a silent start, and the two named scenarios use the same spellings
        assert!(
            sets.iter().all(|args| args.iter().any(|a| a == "-silent")),
            "{sets:?}"
        );
        assert_eq!(launch_args(Scenario::IdleReal), vec!["-silent".to_owned()]);
        assert!(sets.contains(&launch_args(Scenario::IdleTray)), "{sets:?}");
    }

    /// Covers: [T1a] a seeded personal folder shows no start screen, except in `idle-first-run`
    #[test]
    fn only_idle_first_run_leaves_the_start_screen_on() {
        let root = std::env::temp_dir().join(format!("sx-resource-seed-{}", std::process::id()));
        // Every scenario that launches the app gets its own empty folder, seeded the way the scenario says
        for scenario in Scenario::ALL.iter().copied().filter(|s| s.launches_app()) {
            let folder = root.join(scenario.name());
            std::fs::create_dir_all(&folder).unwrap();
            seed_personal_folder(&folder, scenario).unwrap();
            let file = folder.join("ApplicationConfig.json");
            // The one scenario that keeps the start screen has no seed; every other one has it
            if scenario == Scenario::IdleFirstRun {
                // The first-run state: no file, so the app opens its start screen
                assert!(!file.exists(), "{} wrote {file:?}", scenario.name());
            } else {
                let text = std::fs::read_to_string(&file)
                    .unwrap_or_else(|e| panic!("{}: no seed: {e}", scenario.name()));
                let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
                assert_eq!(doc["ShowStartScreen"], false, "{}: {text}", scenario.name());
                // The after-capture job only saves, so a capture never overwrites the owner's clipboard
                assert_eq!(
                    doc["DefaultTaskSettings"]["AfterCaptureJob"],
                    "SaveImageToFile",
                    "{}: {text}",
                    scenario.name()
                );
                assert_eq!(
                    doc["DefaultTaskSettings"]["UseDefaultAfterCaptureJob"], true,
                    "{text}"
                );
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// What `top -l 2 -s 10` printed for the real `-silent` launch on 2026-12-18 (raw file
    /// `logs/E-02/top-columns-raw.txt`): `IDLEW` is a counter since the launch, and the second sample carries a `+`.
    const TOP_REAL_10S: &str = "\
2026/12/18 00:32:33
Load Avg: 2.48, 3.82, 3.69
PID    %CPU IDLEW POWER #TH #PORTS
69144  0.0  83    0.0   20  293
2026/12/18 00:32:43
Load Avg: 2.26, 3.73, 3.66
PID    %CPU IDLEW POWER #TH #PORTS
69144  0.1  102+  0.1   20  293
";

    /// Covers: [T2b] the wake-ups of a window are how much the counter grew between the two samples, not the counter
    #[test]
    fn wakeups_of_a_window_are_the_growth_of_the_counter_between_the_two_samples() {
        let samples = parse_top_samples(TOP_REAL_10S).unwrap();
        // Two samples were printed: the counter at the start (83) and at the end (102+)
        assert_eq!(samples.len(), 2, "{samples:?}");
        assert_eq!(samples[0].idle_wakeups, 83);
        assert_eq!(samples[1].idle_wakeups, 102);
        // 19 wake-ups in the 10 s: 1.9 a second, where reading the last row alone would say 102
        assert_eq!(wakeups_in_window(&samples).unwrap(), 19);
        // One sample is not a window
        assert!(wakeups_in_window(&samples[..1]).is_err());
    }

    /// The hard gate and the goal of each gate id, typed from the table of plan v6 §1.2
    /// (`docs/plan/v6/PLAN_v6_improve_resource_consume.md` lines 179 to 197), never read from the budgets file.
    /// T1d and T3a carry the first number of their pair (1x display, p50); T4b is split into gzip and xz.
    /// T4c ("≤ binary + 2 MB", no goal) and T4d (the ratchet) have no number to type; the test checks that they carry none.
    const PLAN_GATES: [(&str, f64, f64); 18] = [
        ("T1a", 40.0, 30.0),
        ("T1b", 60.0, 40.0),
        ("T1c", 3.0, 1.0),
        ("T1d", 55.0, 45.0),
        ("T1e", 2.0, 0.0),
        ("T2a", 0.05, 0.01),
        ("T2b", 1.0, 0.2),
        ("T2c", 0.0, 0.0),
        ("T2d", 12.0, 9.0),
        ("T3a", 200.0, 120.0),
        ("T3b", 300.0, 200.0),
        ("T3c", 200.0, 150.0),
        ("T3d", 100.0, 50.0),
        ("T3e", 150.0, 100.0),
        ("T3f", 0.30, 0.15),
        ("T4a", 38.0, 30.0),
        ("T4b-gzip", 17.0, 14.0),
        ("T4b-xz", 11.0, 9.0),
    ];

    /// The budgets file exactly as `cargo xtask resource --check` reads it by default.
    const BUDGETS: &str = include_str!("../budgets/resource.toml");

    /// Covers: [REQ-PROC1][T3e] the budgets file holds the hard gate and the goal of the plan's §1.2 for every gate id
    #[test]
    fn the_budgets_file_matches_the_plan_gates() {
        let doc: toml::Value = BUDGETS.parse().unwrap();
        let rows = doc["gate"].as_array().unwrap();
        // Count what was compared: a gate that checks nothing is not a pass (V6 EC12)
        let mut checked = 0;
        // One comparison per row of the plan's table
        for (id, hard, goal) in PLAN_GATES {
            // A missing row is a failure that names the id
            let row = rows
                .iter()
                .find(|r| r["id"].as_str() == Some(id))
                .unwrap_or_else(|| panic!("the budgets file has no row {id}"));
            assert_eq!(row["hard"].as_float(), Some(hard), "{id}: hard gate");
            assert_eq!(row["goal"].as_float(), Some(goal), "{id}: goal");
            checked += 1;
        }
        assert_eq!(checked, 18, "rows compared");
        // T4d is the ratchet on T4a: it reads T4a's value and has no hard gate or goal of its own
        let t4d = rows.iter().find(|r| r["id"].as_str() == Some("T4d")).unwrap();
        assert_eq!(t4d["metric"].as_str(), Some("T4a"));
        assert!(t4d.get("hard").is_none() && t4d.get("goal").is_none());
        // T4c is "≤ binary + 2 MB" with the goal "–" (V6:196): the plan gives no number, so the row has neither a hard gate nor a goal
        let t4c = rows.iter().find(|r| r["id"].as_str() == Some("T4c")).unwrap();
        assert!(t4c.get("hard").is_none(), "T4c: the plan has no hard number");
        assert!(t4c.get("goal").is_none(), "T4c: the plan has no goal");
        // 18 gates + T4c + T4d: a row the plan does not name would be a gate nobody approved
        assert_eq!(rows.len(), 20, "rows in the budgets file");
    }
}
