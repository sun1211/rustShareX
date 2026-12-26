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
        Footprint, ProcessSample, parse_footprint, parse_top_samples, rows_under_header, wakeups_in_window,
    };
    use super::resource::scenario::{
        Scenario, SoakPhase, Workspace, gate_metrics, idle_matrix_args, launch_args, launch_env, record,
        sample_file_name, save_sample, seed_personal_folder, stored_label,
    };
    use super::resource::{commit_label, results_file_name, soak_phase};
    #[cfg(target_os = "macos")]
    use crate::resource::sample::MacSampler;
    #[cfg(unix)]
    use crate::resource::sample::Sampler;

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

    /// The cases of card P7-02 (plan v7): the footprint in bytes, a harness that keeps the runs that finished, a `top` that
    /// fails without ending the run, and the quiet check of D-03. The name of the module keeps `resource` in the test path.
    // Its cases start shell scripts, which Windows cannot run
    #[cfg(unix)]
    mod p7_02_resource {
        use std::cell::{Cell, RefCell};
        use std::collections::VecDeque;
        use std::os::unix::fs::PermissionsExt;
        use std::path::PathBuf;
        use std::time::Duration;

        use super::*;
        use crate::resource::quiet::{QuietPolicy, await_quiet};
        use crate::resource::sample::{TopRow, parse_physfoot};
        use crate::resource::scenario::{Ctx, idle_run, record_bytes};

        /// The OS tools of a case answering from a script. They are the boundary the harness reads, so a case can make `top` fail
        /// on cue; everything the harness does with the answers (retry, record, judge) is the real code.
        struct Fake {
            /// What each call of `top_window` answers, first call first.
            top: RefCell<VecDeque<Result<Vec<TopRow>, String>>>,
            /// How many times `top_window` was called.
            top_calls: Cell<u32>,
            /// Seconds `top_window` blocks before it answers (a real window blocks for its whole length).
            top_blocks_ms: u64,
            /// What each call of `busiest` answers.
            busiest: RefCell<VecDeque<Result<String, String>>>,
            /// The window length each `busiest` call asked for.
            busiest_windows: RefCell<Vec<u64>>,
            /// The CPU time `cpu_ms` reports next.
            cpu: Cell<u64>,
        }

        impl Fake {
            fn new() -> Fake {
                Fake {
                    top: RefCell::new(VecDeque::new()),
                    top_calls: Cell::new(0),
                    top_blocks_ms: 0,
                    busiest: RefCell::new(VecDeque::new()),
                    busiest_windows: RefCell::new(Vec::new()),
                    cpu: Cell::new(100),
                }
            }
        }

        impl Sampler for Fake {
            fn footprint(&self, _pid: u32) -> Result<Footprint, String> {
                Ok(Footprint {
                    total_bytes: 40 * MIB,
                    categories: Default::default(),
                })
            }
            fn physical_footprint_bytes(&self, _pid: u32) -> Result<(u64, &'static str), String> {
                Ok((41_000_000, "fake"))
            }
            fn process(&self, _pid: u32) -> Result<ProcessSample, String> {
                Ok(ProcessSample {
                    rss_kb: 1000,
                    cpu_ms: self.cpu.get(),
                    threads: 9,
                    fds: 30,
                })
            }
            fn cpu_ms(&self, _pid: u32) -> Result<u64, String> {
                // Each read is 10 ms later than the one before: a window of 10 ms of CPU
                self.cpu.set(self.cpu.get() + 10);
                Ok(self.cpu.get())
            }
            fn top_window(&self, _pid: u32, _seconds: u64) -> Result<Vec<TopRow>, String> {
                self.top_calls.set(self.top_calls.get() + 1);
                std::thread::sleep(Duration::from_millis(self.top_blocks_ms));
                self.top
                    .borrow_mut()
                    .pop_front()
                    .unwrap_or_else(|| Err("no more scripted answers".to_owned()))
            }
            fn footprint_text(&self, _pid: u32) -> Result<String, String> {
                Err("not scripted".to_owned())
            }
            fn vmmap_summary(&self, _pid: u32) -> Result<String, String> {
                Err("not scripted".to_owned())
            }
            fn busiest(&self, seconds: u64) -> Result<String, String> {
                self.busiest_windows.borrow_mut().push(seconds);
                self.busiest
                    .borrow_mut()
                    .pop_front()
                    .unwrap_or_else(|| Err("no more scripted answers".to_owned()))
            }
        }

        /// The two samples of a `top -l 2 -s 2` window: the counter grows from 5 to 11 wake-ups, so 3 a second.
        fn window() -> Vec<TopRow> {
            let row = |wakeups| TopRow {
                pid: 1,
                cpu_percent: 0.0,
                idle_wakeups: wakeups,
                power: 0.0,
                threads: 9,
                ports: 100,
            };
            vec![row(5), row(11)]
        }

        /// The error `top` gave on 2026-12-21 when the app was gone (row N-33).
        const NO_ROW: &str = "top: a header has no row under it";

        /// A context for `idle_run` that starts `/bin/sleep`: a real process the harness starts, samples through the fake tools
        /// and stops by its pid.
        fn ctx(fake: &Fake) -> Ctx<'_> {
            Ctx {
                bin: PathBuf::from("/bin/sleep"),
                sampler: fake,
                runs: 1,
                window_secs: Some(2),
                app_bundle: None,
                by_crate: false,
                phase: SoakPhase::Both,
                samples_dir: None,
                runs_file: None,
                hotkey: Default::default(),
            }
        }

        /// One idle run with a 1 s footprint sample and a 2 s window; `/bin/sleep 30` is the app.
        fn run_once(fake: &Fake) -> Result<Run, String> {
            idle_run(
                &ctx(fake),
                Scenario::IdleReal,
                "run 1",
                &["30".to_owned()],
                &[1],
                2,
            )
        }

        /// Covers: [P7-02][T1a] D-01: the footprint is read in bytes. The tool's line is parsed to the byte, a garbled line is an
        /// error, the exact value is stored next to the whole-MB value, and a live process (this one) is read by the real sampler
        /// to within a mebibyte of what `footprint -f bytes` prints for the same pid, and not as a whole number of mebibytes
        #[test]
        fn reads_the_footprint_in_bytes() {
            // 1. The line of `physfoot` (plan 12.1): 103.39 MiB, which `footprint` rounds to 103 MB
            assert_eq!(
                parse_physfoot("phys_footprint_bytes=108413696\n"),
                Ok(108_413_696)
            );
            // A line without the key, an empty answer and a value that is not a number are errors, never 0
            for bad in [
                "",
                "108413696\n",
                "phys_footprint_bytes=\n",
                "phys_footprint_bytes=abc\n",
            ] {
                assert!(
                    parse_physfoot(bad).is_err(),
                    "{bad:?} was read as {:?}",
                    parse_physfoot(bad)
                );
            }
            // 2. The exact value goes into the metrics next to the whole-MB value of `record`
            let footprint = Footprint {
                total_bytes: 40 * MIB,
                categories: Default::default(),
            };
            let process = ProcessSample {
                rss_kb: 1,
                cpu_ms: 1,
                threads: 1,
                fds: 1,
            };
            let mut metrics = Metrics::new();
            record(&mut metrics, "test", "30s", &footprint, &process);
            record_bytes(&mut metrics, "30s", 41_943_041);
            assert_eq!(metrics["footprint_30s_mb"], Some(40.0));
            assert_eq!(metrics["footprint_30s_bytes"], Some(41_943_041.0));
            // 3. The real sampler on a live process; it reads macOS
            #[cfg(target_os = "macos")]
            {
                let pid = std::process::id();
                let (bytes, method) = MacSampler.physical_footprint_bytes(pid).unwrap();
                let reference = std::process::Command::new("footprint")
                    .args(["-p", &pid.to_string(), "-f", "bytes"])
                    .output()
                    .unwrap();
                let reference = parse_footprint(&String::from_utf8_lossy(&reference.stdout))
                    .unwrap()
                    .total_bytes;
                assert!(
                    bytes.abs_diff(reference) <= MIB,
                    "{method}: {bytes} B against footprint -f bytes: {reference} B"
                );
                // A reading in whole megabytes would be a multiple of 1,048,576 (the chance of a byte reading being one is 1 in a million)
                assert_ne!(bytes % MIB, 0, "{method}: {bytes} B is a whole number of MiB");
            }
        }

        /// The metrics of an `idle-real` run whose +30 s sample is `bytes` (the whole-MB value of the same sample reads 40, as
        /// `footprint` would print it for a value between 39.5 and 40.5 MiB)
        fn run_with_30s_sample(bytes: u64) -> Vec<String> {
            let mut metrics = Metrics::new();
            // Every sample of the run in both units: the whole MB reads 40 at +30 s whatever the bytes are
            for (name, value) in [
                ("footprint_5s_mb", 55.0),
                ("footprint_15s_mb", 45.0),
                ("footprint_30s_mb", 40.0),
                ("footprint_60s_mb", 39.0),
                ("footprint_90s_mb", 39.0),
                ("footprint_end_mb", 39.0),
                ("footprint_5s_bytes", 55.0 * MIB as f64),
                ("footprint_15s_bytes", 45.0 * MIB as f64),
                ("footprint_30s_bytes", bytes as f64),
                ("footprint_60s_bytes", 39.0 * MIB as f64),
                ("footprint_90s_bytes", 39.0 * MIB as f64),
                ("footprint_end_bytes", 39.0 * MIB as f64),
            ] {
                metrics.insert(name.to_owned(), Some(value));
            }
            gate_metrics(Scenario::IdleReal, &[5, 15, 30, 60, 90], &mut metrics);
            let outcome = Outcome {
                runs: vec![Run {
                    label: String::new(),
                    metrics,
                }],
                notes: Vec::new(),
            };
            vec![results_json("idle-real", "x", "x", "x", &outcome).to_string()]
        }

        /// Covers: [P7-02][T1a] D-01: T1a passes when the highest sample is at most 40 x 2^20 = 41,943,040 B; one byte more fails,
        /// although both read "40 MB" in whole megabytes
        #[test]
        fn t1a_is_judged_in_bytes() {
            let over = check_in_scope(&budget(40), &run_with_30s_sample(41_943_041), None).unwrap();
            // One byte over the limit: exit 1, the line names T1a and shows the value to the digit that decides
            assert_eq!(over.exit_code, 1, "{:?}", over.lines);
            assert!(
                over.lines
                    .iter()
                    .any(|l| l.contains("T1a") && l.contains("FAIL") && l.contains("40.000001")),
                "{:?}",
                over.lines
            );
            // Exactly the limit passes (the goal of 30 only warns)
            let at = check_in_scope(&budget(40), &run_with_30s_sample(41_943_040), None).unwrap();
            assert_eq!(at.exit_code, 0, "{:?}", at.lines);
            assert!(
                at.lines.iter().any(|l| l.contains("T1a") && l.contains("warn")),
                "{:?}",
                at.lines
            );
        }

        /// Covers: [P7-02] row N-33 (plan 5, P7-02): when `top` gives no row twice in a row (the app is alive), the run is not
        /// aborted: `top` was asked twice, the run carries `failed_sample` = 1, the window metrics that came from `top` are not
        /// measured (never 0), and every other reading of the run is there, with the footprint in bytes
        #[test]
        fn top_without_a_row_is_a_failed_sample_not_an_abort() {
            let fake = Fake::new();
            fake.top
                .borrow_mut()
                .extend([Err(NO_ROW.to_owned()), Err(NO_ROW.to_owned())]);
            let run = run_once(&fake).unwrap();
            // One call and one retry, no more
            assert_eq!(fake.top_calls.get(), 2);
            assert_eq!(run.metrics["failed_sample"], Some(1.0));
            // What only `top` knows is absent, not zero
            assert_eq!(run.metrics.get("wakeups_per_s").copied().flatten(), None);
            assert_eq!(run.metrics.get("T2b").copied().flatten(), None);
            // What the other tools knew is kept: the CPU of the window from `ps`, the footprint in bytes at the end
            assert!(run.metrics["cpu_window_ms"].is_some());
            assert_eq!(run.metrics["footprint_end_bytes"], Some(41_000_000.0));
        }

        /// Covers: [P7-02] a `top` that fails once and answers on the retry is no failed sample: the window is read as usual
        #[test]
        fn a_top_that_answers_on_the_retry_is_not_a_failed_sample() {
            let fake = Fake::new();
            fake.top
                .borrow_mut()
                .extend([Err(NO_ROW.to_owned()), Ok(window())]);
            let run = run_once(&fake).unwrap();
            assert_eq!(fake.top_calls.get(), 2);
            assert_eq!(run.metrics["failed_sample"], Some(0.0));
            // Six wake-ups in a window of two seconds
            assert_eq!(run.metrics["wakeups_per_s"], Some(3.0));
        }

        /// Covers: [P7-02] a `top` that fails because the app is gone is not retried (a sample of a dead process says nothing):
        /// the run fails with the old message, so the runs that finished before it are the ones the harness keeps
        #[test]
        fn a_top_failure_with_the_app_gone_fails_the_run_without_a_retry() {
            let mut fake = Fake::new();
            // The window blocks 1.5 s; the "app" (`sh -c "sleep 2"`) is gone after 2 s, 1 s after the footprint sample
            fake.top_blocks_ms = 1500;
            fake.top
                .borrow_mut()
                .extend([Err(NO_ROW.to_owned()), Err(NO_ROW.to_owned())]);
            let ctx = Ctx {
                bin: PathBuf::from("/bin/sh"),
                ..ctx(&fake)
            };
            let failed = idle_run(
                &ctx,
                Scenario::IdleReal,
                "run 1",
                &["-c".to_owned(), "sleep 2".to_owned()],
                &[1],
                2,
            );
            let message = failed.unwrap_err();
            assert!(message.contains("the app exited"), "{message}");
            assert_eq!(fake.top_calls.get(), 1);
        }

        /// A `top -l 2 -s 30 -stats pid,command,cpu` answer: one process of the given share, in both samples.
        fn top_text(command: &str, share: &str) -> String {
            let sample = format!("PID    COMMAND          %CPU\n801    {command}           {share}\n");
            format!("{sample}{sample}")
        }

        /// Covers: [P7-02] D-03: a machine with a process above 10 % is looked at for 30 s, three times, with 10 minutes between
        /// the tries; after the third the run is taken anyway and the load says `quiet: false` after 3 tries
        #[test]
        fn a_busy_machine_is_tried_three_times_with_ten_minutes_between_then_flagged_loaded() {
            let fake = Fake::new();
            // `top` names the same busy process at all three looks
            for _ in 0..3 {
                fake.busiest
                    .borrow_mut()
                    .push_back(Ok(top_text("Finder", "68.0")));
            }
            let mut pauses = Vec::new();
            // The `uptime` line is read at every look (its clock and load averages are those of the look, not of the start)
            let mut reads = 0;
            let load = await_quiet(
                &fake,
                &QuietPolicy::D03,
                &mut || {
                    reads += 1;
                    format!("up {reads}")
                },
                &mut |d| pauses.push(d),
            );
            assert_eq!(load.uptime, "up 3");
            assert!(!load.quiet);
            assert_eq!(load.tries, 3);
            // 30 s windows, and a pause of 10 minutes after the first and the second busy try (none after the last)
            assert_eq!(*fake.busiest_windows.borrow(), vec![30, 30, 30]);
            assert_eq!(pauses, vec![Duration::from_secs(600), Duration::from_secs(600)]);
            assert_eq!(load.busiest[0].command, "Finder");
            // The results file says it
            let json = load_json(&load);
            assert_eq!(json["quiet"], false);
            assert_eq!(json["tries"], 3);
        }

        /// Covers: [P7-02] D-03: a machine that is quiet at the second look is quiet: two tries, one pause
        #[test]
        fn a_machine_that_quiets_down_is_measured_as_quiet() {
            let fake = Fake::new();
            // Busy at the first look, calm at the second
            fake.busiest
                .borrow_mut()
                .extend([Ok(top_text("Finder", "68.0")), Ok(top_text("Finder", "0.4"))]);
            let mut pauses = Vec::new();
            let load = await_quiet(&fake, &QuietPolicy::D03, &mut || "up".to_owned(), &mut |d| {
                pauses.push(d)
            });
            assert!(load.quiet);
            assert_eq!(load.tries, 2);
            assert_eq!(pauses, vec![Duration::from_secs(600)]);
            assert_eq!(load_json(&load)["quiet"], true);
        }

        /// Covers: [P7-02] D-03: "above 10 %" means exactly 10.0 is quiet and 10.1 is not (boundary), and a `top` that cannot be
        /// read is never called quiet
        #[test]
        fn ten_percent_is_the_limit_and_an_unreadable_top_is_not_quiet() {
            let once = QuietPolicy {
                tries: 1,
                ..QuietPolicy::D03
            };
            let at = Fake::new();
            at.busiest.borrow_mut().push_back(Ok(top_text("Finder", "10.0")));
            assert!(await_quiet(&at, &once, &mut || "up".to_owned(), &mut |_| {}).quiet);
            let above = Fake::new();
            above
                .busiest
                .borrow_mut()
                .push_back(Ok(top_text("Finder", "10.1")));
            assert!(!await_quiet(&above, &once, &mut || "up".to_owned(), &mut |_| {}).quiet);
            // A check that cannot read the machine must not call it quiet; it says why
            let blind = Fake::new();
            blind
                .busiest
                .borrow_mut()
                .push_back(Err("cannot start top".to_owned()));
            let load = await_quiet(&blind, &once, &mut || "up".to_owned(), &mut |_| {});
            assert!(!load.quiet);
            assert!(
                load.unreadable.as_deref().unwrap().contains("cannot start top"),
                "{load:?}"
            );
        }

        /// A results file of `idle-real` with the median T1a 47 and the given `load` block.
        fn results_with_load(load: &str) -> String {
            format!(
                r#"{{"scenario":"idle-real","commit":"x","os":"x","machine":"x","runs":[],"median":{{"T1a":47.0}},"p50":{{}},"p95":{{}},"load":{load}}}"#
            )
        }

        /// Covers: [P7-02] D-03: `--check` marks the verdict of a run taken on a loaded machine `loaded`, and a quiet run, a run
        /// without a load block and a `null` load carry no mark; the mark never changes the exit code
        #[test]
        fn a_loaded_run_is_marked_loaded_in_the_verdict() {
            let loaded = check_in_scope(
                &budget(40),
                &[results_with_load(r#"{"quiet":false,"tries":3}"#)],
                None,
            )
            .unwrap();
            assert_eq!(loaded.exit_code, 1, "{:?}", loaded.lines);
            let line = loaded.lines.iter().find(|l| l.contains("T1a")).unwrap();
            assert!(line.contains("FAIL") && line.contains("loaded"), "{line}");
            // A quiet run, an older file without a load block, and a `size` file with a null load are not marked
            for load in [r#"{"quiet":true,"tries":1}"#, "null"] {
                let plain = check_in_scope(&budget(40), &[results_with_load(load)], None).unwrap();
                assert!(
                    plain.lines.iter().all(|l| !l.contains("loaded")),
                    "{:?}",
                    plain.lines
                );
            }
            let old = check_in_scope(&budget(40), &[RESULTS_47.to_owned()], None).unwrap();
            assert!(old.lines.iter().all(|l| !l.contains("loaded")), "{:?}", old.lines);
        }

        /// An executable script in a folder of its own, and the folder; `text` gets the folder so the script can keep a counter in it.
        fn write_script(case: &str, text: impl Fn(&std::path::Path) -> String) -> (PathBuf, PathBuf) {
            // The process id keeps two test runs apart; an old folder of the same name is removed first
            let dir = std::env::temp_dir().join(format!("sx-p702-{case}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let script = dir.join("app.sh");
            std::fs::write(&script, text(&dir)).unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
            (dir, script)
        }

        /// Covers: [P7-02] row N-33: a run that fails after others finished keeps them. The "app" is a script that lives for its
        /// first four launches (the discarded start and runs 1 and 2) and exits at once on the fifth, run 3 of 3: the file of
        /// finished runs holds runs 1 and 2, the summary is built from it and says it is incomplete, and the error still comes out
        #[test]
        fn a_failed_run_keeps_the_finished_runs() {
            let (dir, script) = write_script("keep", |dir| {
                // Counts its own launches in `count`: the fourth and later ones exit at once, the others live until stopped
                format!(
                    "#!/bin/sh\nc='{}/count'\nn=$(cat \"$c\" 2>/dev/null || echo 0)\nn=$((n+1))\necho $n > \"$c\"\n[ \"$n\" -ge 4 ] && exit 1\nexec sleep 30\n",
                    dir.display()
                )
            });
            let out = dir.join("out");
            let args = argv(&[
                "--scenario",
                "start-silent",
                "--runs",
                "3",
                "--bin",
                &script.to_string_lossy(),
                "--out",
                &out.to_string_lossy(),
                "--quiet-wait",
                "0",
                "--quiet-window",
                "1",
            ]);
            let error = crate::resource::run(&args).unwrap_err();
            assert!(error.contains("the app exited"), "{error}");
            // The finished runs are in the file, one line each, in order
            let lines: Vec<serde_json::Value> = std::fs::read_to_string(out.join("start-silent.jsonl"))
                .unwrap()
                .lines()
                .map(|l| serde_json::from_str(l).unwrap())
                .collect();
            assert_eq!(lines.len(), 2, "{lines:?}");
            assert!(
                lines.iter().all(|l| l["metrics"]["cpu_5s_ms"].is_number()),
                "{lines:?}"
            );
            // The summary is built from that file and tells the reader it is not complete
            let summary: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(out.join("start-silent.json")).unwrap())
                    .unwrap();
            assert_eq!(summary["runs"].as_array().unwrap().len(), 2);
            assert_eq!(summary["runs"][0]["metrics"], lines[0]["metrics"]);
            let notes = summary["notes"].to_string();
            assert!(
                notes.contains("incomplete") && notes.contains("the app exited"),
                "{notes}"
            );
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// The cases of card P7-04 (plan v7): the real-hotkey scenario. The parts that read the app's marks and choose the key are
    /// pure; the loop runs against a real child process (a shell script that stands in for the app) and a fake keyboard, the OS
    /// boundary. The real app and the real keyboard are the card's real run.
    // Its cases start shell scripts, which Windows cannot run
    #[cfg(unix)]
    mod p7_04_resource {
        use std::cell::{Cell, RefCell};
        use std::collections::VecDeque;
        use std::io::Write;
        use std::os::unix::fs::PermissionsExt;
        use std::path::{Path, PathBuf};
        use std::time::Duration;

        use super::*;
        use crate::resource::hotkey::{
            CAPTURE_KEY, ESCAPE_KEY, HotkeyOptions, REGION_KEY, SOAK_CYCLES, SoakTiming, Timing,
            parse_frontmost, parse_winlist, split_marks, t3e_metric_name,
        };
        use crate::resource::sample::TopRow;
        use crate::resource::scenario::{Ctx, SOAK_CAPTURES, SoakPhase, run};

        /// The perf file of the real P-05 run (10 presses, 2 displays, build 4adcb05f) and the table `P-05-parse.py` printed
        /// from it: two programs, one input. The Rust parser must give the table's numbers.
        const P05_MARKS: &str = include_str!("../../docs/plan/v6/rev5/evidence/P-05-perf-marks.txt");
        const P05_TABLE: &str = include_str!("../../docs/plan/v6/rev5/evidence/P-05-t3e-split.txt");

        /// The numbers of the rows of the P-05 table: per press the five gaps, the total and the last window, in ms.
        fn p05_rows() -> Vec<[f64; 7]> {
            P05_TABLE
                .lines()
                // A row starts with the press number and has eight cells
                .filter(|l| {
                    l.trim_start().chars().next().is_some_and(|c| c.is_ascii_digit()) && l.contains('|')
                })
                .map(|l| {
                    let cells: Vec<f64> = l
                        .split('|')
                        .map(|c| c.trim().trim_end_matches("(ms)").trim().parse::<f64>().unwrap())
                        .collect();
                    // [press, gap 1..5, total, last window]
                    [
                        cells[1], cells[2], cells[3], cells[4], cells[5], cells[6], cells[7],
                    ]
                })
                .collect()
        }

        /// Covers: [P7-04] `parses_the_split_marks_of_p05`: the gaps of every press of the real P-05 perf file equal the table
        /// that `P-05-parse.py` printed from the same file (the card's fixture), and so do the medians the report quotes
        #[test]
        fn parses_the_split_marks_of_p05() {
            let presses = split_marks(P05_MARKS);
            let rows = p05_rows();
            // 1. Ten presses in the file, ten rows in the table
            assert_eq!(rows.len(), 10, "the table has ten rows");
            assert_eq!(presses.len(), 10, "ten hotkey_pressed marks in the file");
            // 2. Every number of every row, to the 0.1 ms the table prints
            for (i, (press, row)) in presses.iter().zip(&rows).enumerate() {
                let hops = press
                    .hops()
                    .unwrap_or_else(|| panic!("press {} has all six marks", i + 1));
                let got = [
                    hops.gaps[0],
                    hops.gaps[1],
                    hops.gaps[2],
                    hops.gaps[3],
                    hops.gaps[4],
                    hops.total,
                    hops.last_window,
                ];
                // Every number of the row, the five gaps, the total and the last window
                for (g, w) in got.iter().zip(row) {
                    assert!((g - w).abs() < 0.06, "press {}: {got:?} against {row:?}", i + 1);
                }
            }
            // 3. The medians the card quotes (101.4 / 87.4 / 65.5 / 140.5 ms and the total 397.6)
            let median = |at: usize| {
                let mut v: Vec<f64> = presses.iter().map(|p| p.hops().unwrap().gaps[at]).collect();
                v.sort_by(f64::total_cmp);
                (v[4] + v[5]) / 2.0
            };
            // The medians of four of the five gaps, as the card quotes them
            for (at, want) in [(0, 101.4), (2, 87.4), (3, 65.5), (4, 140.5)] {
                assert!(
                    (median(at) - want).abs() < 0.06,
                    "gap {at}: median {} against {want}",
                    median(at)
                );
            }
            let mut totals: Vec<f64> = presses.iter().map(|p| p.hops().unwrap().total).collect();
            totals.sort_by(f64::total_cmp);
            assert!(((totals[4] + totals[5]) / 2.0 - 397.6).abs() < 0.06, "{totals:?}");
        }

        /// Covers: [P7-04] a press whose capture did not finish has no hops (an unmeasured latency is never a number), a repeated
        /// mark inside one press is the second display's, and marks before the first press belong to no press
        #[test]
        fn an_incomplete_press_has_no_hops_and_a_second_window_is_not_a_second_press() {
            let text = "[perf] +1.0ms main_entered\n[perf] +50.0ms overlay_first_frame\n\
                [perf] +100.0ms hotkey_pressed\n[perf] +200.0ms hotkey_received\n[perf] +203.0ms grab_started\n\
                [perf] +290.0ms grab_done\n[perf] +350.0ms overlay_window_created\n\
                [perf] +360.0ms overlay_window_created\n[perf] +490.0ms overlay_first_frame\n\
                [perf] +5000.0ms hotkey_pressed\n[perf] +5100.0ms hotkey_received\nnot a mark line\n";
            let presses = split_marks(text);
            // 1. Two presses: the mark before the first press is ignored, the second window is no new press
            assert_eq!(presses.len(), 2, "{presses:?}");
            let first = presses[0].hops().expect("press 1 is complete");
            assert_eq!(presses[0].windows_created.len(), 2, "one window per display");
            assert!(
                (first.total - 390.0).abs() < 1e-9 && (first.last_window - 260.0).abs() < 1e-9,
                "{first:?}"
            );
            // 2. The press that stopped after hotkey_received is incomplete: no gaps and no total
            assert!(presses[1].hops().is_none(), "{:?}", presses[1]);
            assert_eq!(presses[1].total(), None);
            assert_eq!(presses[0].total(), Some(390.0));
        }

        /// Covers: [P7-04] a build from before card P-05 (`482e40c0`) writes only `hotkey_pressed` and `overlay_first_frame`:
        /// T3e (those two marks, plan v6 section 1.2) is there, the five gaps are not and stay unmeasured
        #[test]
        fn a_build_with_two_marks_gives_t3e_and_no_gaps() {
            let presses =
                split_marks("[perf] +100.0ms hotkey_pressed\n[perf] +330.5ms overlay_first_frame\n");
            assert_eq!(presses.len(), 1);
            assert_eq!(presses[0].total(), Some(230.5));
            assert!(presses[0].hops().is_none());
        }

        /// A real `lsappinfo list` excerpt (2026-12-21): the entry marked `(in front)` is Code, pid 503; the pid line of the NEXT
        /// entry (Notes, 505) must not be taken
        const LSAPPINFO: &str = r#" 5) "Wallpaper" ASN:0x0-0x11011:
    bundleID="com.apple.wallpaper.agent"
    pid = 446 token=[sess=100002 pid=446 uid:501,501,501 g:20,20 pV:1034] type="UIElement" flavor=3 Version="313.2.6" fileType="APPL" Arch=ARM64
 7) "Code" ASN:0x0-0x15015: (in front)
    bundleID="com.microsoft.VSCode"
    bundle path="/Applications/Visual Studio Code.app"
    pid = 503 token=[sess=100002 pid=503 uid:501,501,501 g:20,20 pV:1206] type="Foreground" flavor=3 Version="1.151.0" fileType="APPL"
 8) "Notes" ASN:0x0-0x16016:
    bundleID="com.apple.Notes"
    pid = 505 token=[sess=100002 pid=505 uid:501,501,501 g:20,20 pV:1210] type="Foreground" flavor=3 Version="3195.61.11" fileType="APPL"
"#;

        /// Covers: [P7-04] the frontmost application is the one marked `(in front)`; no mark, no answer
        #[test]
        fn the_frontmost_app_is_the_entry_marked_in_front() {
            assert_eq!(parse_frontmost(LSAPPINFO), Some(503));
            assert_eq!(parse_frontmost(&LSAPPINFO.replace("(in front)", "")), None);
            assert_eq!(parse_frontmost(""), None);
        }

        /// Covers: [P7-04] decision D-02: only the tray state with both displays on is the gate T3e; one display or an open
        /// window is information under a name of its own, so a number cannot be mistaken for the gate
        #[test]
        fn only_the_tray_state_with_two_displays_is_the_gate() {
            assert_eq!(t3e_metric_name(2, false), "T3e");
            assert_eq!(t3e_metric_name(1, false), "T3e_1display");
            assert_eq!(t3e_metric_name(2, true), "T3e_window_open");
            assert_eq!(t3e_metric_name(1, true), "T3e_window_open_1display");
        }

        /// Covers: [P7-04] the keys: the region capture (the only one that draws the overlay T3e ends at), not the full-screen
        /// one, and Escape; the region key is the default of `RectangleRegion` in the app's own table
        #[test]
        fn the_hotkey_is_the_region_capture_and_escape_closes_it() {
            let defaults = include_str!("../../libs/hotkeys-model/src/defaults.rs");
            // 1. The macOS defaults: the region is Ctrl+Option+D1, the full screen Ctrl+Option+D2
            assert!(defaults.contains(r#"("RectangleRegion", "D1", "ca")"#));
            assert!(defaults.contains(r#"("PrintScreen", "D2", "ca")"#));
            // 2. Virtual key codes: 18 is `1`, 19 is `2`, 53 is Escape
            assert_eq!(REGION_KEY, (18, "ca"));
            assert_eq!(ESCAPE_KEY, (53, ""));
        }

        /// The OS boundary of a loop case: a keyboard that records what is typed and, for the region hotkey, makes the app write
        /// its six marks (the app is a script that told the keyboard where its perf file is), and the OS facts it answers.
        struct Keys {
            /// Every key typed, in order.
            typed: RefCell<Vec<(u16, String)>>,
            /// Where the stand-in app wrote its perf file path.
            trigger: PathBuf,
            /// The pids `other_instances` finds.
            others: Vec<u32>,
            /// The displays `display_count` finds.
            displays: usize,
            /// What each `is_frontmost` call answers; true when the list is empty.
            front: RefCell<VecDeque<bool>>,
            /// The hotkeys the app has answered so far.
            presses: Cell<u32>,
            /// Whether the app writes all six marks of a capture (a build from before card P-05 writes two).
            six_marks: bool,
            /// The footprints `physical_footprint_bytes` answers, first call first; 41,000,000 B when the list is empty.
            footprints: RefCell<VecDeque<u64>>,
            /// How many times the windows were closed.
            closed: Cell<u32>,
            /// What each `onscreen_windows` call answers; 0 when the list is empty.
            windows_left: RefCell<VecDeque<usize>>,
            /// The full-screen capture (counted from 1) that saves no file.
            drop_capture: Option<u32>,
            /// The full-screen captures typed so far.
            captures: Cell<u32>,
        }

        impl Keys {
            fn new(trigger: PathBuf) -> Keys {
                Keys {
                    typed: RefCell::new(Vec::new()),
                    trigger,
                    others: Vec::new(),
                    displays: 2,
                    front: RefCell::new(VecDeque::new()),
                    presses: Cell::new(0),
                    six_marks: true,
                    footprints: RefCell::new(VecDeque::new()),
                    closed: Cell::new(0),
                    windows_left: RefCell::new(VecDeque::new()),
                    drop_capture: None,
                    captures: Cell::new(0),
                }
            }
        }

        impl Sampler for Keys {
            fn footprint(&self, _pid: u32) -> Result<Footprint, String> {
                Err("not used by hotkey-real".to_owned())
            }
            fn physical_footprint_bytes(&self, _pid: u32) -> Result<(u64, &'static str), String> {
                Ok((
                    self.footprints.borrow_mut().pop_front().unwrap_or(41_000_000),
                    "fake",
                ))
            }
            fn process(&self, _pid: u32) -> Result<ProcessSample, String> {
                Err("not used by hotkey-real".to_owned())
            }
            fn cpu_ms(&self, _pid: u32) -> Result<u64, String> {
                Err("not used by hotkey-real".to_owned())
            }
            fn top_window(&self, _pid: u32, _seconds: u64) -> Result<Vec<TopRow>, String> {
                Err("not used by hotkey-real".to_owned())
            }
            fn footprint_text(&self, _pid: u32) -> Result<String, String> {
                Err("not used by hotkey-real".to_owned())
            }
            fn vmmap_summary(&self, _pid: u32) -> Result<String, String> {
                Err("not used by hotkey-real".to_owned())
            }
            fn busiest(&self, _seconds: u64) -> Result<String, String> {
                Err("not used by hotkey-real".to_owned())
            }
            fn press_key(&self, code: u16, modifiers: &str) -> Result<(), String> {
                self.typed.borrow_mut().push((code, modifiers.to_owned()));
                // The full-screen hotkey reaches the app, which saves a picture under the personal folder (unless this one is lost)
                if code == 19 {
                    let n = self.captures.get() + 1;
                    self.captures.set(n);
                    // The picture of this capture is saved, unless it is the lost one
                    if self.drop_capture != Some(n) {
                        let personal =
                            std::fs::read_to_string(format!("{}.personal", self.trigger.display()))
                                .map_err(|e| format!("no app yet: {e}"))?;
                        let folder = Path::new(personal.trim()).join("Screenshots").join("2026-12");
                        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
                        std::fs::write(folder.join(format!("capture-{n}.png")), b"png")
                            .map_err(|e| e.to_string())?;
                    }
                }
                // The region hotkey reaches the app, which writes the six marks of a capture: 390 ms from press to first frame on
                // the first press and one more with every press, so that a harness that read another press's marks is seen
                if code == 18 {
                    let n = self.presses.get();
                    self.presses.set(n + 1);
                    let file =
                        std::fs::read_to_string(&self.trigger).map_err(|e| format!("no app yet: {e}"))?;
                    let base = 1000.0 + 100.0 * f64::from(n);
                    let mut out = std::fs::OpenOptions::new()
                        .append(true)
                        .open(file.trim())
                        .map_err(|e| e.to_string())?;
                    // The marks of one capture, as gaps from the press
                    for (gap, name) in [
                        (0.0, "hotkey_pressed"),
                        (100.0, "hotkey_received"),
                        (103.0, "grab_started"),
                        (190.0, "grab_done"),
                        (250.0, "overlay_window_created"),
                        (260.0, "overlay_window_created"),
                        (390.0 + f64::from(n), "overlay_first_frame"),
                    ] {
                        // An old build knows only the two marks T3e is made of
                        if !self.six_marks && !["hotkey_pressed", "overlay_first_frame"].contains(&name) {
                            continue;
                        }
                        writeln!(out, "[perf] +{:.1}ms {name}", base + gap).map_err(|e| e.to_string())?;
                    }
                }
                Ok(())
            }
            fn is_frontmost(&self, _pid: u32) -> Result<bool, String> {
                Ok(self.front.borrow_mut().pop_front().unwrap_or(true))
            }
            fn other_instances(&self) -> Result<Vec<u32>, String> {
                Ok(self.others.clone())
            }
            fn display_count(&self) -> Result<usize, String> {
                Ok(self.displays)
            }
            fn close_windows(&self, _pid: u32) -> Result<(), String> {
                self.closed.set(self.closed.get() + 1);
                Ok(())
            }
            fn onscreen_windows(&self, _pid: u32) -> Result<usize, String> {
                Ok(self.windows_left.borrow_mut().pop_front().unwrap_or(0))
            }
        }

        /// A stand-in for the app: it writes the first marks, records where its perf file is and what it was started with (its
        /// arguments and the seeded settings), and waits. `exec sleep` makes the pid the harness holds the one it stops.
        fn write_app(dir: &Path, trigger: &Path) -> PathBuf {
            // The script that stands in for the app, written to its own folder and made executable
            let script = dir.join("app.sh");
            let text = format!(
                "#!/bin/sh\n\
                 if [ -f '{t}.pid' ] && kill -0 \"$(cat '{t}.pid')\" 2>/dev/null; then echo wake >> '{t}.wakes'; exit 0; fi\n\
                 echo $$ > '{t}.pid'\n\
                 echo \"$SHAREX_PERSONAL_FOLDER\" > '{t}.personal'\n\
                 echo \"$SHAREX_PERF_FILE\" > '{t}'\n\
                 echo \"$*\" >> '{t}.args'\n\
                 cat \"$SHAREX_PERSONAL_FOLDER/ApplicationConfig.json\" >> '{t}.seed'\n\
                 echo \"[perf] +0.0ms main_entered\" > \"$SHAREX_PERF_FILE\"\n\
                 echo \"[perf] +1.0ms tray_ready\" >> \"$SHAREX_PERF_FILE\"\n\
                 echo \"[perf] +2.0ms main_window_first_frame\" >> \"$SHAREX_PERF_FILE\"\n\
                 exec sleep 300\n",
                t = trigger.display()
            );
            std::fs::write(&script, text).unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
            script
        }

        /// The waits of a loop case: none, so that ten presses take a second, not a minute.
        fn fast() -> HotkeyOptions {
            HotkeyOptions {
                window_open: false,
                timing: Timing {
                    settle_secs: 0,
                    gap: Duration::ZERO,
                    overlay_wait: Duration::from_secs(2),
                    after_overlay: Duration::ZERO,
                    after_escape: Duration::ZERO,
                },
                soak: SoakTiming {
                    s0_secs: 0,
                    capture_gap: Duration::ZERO,
                    cycle_pause: Duration::ZERO,
                    final_secs: 0,
                    peak_window: Duration::from_millis(300),
                    peak_interval: Duration::from_millis(20),
                },
            }
        }

        /// A folder for one case, with the stand-in app and the keyboard's trigger file in it.
        fn arena(name: &str) -> (PathBuf, PathBuf, PathBuf) {
            // One folder per case, emptied first so that nothing of an earlier run is in it
            let dir = std::env::temp_dir().join(format!("sx-p704-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let trigger = dir.join("trigger");
            let app = write_app(&dir, &trigger);
            (dir, trigger, app)
        }

        fn ctx<'a>(keys: &'a Keys, app: &Path, runs: usize, hotkey: HotkeyOptions) -> Ctx<'a> {
            Ctx {
                bin: app.to_path_buf(),
                sampler: keys,
                runs,
                window_secs: None,
                app_bundle: None,
                by_crate: false,
                phase: SoakPhase::Both,
                samples_dir: None,
                runs_file: None,
                hotkey,
            }
        }

        /// Covers: [P7-04] `hotkey_real_builds_ten_presses_with_the_tray_seed`: one app started with `-silent` and the tray seed
        /// (no start screen, save-only), ten presses of the region hotkey, each closed by Escape, one run per press whose
        /// metrics are the gaps between the six marks and the gate T3e under its D-02 name
        #[test]
        fn hotkey_real_builds_ten_presses_with_the_tray_seed() {
            let (dir, trigger, app) = arena("ten");
            let keys = Keys::new(trigger.clone());
            let outcome = run(&ctx(&keys, &app, 10, fast()), Scenario::HotkeyReal).unwrap();
            // 1. Ten runs, one per press
            assert_eq!(outcome.runs.len(), 10);
            // 2. The app was started once, with `-silent`, on the tray seed of RR-2 (save-only: the clipboard stays untouched)
            let args = std::fs::read_to_string(format!("{}.args", trigger.display())).unwrap();
            assert_eq!(args.lines().collect::<Vec<_>>(), ["-silent"], "{args:?}");
            let seed = std::fs::read_to_string(format!("{}.seed", trigger.display())).unwrap();
            assert!(
                seed.contains(r#""ShowStartScreen": false"#) && seed.contains("SaveImageToFile"),
                "{seed}"
            );
            // 3. The keys: the region hotkey then Escape, ten times, in that order and nothing else
            let want: Vec<(u16, String)> = (0..10)
                .flat_map(|_| [(18, "ca".to_owned()), (53, String::new())])
                .collect();
            assert_eq!(*keys.typed.borrow(), want);
            // 4. Every run carries the five gaps and the total of the scripted marks (two displays: the gate's name)
            for (i, run) in outcome.runs.iter().enumerate() {
                let m = |name: &str| run.metrics.get(name).copied().flatten();
                // Press i+1 is the one whose last gap is 140 + i
                let extra = i as f64;
                assert_eq!(m("T3e"), Some(390.0 + extra), "{:?}", run.metrics);
                assert_eq!(m("pressed_to_received_ms"), Some(100.0));
                assert_eq!(m("received_to_grab_started_ms"), Some(3.0));
                assert_eq!(m("grab_ms"), Some(87.0));
                assert_eq!(m("done_to_window_created_ms"), Some(60.0));
                assert_eq!(m("created_to_first_frame_ms"), Some(140.0 + extra));
                assert_eq!(m("last_window_created_ms"), Some(260.0));
            }
            // 5. The displays are said, and the app is gone
            assert!(
                outcome.notes.iter().any(|n| n.contains("displays: 2")),
                "{:?}",
                outcome.notes
            );
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// Covers: [P7-04] the window-open state is started without `-silent` and its latency is information under another name;
        /// one display makes it `T3e_1display`, never the gate
        #[test]
        fn the_window_open_state_and_one_display_are_not_the_gate() {
            let (dir, trigger, app) = arena("window");
            let mut keys = Keys::new(trigger.clone());
            keys.displays = 1;
            let mut options = fast();
            options.window_open = true;
            let outcome = run(&ctx(&keys, &app, 2, options), Scenario::HotkeyReal).unwrap();
            // 1. No `-silent`
            let args = std::fs::read_to_string(format!("{}.args", trigger.display())).unwrap();
            assert_eq!(args.trim(), "", "{args:?}");
            // 2. The name carries the state and the display count; the plain gate id is not written
            let metrics = &outcome.runs[0].metrics;
            assert_eq!(
                metrics.get("T3e_window_open_1display").copied().flatten(),
                Some(390.0)
            );
            assert!(!metrics.contains_key("T3e"), "{metrics:?}");
            // 3. The second press is read from its own marks, not from the first's
            assert_eq!(
                outcome.runs[1]
                    .metrics
                    .get("T3e_window_open_1display")
                    .copied()
                    .flatten(),
                Some(391.0)
            );
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// Covers: [P7-04] the scenario on a build with two marks (the `482e40c0` cell of the matrix): every press has T3e, the
        /// gaps are unmeasured (absent, never 0), and the notes say that the gaps are missing
        #[test]
        fn a_build_with_two_marks_runs_with_t3e_and_unmeasured_gaps() {
            let (dir, trigger, app) = arena("twomarks");
            let mut keys = Keys::new(trigger);
            keys.six_marks = false;
            let outcome = run(&ctx(&keys, &app, 3, fast()), Scenario::HotkeyReal).unwrap();
            assert_eq!(outcome.runs.len(), 3);
            // Every press has T3e, and the gaps are present but empty
            for (i, run) in outcome.runs.iter().enumerate() {
                let m = |name: &str| run.metrics.get(name).copied();
                assert_eq!(m("T3e"), Some(Some(390.0 + i as f64)), "{:?}", run.metrics);
                // Present and empty: unmeasured, not 0
                assert_eq!(m("grab_ms"), Some(None), "{:?}", run.metrics);
            }
            assert!(
                outcome
                    .notes
                    .iter()
                    .any(|n| n.contains("no `grab_started`") || n.contains("split marks")),
                "{:?}",
                outcome.notes
            );
            let _ = std::fs::remove_dir_all(&dir);
        }

        // ---- card P7-05: the release soak and the peak, with real key presses ----

        /// Covers: [P7-05] RR-7: the windows of the app that count are the normal ones (layer 0) that are on screen. A real
        /// `winlist` after a close (2026-12-22) still listed `onscreen layer=3 size=400x68 name="toast"`: the toast is not the
        /// window that was closed, and neither is a desktop-level window of another layer
        #[test]
        fn winlist_counts_the_normal_windows_on_screen() {
            let text = "onscreen layer=0 size=900x752 name=\"ShareX\"\nonscreen layer=3 size=400x68 name=\"toast\"\n\
                onscreen layer=-2147483603 size=1080x1920 name=\"\"\noffscreen layer=0 size=10x10 name=\"hidden\"\n\
                total=8 onscreen=3\n";
            // 1. One normal window on screen: the toast, the desktop-level window and the off-screen one do not count
            assert_eq!(parse_winlist(text), Some(1));
            // 2. After the close only the toast is left: no window
            assert_eq!(
                parse_winlist("onscreen layer=3 size=400x68 name=\"toast\"\ntotal=8 onscreen=1\n"),
                Some(0)
            );
            assert_eq!(parse_winlist("total=0 onscreen=0\n"), Some(0));
            // 3. A tool that printed its usage has no summary line, so no answer
            assert_eq!(parse_winlist("usage: winlist <pid>\n"), None);
        }

        /// Covers: [P7-05] `soak_real_seeds_save_only_so_the_clipboard_is_untouched`: the soak starts the app with `-silent` on the
        /// seed whose after-capture job only saves the picture, so 35 real captures never overwrite the clipboard of the person
        /// running the measurement, and the keys are the full-screen capture, not the region one
        #[test]
        fn soak_real_seeds_save_only_so_the_clipboard_is_untouched() {
            // The seed the app was started on, as the stand-in app copied it
            let (dir, trigger, app) = arena("soakseed");
            let keys = Keys::new(trigger.clone());
            run(&ctx(&keys, &app, 1, fast()), Scenario::SoakReal).unwrap();
            let seed = std::fs::read_to_string(format!("{}.seed", trigger.display())).unwrap();
            assert!(seed.contains(r#""UseDefaultAfterCaptureJob": true"#), "{seed}");
            assert!(seed.contains(r#""AfterCaptureJob": "SaveImageToFile""#), "{seed}");
            assert!(!seed.contains("Clipboard"), "{seed}");
            assert_eq!(CAPTURE_KEY, (19, "ca"));
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// Covers: [P7-05] `soak_real_counts_the_saved_files`: 35 captures, 5 wake and close cycles, S0 and S0' read in bytes; the
        /// run holds the number of files the app saved and T1c, the growth in MiB
        #[test]
        fn soak_real_counts_the_saved_files() {
            let (dir, trigger, app) = arena("soakcount");
            let keys = Keys::new(trigger.clone());
            // S0 is the first read, S0' the second: 2 MiB more
            keys.footprints.borrow_mut().extend([41_000_000, 43_097_152]);
            let outcome = run(&ctx(&keys, &app, 1, fast()), Scenario::SoakReal).unwrap();
            // 1. The keys: 35 full-screen captures, nothing else
            assert_eq!(SOAK_CAPTURES, 35);
            assert_eq!(*keys.typed.borrow(), vec![(19, "ca".to_owned()); 35]);
            // 2. Five wakes (the second launch of the app) and five closes
            assert_eq!(SOAK_CYCLES, 5);
            let wakes = std::fs::read_to_string(format!("{}.wakes", trigger.display())).unwrap();
            assert_eq!(wakes.lines().count(), 5);
            assert_eq!(keys.closed.get(), 5);
            // 3. The run: files, bytes and the growth
            let m = |name: &str| outcome.runs[0].metrics.get(name).copied().flatten();
            assert_eq!(m("files_saved"), Some(35.0), "{:?}", outcome.runs[0].metrics);
            assert_eq!(m("footprint_s0_bytes"), Some(41_000_000.0));
            assert_eq!(m("footprint_s0_after_bytes"), Some(43_097_152.0));
            assert_eq!(m("T1c"), Some(2.0));
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// Covers: [P7-05] RR-12 "the 35 files exist": a capture that saved no file fails the run, with the count, and the app is
        /// stopped
        #[test]
        fn soak_real_fails_when_a_capture_saved_no_file() {
            // A capture that saved no file ends the run with the count
            let (dir, trigger, app) = arena("soaklost");
            let mut keys = Keys::new(trigger);
            keys.drop_capture = Some(7);
            let err = run(&ctx(&keys, &app, 1, fast()), Scenario::SoakReal).unwrap_err();
            assert!(err.contains("34 of 35"), "{err}");
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// Covers: [P7-05] the card's fallback: when a close leaves a window on screen the cycles stop, the 35 captures and the
        /// final read still count, and the notes say the scenario was reduced
        #[test]
        fn soak_real_stops_the_cycles_when_a_window_stays_open() {
            let (dir, trigger, app) = arena("soakreduced");
            let keys = Keys::new(trigger);
            // The first close leaves one window on screen
            keys.windows_left.borrow_mut().push_back(1);
            let outcome = run(&ctx(&keys, &app, 1, fast()), Scenario::SoakReal).unwrap();
            assert_eq!(
                keys.closed.get(),
                1,
                "the cycles stop at the first close that fails"
            );
            assert_eq!(
                outcome.runs[0].metrics.get("files_saved").copied().flatten(),
                Some(35.0)
            );
            assert!(
                outcome.notes.iter().any(|n| n.contains("reduced")),
                "{:?}",
                outcome.notes
            );
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// Covers: [P7-05] RR-13: one capture, the footprint read about four times a second around it; the run holds the value
        /// just before the press, the highest value and their difference in MiB
        #[test]
        fn peak_real_reports_the_peak_over_the_value_before_the_press() {
            let (dir, trigger, app) = arena("peak");
            let keys = Keys::new(trigger);
            // Before the press 40 MB; then the capture climbs to 90 MB and falls back
            keys.footprints.borrow_mut().extend([
                40_000_000, 40_000_000, 41_000_000, 75_000_000, 90_000_000, 60_000_000,
            ]);
            let outcome = run(&ctx(&keys, &app, 1, fast()), Scenario::PeakReal).unwrap();
            assert_eq!(
                *keys.typed.borrow(),
                vec![(19, "ca".to_owned())],
                "one press, no Escape"
            );
            let m = |name: &str| outcome.runs[0].metrics.get(name).copied().flatten();
            assert_eq!(m("pre_press_bytes"), Some(40_000_000.0));
            assert_eq!(m("peak_bytes"), Some(90_000_000.0));
            assert_eq!(m("peak_over_pre_mb"), Some(50_000_000.0 / 1_048_576.0));
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// Covers: [P7-04] plan rule R13 / STOP-0: with another `sharex-desktop` running its hotkey would answer instead of
        /// the app under test; the scenario stops before it starts anything or types a key
        #[test]
        fn another_sharex_desktop_stops_the_scenario_before_any_key_is_typed() {
            let (dir, trigger, _app) = arena("stop0");
            let mut keys = Keys::new(trigger);
            keys.others = vec![4242];
            // The binary does not exist: a scenario that went on would fail to start it, with another message
            let err = run(
                &ctx(&keys, Path::new("/nonexistent/app"), 3, fast()),
                Scenario::HotkeyReal,
            )
            .unwrap_err();
            assert!(err.contains("STOP-0") && err.contains("4242"), "{err}");
            assert!(keys.typed.borrow().is_empty());
            let _ = std::fs::remove_dir_all(&dir);
        }

        /// Covers: [P7-04] plan rule R13: Escape is typed only while the overlay's own app is frontmost; when it is not, nothing
        /// is typed into the other app, the app is stopped and started again, and the press still counts
        #[test]
        fn escape_is_typed_only_when_the_app_is_frontmost() {
            let (dir, trigger, app) = arena("front");
            let keys = Keys::new(trigger.clone());
            // The second press leaves another app in front
            keys.front.borrow_mut().extend([true, false]);
            let outcome = run(&ctx(&keys, &app, 4, fast()), Scenario::HotkeyReal).unwrap();
            assert_eq!(outcome.runs.len(), 4);
            // 1. Four region presses, three Escapes (not after press 2)
            let typed = keys.typed.borrow();
            assert_eq!(typed.iter().filter(|k| k.0 == 18).count(), 4, "{typed:?}");
            assert_eq!(typed.iter().filter(|k| k.0 == 53).count(), 3, "{typed:?}");
            assert_eq!(
                typed[..4],
                [
                    (18, "ca".to_owned()),
                    (53, String::new()),
                    (18, "ca".to_owned()),
                    (18, "ca".to_owned())
                ]
            );
            // 2. The app was started a second time, and the note says so
            let launches = std::fs::read_to_string(format!("{}.args", trigger.display()))
                .unwrap()
                .lines()
                .count();
            assert_eq!(launches, 2);
            assert!(
                outcome.notes.iter().any(|n| n.contains("restarted")),
                "{:?}",
                outcome.notes
            );
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

/// `cargo xtask resource --report`.
mod resource_report {
    use super::resource::all::plan;
    use super::resource::report::{check_in_scope, render_report};
    use serde_json::json;

    /// The report starts with a table a person can read: what was measured, the number, its limit and whether it holds. A gate nobody
    /// measured says so.
    #[test]
    fn the_report_starts_with_a_plain_table() {
        let budget = r#"
            [[gate]]
            id = "T1a"
            what = "memory in the tray"
            unit = "MB"
            hard = 40.0
            goal = 30.0
            [[gate]]
            id = "T3a"
            what = "start to tray"
            unit = "ms"
            hard = 200
            [[gate]]
            id = "T4c"
            what = "app bundle"
            unit = "MB"
            hard = 50.0
        "#;
        let file = json!({ "scenario": "idle-real", "median": { "T1a": 26.04, "T3a": 247.0 } });
        let verdict = check_in_scope(budget, &[file.to_string()], None).unwrap();
        let report = render_report(&[file], Some(&verdict));
        let table = "| What | Measured | Limit | Goal | Result |\n|---|---|---|---|---|\n\
            | memory in the tray (T1a) | 26.04 MB | 40 MB | 30 MB | ok |\n\
            | start to tray (T3a) | 247.00 ms | 200 ms | - | FAIL |\n\
            | app bundle (T4c) | not measured | 50 MB | - | - |\n";
        assert!(report.contains(table), "{report}");
        // Before the details of the scenarios
        assert!(report.find(table) < report.find("## idle-real"));
    }

    /// One command measures every state a person asks about, without a scenario that types keys or needs the e2e build.
    #[test]
    fn the_full_report_uses_the_runs_of_the_gates() {
        let names = |full| {
            plan(full)
                .iter()
                .map(|step| step.scenario.name())
                .collect::<Vec<_>>()
        };
        let all = [
            "size",
            "start-silent",
            "start-window",
            "wake-main",
            "idle-real",
            "idle-window",
        ];
        assert_eq!((names(false), names(true)), (all.to_vec(), all.to_vec()));
        // The gates say how often and how long; only the short report takes less
        assert!(
            plan(true)
                .iter()
                .all(|step| step.runs == step.scenario.default_runs() && step.window.is_none())
        );
        assert!(
            plan(false)
                .iter()
                .all(|step| step.runs <= step.scenario.default_runs())
        );
    }
}
