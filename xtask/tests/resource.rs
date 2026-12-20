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
    use super::resource::quiet::{busy_processes, describe_load, load_from, load_json};
    use super::resource::report::{Metrics, Outcome, Run, check_in_scope, render_report, results_json};
    use super::resource::sample::{
        Footprint, MacSampler, ProcessSample, Sampler, parse_footprint, parse_top_samples, rows_under_header,
        wakeups_in_window,
    };
    use super::resource::scenario::{
        Scenario, SoakPhase, Workspace, gate_metrics, idle_matrix_args, launch_args, launch_env, record,
        sample_file_name, save_sample, seed_personal_folder, stored_label,
    };
    use super::resource::{commit_label, results_file_name, soak_phase};

    /// One mebibyte: `footprint` prints its sizes in powers of 1024.
    const MIB: u64 = 1024 * 1024;

    /// A real `top -l 2 -s 3 -n 8 -o cpu -stats pid,command,cpu` output of the owner's machine (2026-12-19 23:17): the first
    /// sample is "since launch" (all 0.0), the second is the 3 s window.
    const TOP_REAL: &str = r#"Processes: 654 total, 5 running, 649 sleeping, 3884 threads 
2026/12/19 23:17:35
Load Avg: 6.57, 5.53, 5.02 
CPU usage: 14.8% user, 15.66% sys, 70.25% idle 
SharedLibs: 462M resident, 101M data, 85M linkedit.
MemRegions: 874966 total, 5960M resident, 161M private, 1230M shared.
PhysMem: 15G used (1995M wired, 4034M compressor), 95M unused.
VM: 369T vsize, 57G framework vsize, 509708(0) swapins, 812083(0) swapouts.
Networks: packets: 126462472/54G in, 109783842/31G out.
Disks: 257799037/4145G read, 48639503/1845G written.

PID    COMMAND          %CPU
99980  adb              0.0 
99306  containermanager 0.0 
99305  ctkd             0.0 
99303  adid             0.0 
99278  keychainsharingm 0.0 
99277  akd              0.0 
98975  PerfPowerService 0.0 
97903  audioanalyticsd  0.0 
Processes: 645 total, 4 running, 641 sleeping, 3838 threads 
2026/12/19 23:17:38
Load Avg: 6.52, 5.54, 5.02 
CPU usage: 22.21% user, 8.13% sys, 69.64% idle 
SharedLibs: 462M resident, 101M data, 85M linkedit.
MemRegions: 629 total, 25M resident, 161M private, 1249M shared.
PhysMem: 15G used (2080M wired, 4028M compressor), 198M unused.
VM: 365T vsize, 57G framework vsize, 509708(0) swapins, 812083(0) swapouts.
Networks: packets: 126462910/54G in, 109784288/31G out.
Disks: 257801049/4145G read, 48639851/1845G written.

PID    COMMAND          %CPU
22556  e2e_layout-67508 24.3
200    WindowServer     20.5
801    Finder           15.0
50842  Code Helper (Ren 11.3
0      kernel_task      8.9 
554    BiomeAgent       5.0 
1304   duetexpertd      3.5 
55848  top              3.3 
"#;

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
        let broken = check_in_scope(&budget(40), &[RESULTS_47.to_owned()], None).unwrap();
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
        let loose = check_in_scope(&budget(50), &[RESULTS_47.to_owned()], None).unwrap();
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

    /// Real `ps -M -p <pid>` output (the Finder of this Mac, 2026-12-19; only the user name is replaced): the first row is the
    /// header, the second is the process with its first thread, every other row is one more thread: 10 threads.
    const PS_M_TEN_THREADS: &str = "\
USER   PID   TT   %CPU STAT PRI     STIME     UTIME COMMAND
user    801   ??    0.1 S    46T   1:59.49  21:16.30 /System/Library/CoreServices/Finder.app/Contents/MacOS/Finder
       801         0.0 S    46T   2:48.11   2:41.78 
       801         0.0 S    31T   0:00.01   0:00.00 
       801         3.7 R     4T   0:52.87   0:34.04 
       801         0.0 S    37T   0:13.54   0:09.83 
       801         0.3 S    31T   0:03.55   0:02.29 
       801         0.0 S    20T   0:00.28   0:00.17 
       801         8.0 S    20T   0:01.61   0:00.99 
       801         0.3 R    20T   0:00.53   0:00.37 
       801         0.0 S    46T   0:00.00   0:00.00 
";

    /// Covers: [T2d][PROC2] card P-04 / G-14: the threads of every `idle-matrix` variant reach the report as a non-zero number.
    /// The real `ps -M` output is counted, stored by `record`, grouped by `results_json` and printed by `render_report`.
    #[test]
    fn idle_matrix_reports_threads_for_every_variant() {
        // 1. The count itself: the real output above lists 10 threads, a header alone or nothing lists none
        assert_eq!(rows_under_header(PS_M_TEN_THREADS), 10);
        assert_eq!(
            rows_under_header("USER PID TT %CPU STAT PRI STIME UTIME COMMAND\n"),
            0
        );
        assert_eq!(rows_under_header(""), 0);
        assert_eq!(rows_under_header("\n\n"), 0);
        // 2. One run per variant of the matrix, sampled at +100 s like the scenario does, with the real thread count
        let footprint = Footprint {
            total_bytes: 60 << 20,
            categories: Default::default(),
        };
        let process = ProcessSample {
            rss_kb: 150_000,
            cpu_ms: 400,
            threads: rows_under_header(PS_M_TEN_THREADS),
            fds: 40,
        };
        let mut outcome = Outcome::default();
        // Every argument set of the matrix gets a run, as `matrix` does
        for args in idle_matrix_args() {
            let mut metrics = Metrics::new();
            record(&mut metrics, "test", "100s", &footprint, &process);
            outcome.runs.push(Run {
                label: args.join(" "),
                metrics,
            });
        }
        // 3. The JSON groups: every variant has a thread median that is not 0 (the E-09 table showed 0 for all four)
        let json = results_json("idle-matrix", "x", "x", "x", &outcome);
        let groups = json["groups"]
            .as_object()
            .expect("four variants make four groups");
        assert_eq!(groups.len(), 4, "{groups:?}");
        // One group per variant
        for (label, group) in groups {
            assert_eq!(
                group["median"]["threads_100s"].as_f64(),
                Some(10.0),
                "variant {label}"
            );
        }
        // 4. The Markdown report prints that row under each variant, so the reader sees it without opening the JSON
        let report = render_report(&[json], None);
        assert_eq!(
            report.matches("| threads_100s | 10.00 | 10.00 | 10.00 |").count(),
            4,
            "{report}"
        );
    }

    /// Covers: [PROC1] rule N1 / R-01: the runs of `idle-real` are one group: three runs have a median, so `--check` can read
    /// the gate (before, each run was labelled `run n`, the report made three groups and left the median empty)
    #[test]
    fn three_idle_real_runs_have_one_median_and_a_matrix_keeps_its_variants() {
        let mut outcome = Outcome::default();
        // Three launches, as `idle` makes them: named `run n` for the console, stored under the scenario's own label
        for (n, mb) in [(1, 41.0), (2, 42.0), (3, 39.0)] {
            let mut metrics = Metrics::new();
            metrics.insert("T1a".to_owned(), Some(mb));
            outcome.runs.push(Run {
                label: stored_label(Scenario::IdleReal, &format!("run {n}")),
                metrics,
            });
        }
        let json = results_json("idle-real", "x", "x", "x", &outcome);
        // One overall median, the middle of the three runs
        assert_eq!(json["median"]["T1a"].as_f64(), Some(41.0), "{json}");
        // The matrix is the one scenario whose label is its variant
        assert_eq!(
            stored_label(Scenario::IdleMatrix, "-silent -multi"),
            "-silent -multi"
        );
    }

    /// The metrics of an `idle-real` run as `record` writes them: the footprint (MB) at each sample and at the end.
    fn idle_real_metrics(samples: [(&str, f64); 6]) -> Metrics {
        // One entry per sample, under the names the report reads
        samples
            .into_iter()
            .map(|(name, mb)| (name.to_owned(), Some(mb)))
            .collect()
    }

    /// Covers: [T1a][T1b] decision D16 (owner, 2026-12-19): T1a is the highest footprint from +30 s to the end of the window;
    /// the +5 s and +15 s samples belong to T1b and never to T1a
    #[test]
    fn t1a_is_reduced_by_the_rule_of_d16() {
        // The E-09 base runs: 74 MB at +30 s and +60 s, 57 at +90 s, 49 at the end; 100 MB at +5 s and 87 at +15 s
        let mut metrics = idle_real_metrics([
            ("footprint_5s_mb", 100.0),
            ("footprint_15s_mb", 87.0),
            ("footprint_30s_mb", 74.0),
            ("footprint_60s_mb", 74.0),
            ("footprint_90s_mb", 57.0),
            ("footprint_end_mb", 49.0),
        ]);
        gate_metrics(Scenario::IdleReal, &[5, 15, 30, 60, 90], &mut metrics);
        // The highest sample of the window, not the settled end value (49) and not the early spike (100)
        assert_eq!(metrics["T1a"], Some(74.0));
        assert_eq!(metrics["T1b"], Some(100.0));
        // When the end of the window is the highest sample it counts: a late growth must not hide
        let mut late = idle_real_metrics([
            ("footprint_5s_mb", 50.0),
            ("footprint_15s_mb", 45.0),
            ("footprint_30s_mb", 40.0),
            ("footprint_60s_mb", 41.0),
            ("footprint_90s_mb", 42.0),
            ("footprint_end_mb", 48.0),
        ]);
        gate_metrics(Scenario::IdleReal, &[5, 15, 30, 60, 90], &mut late);
        assert_eq!(late["T1a"], Some(48.0));
    }

    /// Covers: [T1a] a `--check` line carries the minimum, the median and the maximum of the runs (V6 §1.2 borderline rule)
    #[test]
    fn check_prints_min_median_and_max_of_the_runs() {
        // Three runs of idle-real: 46, 47 and 52 MB; the median 47 is what the gate reads
        let results = r#"{"scenario":"idle-real","runs":[],"min":{"T1a":46.0},"median":{"T1a":47.0},"max":{"T1a":52.0},"p50":{},"p95":{}}"#;
        let verdict = check_in_scope(&budget(40), &[results.to_owned()], None).unwrap();
        // The failing line names the gate and shows the spread, so a borderline verdict can be read from it
        assert!(
            verdict
                .lines
                .iter()
                .any(|l| l.contains("T1a") && l.contains("min 46.00 / median 47.00 / max 52.00")),
            "{:?}",
            verdict.lines
        );
        // A results file without min and max (older runs) still gets a line, with the median only
        let old = check_in_scope(&budget(40), &[RESULTS_47.to_owned()], None).unwrap();
        assert!(
            old.lines
                .iter()
                .any(|l| l.contains("47.00") && !l.contains("min ")),
            "{:?}",
            old.lines
        );
    }

    /// Covers: [PROC2] owner decision D25 (2026-12-19): every timed launch gets an EMPTY `HOME`, so a new release binary never
    /// waits on a Keychain dialog (N-21); the seeded personal and documents folders stay as RR-2 says
    #[test]
    fn a_timed_launch_runs_with_an_empty_home_of_its_own() {
        let ws = Workspace::new().unwrap();
        let env: std::collections::BTreeMap<_, _> = launch_env(&ws).into_iter().collect();
        // 1. HOME is there, is a folder the harness created, holds nothing, and is not the home of the person running the test
        let home = std::path::PathBuf::from(env.get("HOME").expect("a timed launch must set HOME"));
        assert!(home.is_dir(), "{home:?}");
        assert_eq!(
            std::fs::read_dir(&home).unwrap().count(),
            0,
            "{home:?} must start empty"
        );
        let real = std::env::var_os("HOME").map(std::path::PathBuf::from);
        assert_ne!(
            Some(home.clone()),
            real,
            "the launch must not inherit the real HOME"
        );
        // 2. It lives inside the workspace, so dropping the workspace removes it with everything else
        assert!(home.starts_with(&ws.root), "{home:?} is outside {:?}", ws.root);
        // 3. The rest of RR-2 is unchanged: the seeded folders and the two perf variables
        assert_eq!(
            env.get("SHAREX_PERSONAL_FOLDER").map(std::path::PathBuf::from),
            Some(ws.personal())
        );
        assert!(env.contains_key("SHAREX_DOCUMENTS_FOLDER") && env.contains_key("SHAREX_PERF_FILE"));
        assert_eq!(env.get("SHAREX_PERF").and_then(|v| v.to_str()), Some("1"));
    }

    /// Two broken gates, one of each scope: T4a (binary size, `ci`) at 41 MB over 38 and T3a (latency, `local`) at 300 ms over 200.
    const TWO_ROWS: &str = "[[gate]]\nid = \"T4a\"\nunit = \"MB\"\nhard = 38.0\nscope = \"ci\"\n\n[[gate]]\nid = \"T3a\"\nunit = \"ms\"\nhard = 200.0\nscope = \"local\"\n";

    /// A results file of one scenario with the given medians.
    fn results_of(scenario: &str, medians: &str) -> String {
        format!(r#"{{"scenario":"{scenario}","runs":[],"median":{{{medians}}},"p50":{{}},"p95":{{}}}}"#)
    }

    /// Covers: [PROC1][T4d] card U-10 (X1): in the CI job a broken `ci` row fails the job and a broken `local` row only warns;
    /// on the owner's machine (no scope given) every row is enforced as before
    #[test]
    fn a_ci_scope_row_fails_the_job_and_a_local_scope_row_only_warns() {
        let both = [
            results_of("size", r#""T4a":41.0"#),
            results_of("start-silent", r#""T3a":300.0"#),
        ];
        // 1. Both rows are broken in the CI job: the job fails because of T4a, and T3a is a warning that says why
        let ci = check_in_scope(TWO_ROWS, &both, Some("ci")).unwrap();
        assert_eq!(ci.exit_code, 1, "{:?}", ci.lines);
        assert!(
            ci.lines.iter().any(|l| l.starts_with("FAIL  T4a")),
            "{:?}",
            ci.lines
        );
        assert!(
            ci.lines
                .iter()
                .any(|l| l.starts_with("warn  T3a") && l.contains("local")),
            "{:?}",
            ci.lines
        );
        assert!(
            !ci.lines.iter().any(|l| l.starts_with("FAIL  T3a")),
            "{:?}",
            ci.lines
        );
        // 2. Only the local row is broken: the CI job passes
        let only_local = [
            results_of("size", r#""T4a":30.0"#),
            results_of("start-silent", r#""T3a":300.0"#),
        ];
        let ci = check_in_scope(TWO_ROWS, &only_local, Some("ci")).unwrap();
        assert_eq!(ci.exit_code, 0, "{:?}", ci.lines);
        // 3. The owner's machine judges every row: the same results fail on T3a
        let local = check_in_scope(TWO_ROWS, &only_local, None).unwrap();
        assert_eq!(local.exit_code, 1, "{:?}", local.lines);
        assert!(
            local.lines.iter().any(|l| l.starts_with("FAIL  T3a")),
            "{:?}",
            local.lines
        );
    }

    /// Covers: [PROC1] a row without a `scope` is a `local` one: a gate nobody classified never turns the CI job red
    #[test]
    fn a_row_without_a_scope_is_local() {
        // A binary-size row with no `scope` line, 3 MB over its gate
        let budget = "[[gate]]\nid = \"T4a\"\nunit = \"MB\"\nhard = 38.0\n";
        let results = [results_of("size", r#""T4a":41.0"#)];
        // In the CI job it does not fail the job ...
        let ci = check_in_scope(budget, &results, Some("ci")).unwrap();
        assert_eq!(ci.exit_code, 0, "{:?}", ci.lines);
        // ... and it is still reported, as a warning
        assert!(
            ci.lines.iter().any(|l| l.starts_with("warn  T4a")),
            "{:?}",
            ci.lines
        );
    }

    /// Covers: [PROC1][REQ-T4d] every row of the budgets file carries the scope plan v6 section 5.7 (X1) gives it: the gates that
    /// do not depend on the speed of the machine (footprints, wake-ups, frames, threads, binary size) are `ci`; latency and
    /// CPU share and CPU time are `local`
    #[test]
    fn every_gate_row_has_the_scope_of_plan_x1() {
        let doc: toml::Table = BUDGETS.parse().unwrap();
        let rows = doc["gate"].as_array().unwrap();
        // The scope of each id, typed from X1 (not read from the file): the rows named by its list are `ci`, except the three
        // absolute size rows, which the owner moved to `local` on 2026-12-19 (QUESTIONS S4, answer "only no-regression
        // rows"): a binary that is 49.9 MB against 38 MB would keep the job red; the ratchet row T4d is what guards size in CI
        let expected = [
            ("T1a", "ci"),
            ("T1b", "ci"),
            ("T1c", "ci"),
            ("T1d", "ci"),
            ("T1e", "ci"),
            ("T2a", "local"),
            ("T2b", "ci"),
            ("T2c", "ci"),
            ("T2d", "ci"),
            ("T3a", "local"),
            ("T3b", "local"),
            ("T3c", "local"),
            ("T3d", "local"),
            ("T3e", "local"),
            ("T3f", "local"),
            ("T4a", "local"),
            ("T4b-gzip", "local"),
            ("T4b-xz", "local"),
            ("T4c", "ci"),
            ("T4d", "ci"),
        ];
        // Every expected id has a row with exactly that scope
        for (id, scope) in expected {
            let row = rows
                .iter()
                .find(|r| r["id"].as_str() == Some(id))
                .unwrap_or_else(|| panic!("no row {id}"));
            assert_eq!(
                row.get("scope").and_then(toml::Value::as_str),
                Some(scope),
                "{id}"
            );
        }
        // A row that the plan does not name would be an unclassified gate
        assert_eq!(rows.len(), expected.len());
    }

    /// The arguments of a run, as `cargo xtask resource` receives them
    fn argv(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|p| (*p).to_owned()).collect()
    }

    /// Covers: [PROC1] row N-22: a run of another build is labelled with that build's commit, and git is not asked then
    #[test]
    fn a_commit_flag_labels_the_run_with_the_commit_of_the_binary() {
        // The checkout's HEAD must not even be read when the flag names the commit
        let label = commit_label(&argv(&["--scenario", "size", "--commit", "48df4d2a"]), || {
            panic!("the checkout's HEAD was read although --commit was given")
        })
        .unwrap();
        assert_eq!(label, "48df4d2a");
    }

    /// Covers: [PROC1] row N-22: without the flag the label stays the checkout's HEAD, as before
    #[test]
    fn without_the_commit_flag_the_label_is_the_head_of_the_checkout() {
        let label = commit_label(&argv(&["--scenario", "size"]), || "da702aad".to_owned()).unwrap();
        assert_eq!(label, "da702aad");
    }

    /// Covers: [PROC1] row N-22: a label is a plain id; anything else would reach the JSON and the report as it is
    #[test]
    fn a_commit_label_that_is_not_a_plain_id_is_refused() {
        // Empty, a space, a path, a quote, a shell substitution and a label one character too long
        let long = "a".repeat(41);
        // Every bad label is tried on its own
        for bad in ["", "a b", "../x", "x\"y", "$(id)", long.as_str()] {
            let refused = commit_label(&argv(&["--commit", bad]), || "head".to_owned());
            // Each is an error that names the flag, never a label
            let message = refused.expect_err(bad);
            assert!(message.contains("--commit"), "{bad:?}: {message}");
        }
        // A full 40-character id and a tag-like name are fine
        let full = "a".repeat(40);
        assert_eq!(
            commit_label(&argv(&["--commit", &full]), || "head".to_owned()).unwrap(),
            full
        );
        assert_eq!(
            commit_label(&argv(&["--commit", "v6-base_1.0"]), || "head".to_owned()).unwrap(),
            "v6-base_1.0"
        );
        // The flag at the end of the line has no value
        let message = commit_label(&argv(&["--commit"]), || "head".to_owned()).unwrap_err();
        assert!(message.contains("--commit needs a value"), "{message}");
    }

    /// Covers: [PROC1] row N-26: the phase says which steps the soak makes; the default is the whole soak of plan §1.1
    #[test]
    fn the_soak_phase_selects_the_captures_the_editor_cycles_or_both() {
        // No flag: both halves, as the gate run has always done
        let none = soak_phase(&argv(&["--scenario", "soak-35"]), Scenario::Soak35).unwrap();
        assert_eq!(none, SoakPhase::Both);
        // Each name selects its own steps and nothing else
        let captures = soak_phase(&argv(&["--phase", "captures"]), Scenario::Soak35).unwrap();
        assert_eq!(
            (captures.includes_captures(), captures.includes_editor()),
            (true, false)
        );
        let editor = soak_phase(&argv(&["--phase", "editor"]), Scenario::Soak35).unwrap();
        assert_eq!(
            (editor.includes_captures(), editor.includes_editor()),
            (false, true)
        );
        let both = soak_phase(&argv(&["--phase", "both"]), Scenario::Soak35).unwrap();
        assert_eq!((both.includes_captures(), both.includes_editor()), (true, true));
        // The name written back is the one that was read
        for phase in [SoakPhase::Both, SoakPhase::Captures, SoakPhase::Editor] {
            assert_eq!(SoakPhase::parse(phase.name()), Some(phase));
        }
    }

    /// Covers: [PROC1] row N-26: a phase the run does not know is refused by name, and only `soak-35` takes one
    #[test]
    fn an_unknown_phase_or_a_phase_on_another_scenario_is_refused() {
        // A misspelt, an empty and a shell-looking value
        for bad in ["capture", "", "$(id)", "Captures"] {
            let message = soak_phase(&argv(&["--phase", bad]), Scenario::Soak35).expect_err(bad);
            assert!(message.contains("--phase"), "{bad:?}: {message}");
        }
        // The flag without a value
        let message = soak_phase(&argv(&["--phase"]), Scenario::Soak35).unwrap_err();
        assert!(message.contains("--phase needs a value"), "{message}");
        // A scenario that has no phases must not silently ignore the flag
        let message = soak_phase(&argv(&["--phase", "editor"]), Scenario::IdleReal).unwrap_err();
        assert!(message.contains("soak-35"), "{message}");
    }

    /// Covers: [PROC1] row N-26: a half soak writes its own results file, so it cannot replace the file of the whole soak
    #[test]
    fn a_half_soak_has_its_own_results_file() {
        // The whole soak keeps the name every other tool reads
        assert_eq!(
            results_file_name(Scenario::Soak35, SoakPhase::Both),
            "soak-35.json"
        );
        // The halves are told apart by the phase
        assert_eq!(
            results_file_name(Scenario::Soak35, SoakPhase::Captures),
            "soak-35-captures.json"
        );
        assert_eq!(
            results_file_name(Scenario::Soak35, SoakPhase::Editor),
            "soak-35-editor.json"
        );
        // A scenario without phases is unchanged whatever the phase value is
        assert_eq!(
            results_file_name(Scenario::IdleReal, SoakPhase::Both),
            "idle-real.json"
        );
    }

    /// Covers: [PROC1] row N-26: a sample file names the phase, the run, the point and the tool, and two samples never share one
    #[test]
    fn a_sample_file_name_holds_the_phase_the_run_the_point_and_the_tool() {
        assert_eq!(
            sample_file_name(SoakPhase::Captures, 2, "s0", "footprint"),
            "captures-run2-s0-footprint.txt"
        );
        // Every part changes the name
        let base = sample_file_name(SoakPhase::Both, 1, "s0", "vmmap");
        // Each variant differs from the base in exactly one part: phase, run, point or tool
        for other in [
            sample_file_name(SoakPhase::Editor, 1, "s0", "vmmap"),
            sample_file_name(SoakPhase::Both, 2, "s0", "vmmap"),
            sample_file_name(SoakPhase::Both, 1, "s1", "vmmap"),
            sample_file_name(SoakPhase::Both, 1, "s0", "footprint"),
        ] {
            assert_ne!(base, other);
        }
    }

    /// Covers: [PROC1] row N-26: a sample is written into a folder that did not exist, and its text is kept as it is
    #[test]
    fn a_sample_is_saved_into_a_new_folder_as_it_is() {
        // A folder name no other test uses
        let dir = std::env::temp_dir().join(format!("sx-n26-sample-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // The text includes characters a careless writer would change
        let text = "Footprint: 49 MB\n  Dirty  Clean\n\ttab and unicode \u{2192}\n";
        save_sample(&dir.join("deeper"), "captures-run1-s0-footprint.txt", text).unwrap();
        let back =
            std::fs::read_to_string(dir.join("deeper").join("captures-run1-s0-footprint.txt")).unwrap();
        assert_eq!(back, text);
        // Clean up
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Covers: [PROC1] row N-26: the raw text of `footprint` and `vmmap -summary` of a live process, not a parsed number
    #[cfg(target_os = "macos")]
    #[test]
    fn the_mac_sampler_returns_the_raw_text_of_footprint_and_vmmap_for_a_live_process() {
        // This test process is the live process; no app is needed
        let pid = std::process::id();
        let footprint = MacSampler.footprint_text(pid).unwrap();
        // `footprint -p` prints the per-category table with its `Category` header
        assert!(footprint.contains("Footprint"), "{footprint}");
        assert!(footprint.contains("Category"), "{footprint}");
        let vmmap = MacSampler.vmmap_summary(pid).unwrap();
        // `vmmap -summary` prints the region table; the full listing has no such header
        assert!(vmmap.contains("REGION TYPE"), "{vmmap}");
        assert!(vmmap.contains("TOTAL"), "{vmmap}");
        // The full listing starts with the regions of the process and runs to hundreds of lines; the summary has neither
        assert!(
            !vmmap.contains("Non-writable regions"),
            "the full listing was kept: {vmmap}"
        );
    }

    /// Covers: [PROC1] row N-27: only the last sample of `top` counts, and the command keeps the spaces `top` printed
    #[test]
    fn the_quiet_check_reads_the_last_sample_of_a_real_top_output() {
        // 654 processes ran; the second sample names five above 5 %, in the order `top` printed them
        let busy = busy_processes(TOP_REAL, 5.0, 1).unwrap();
        let pids: Vec<u32> = busy.iter().map(|b| b.pid).collect();
        assert_eq!(pids, vec![22556, 200, 801, 50842, 0], "{busy:?}");
        assert_eq!(busy[0].command, "e2e_layout-67508");
        assert!((busy[0].cpu_percent - 24.3).abs() < f64::EPSILON);
        // `top` cuts the name to its column; the space inside it stays
        assert_eq!(busy[3].command, "Code Helper (Ren");
        // A busy first sample (since launch) and a calm second one is a quiet machine
        let calm = "PID    COMMAND          %CPU\n801    Finder           76.5\nPID    COMMAND          %CPU\n801    Finder           0.4\n";
        assert!(busy_processes(calm, 5.0, 1).unwrap().is_empty());
    }

    /// Covers: [PROC1] row N-27: the limit is "above 5 %", so exactly 5.0 is still quiet
    #[test]
    fn exactly_the_limit_is_still_quiet_and_a_tenth_above_is_not() {
        let text = "PID    COMMAND          %CPU\n10     a                5.0\n11     b                5.1\n";
        let busy = busy_processes(text, 5.0, 1).unwrap();
        // Only the process above the limit is named
        assert_eq!(busy.iter().map(|b| b.pid).collect::<Vec<_>>(), vec![11]);
    }

    /// Covers: [PROC1] row N-27: the harness itself and `top` are not "another process"
    #[test]
    fn the_harness_and_top_do_not_make_the_machine_busy() {
        let text = "PID    COMMAND          %CPU\n4242   xtask            90.0\n4243   top              40.0\n4244   other            7.0\n";
        // 4242 is this harness; `top` is the tool that reads the numbers
        let busy = busy_processes(text, 5.0, 4242).unwrap();
        assert_eq!(busy.iter().map(|b| b.pid).collect::<Vec<_>>(), vec![4244]);
    }

    /// Covers: [PROC1] row N-27: an answer that holds no sample is an error, never "quiet"
    #[test]
    fn a_top_answer_without_a_sample_is_an_error_and_not_a_quiet_machine() {
        // Empty, text without a header and a header without a row
        for bad in ["", "hello\nworld\n", "PID    COMMAND          %CPU\n"] {
            let refused = busy_processes(bad, 5.0, 1);
            // Each is an error that says what was missing
            assert!(refused.is_err(), "{bad:?} was read as {refused:?}");
        }
    }

    /// Covers: [PROC1] rule N1 (owner instruction of 2026-12-20): the load around a run is recorded as information: the `uptime`
    /// line and the busiest few processes, the harness and `top` left out, never more than five
    #[test]
    fn the_load_keeps_the_uptime_line_and_the_five_busiest_processes() {
        let load = load_from("load averages: 3.90 4.04 4.17", Ok(TOP_REAL.to_owned()), 1);
        // The uptime line is kept as it was read
        assert_eq!(load.uptime, "load averages: 3.90 4.04 4.17");
        // Five of the second sample's processes, in the order `top` printed them (busiest first)
        let pids: Vec<u32> = load.busiest.iter().map(|b| b.pid).collect();
        assert_eq!(pids.len(), 5, "{load:?}");
        assert_eq!(pids[0], 22556, "{load:?}");
        assert!(load.unreadable.is_none());
        // The line for the log names the uptime and the first process
        let line = describe_load(&load);
        assert!(
            line.starts_with("load: load averages: 3.90 4.04 4.17; busiest: "),
            "{line}"
        );
        assert!(line.contains("e2e_layout-67508"), "{line}");
    }

    /// Covers: [PROC1] rule N1: a `top` that cannot be read does not stop a run; the load says it was not read
    #[test]
    fn a_top_that_cannot_be_read_is_a_note_and_not_an_error() {
        let load = load_from("up 1 day", Err("cannot start top: no such file".to_owned()), 1);
        assert!(load.busiest.is_empty());
        assert!(
            load.unreadable.as_deref().unwrap().contains("cannot start top"),
            "{load:?}"
        );
        let line = describe_load(&load);
        assert!(line.contains("not read"), "{line}");
        // The results file carries the note instead of a list
        let json = load_json(&load);
        assert_eq!(json["uptime"], "up 1 day");
        assert!(
            json["busiest_unreadable"]
                .as_str()
                .unwrap()
                .contains("cannot start top"),
            "{json}"
        );
    }

    /// Covers: [PROC1] rule N1: the `load` object of a results file lists pid, command and share of each process
    #[test]
    fn the_results_file_gets_the_busiest_processes_with_pid_command_and_share() {
        let text =
            "PID    COMMAND          %CPU\n801    Finder           15.0\n200    WindowServer     20.5\n";
        let load = load_from("up", Ok(text.to_owned()), 1);
        let json = load_json(&load);
        let first = &json["busiest"][0];
        assert_eq!(first["pid"], 801);
        assert_eq!(first["command"], "Finder");
        assert!((first["cpu_percent"].as_f64().unwrap() - 15.0).abs() < f64::EPSILON);
        assert_eq!(json["busiest"].as_array().unwrap().len(), 2);
        // A line of the log names both processes with their share
        let line = describe_load(&load);
        assert!(line.contains("Finder (pid 801) 15.0 %"), "{line}");
        assert!(line.contains("WindowServer (pid 200) 20.5 %"), "{line}");
    }
}
