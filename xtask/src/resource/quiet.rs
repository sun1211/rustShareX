//! The load of the machine around a run. Row N-27 (owner answer S5 of 2026-12-19) made a measuring scenario count only on a
//! machine where no other process uses more than 5 % of a CPU; the owner's instruction of 2026-12-20 (revision 6, rule N1: "not
//! need to test in quiet env also") replaced that: the load is recorded next to the numbers as information, a busy machine never
//! stops a run, and a verdict on a gate is read with the load beside it (plan §4).
//!
//! Plan v7 decision D-03 keeps "never stops a run" and adds a pre-run check: a 30 s `top`, quiet meaning no other process above
//! 10 % CPU; when it is not quiet the harness waits 10 minutes and looks again, three looks in all, and then takes the run anyway,
//! flagged `loaded` (`quiet: false` in the results file, `loaded` on the verdict line of `--check`). Work never waits longer.

use std::time::Duration;

use super::sample::Sampler;

/// A process above the limit.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Busy {
    /// Process id.
    pub pid: u32,
    /// The command as `top` prints it (cut by `top` to its column width).
    pub command: String,
    /// `%CPU` over the last window.
    pub cpu_percent: f64,
}

/// The CPU share above which another process makes the machine not quiet (plan v7 D-03; it was 5 % under rule N-27).
pub(crate) const QUIET_LIMIT_PERCENT: f64 = 10.0;

/// How the pre-run quiet check is made. `D03` holds the numbers of plan v7 D-03; the flags `--quiet-window` and `--quiet-wait`
/// of `cargo xtask resource` change the first two so a test (or a person in a hurry) need not wait for them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct QuietPolicy {
    /// Length of one `top` window, in seconds.
    pub window_secs: u64,
    /// The pause after a busy look before the next one.
    pub wait: Duration,
    /// How many looks are made before the run is taken anyway.
    pub tries: u32,
    /// The share above which a process makes the machine busy.
    pub limit_percent: f64,
}

impl QuietPolicy {
    /// D-03: a 30 s `top`, quiet means nobody above 10 %, three looks with 10 minutes between them.
    pub(crate) const D03: QuietPolicy = QuietPolicy {
        window_secs: 30,
        wait: Duration::from_secs(600),
        tries: 3,
        limit_percent: QUIET_LIMIT_PERCENT,
    };
}

/// The length of the `top` window the check reads, in seconds: short enough to be quick, long enough to hold a real share.
pub(crate) const QUIET_WINDOW_SECS: u64 = 3;

/// The processes of the last sample of a `top -l 2 … -stats pid,command,cpu` output that use more than `limit` percent,
/// except `own_pid` (the harness itself) and `top` (the tool that reads them).
///
/// The first sample of `top` is "since launch" and says nothing about now, so only the last sample counts. An answer with no
/// sample is an error: a check that cannot read the machine must not call it quiet.
pub(crate) fn busy_processes(top_text: &str, limit: f64, own_pid: u32) -> Result<Vec<Busy>, String> {
    let lines: Vec<&str> = top_text.lines().collect();
    // The last column header opens the last sample
    let header = lines
        .iter()
        .rposition(|line| line.split_whitespace().eq(["PID", "COMMAND", "%CPU"]))
        .ok_or("top: no `PID COMMAND %CPU` header in the answer")?;
    // Its rows run to the first empty line or the end of the text
    let rows: Vec<&str> = lines[header + 1..]
        .iter()
        .map(|line| line.trim())
        .take_while(|line| !line.is_empty())
        .collect();
    // A header with nothing under it is as unreadable as no header
    if rows.is_empty() {
        return Err("top: the last sample has no rows".to_owned());
    }
    let mut busy = Vec::new();
    // One row per process: the pid first, the share last, the command (which may hold spaces) in between
    for row in rows {
        let cells: Vec<&str> = row.split_whitespace().collect();
        // A row needs a pid, at least one word of command and a share
        if cells.len() < 3 {
            return Err(format!("top: cannot read the row {row:?}"));
        }
        let pid: u32 = cells[0]
            .parse()
            .map_err(|e| format!("top: pid of {row:?}: {e}"))?;
        let share: f64 = cells[cells.len() - 1]
            .parse()
            .map_err(|e| format!("top: %CPU of {row:?}: {e}"))?;
        let command = cells[1..cells.len() - 1].join(" ");
        // The harness and the tool that reads the numbers are not "another process"
        if pid == own_pid || command == "top" {
            continue;
        }
        // Only a share above the limit makes the machine busy; exactly the limit is still quiet
        if share > limit {
            busy.push(Busy {
                pid,
                command,
                cpu_percent: share,
            });
        }
    }
    Ok(busy)
}

/// How many busy processes a message names before it counts the rest.
const NAMED_AT_MOST: usize = 5;

/// The busy processes as one line: the first few with their pid and share, then the count of the rest.
fn describe(busy: &[Busy]) -> String {
    // The first few processes with their pid and share
    let mut list = busy
        .iter()
        .take(NAMED_AT_MOST)
        .map(|b| format!("{} (pid {}) {:.1} %", b.command, b.pid, b.cpu_percent))
        .collect::<Vec<_>>()
        .join(", ");
    // The rest is counted, not listed
    let rest = busy.len().saturating_sub(NAMED_AT_MOST);
    // Only a longer list needs the count
    if rest > 0 {
        list.push_str(&format!(", and {rest} more"));
    }
    list
}

/// What the machine was doing around a run (revision 6 rule N1): recorded as information, never a reason to refuse a run.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Load {
    /// The `uptime` line (it carries the load averages), or `unknown`.
    pub uptime: String,
    /// The busiest processes at the time, the first few, by CPU share; empty when `top` could not be read.
    pub busiest: Vec<Busy>,
    /// Why `busiest` is empty when `top` could not be read.
    pub unreadable: Option<String>,
    /// Whether the machine was quiet at the last look: read, and nobody above the limit. A `top` that could not be read is not quiet.
    pub quiet: bool,
    /// How many looks were made before the run (1 when nothing waited).
    pub tries: u32,
}

/// How many of the busiest processes a run keeps.
const KEPT: usize = 5;

/// The load from the `uptime` line and the text of `top -l 2 …`: the first few processes by CPU share, except this harness and
/// `top`. An unreadable `top` answer is kept as a note, not as an error: a run is never stopped by the load it records.
pub(crate) fn load_from(uptime: &str, top_text: Result<String, String>, own_pid: u32) -> Load {
    // Any share above 0 counts: the list is the busiest few, not only the ones above a limit
    let read = top_text.and_then(|text| busy_processes(&text, 0.0, own_pid));
    // One arm per answer of the reading
    match read {
        Ok(mut busy) => {
            // Quiet when nobody is above the limit of D-03; judged on the whole list, before it is cut to the first few
            let quiet = busy.iter().all(|b| b.cpu_percent <= QUIET_LIMIT_PERCENT);
            busy.truncate(KEPT);
            Load {
                uptime: uptime.to_owned(),
                busiest: busy,
                unreadable: None,
                quiet,
                tries: 1,
            }
        }
        Err(why) => Load {
            uptime: uptime.to_owned(),
            busiest: Vec::new(),
            unreadable: Some(why),
            // A check that cannot read the machine must not call it quiet
            quiet: false,
            tries: 1,
        },
    }
}

/// The load as one line for the log of a run.
pub(crate) fn describe_load(load: &Load) -> String {
    // A reading that failed says so instead of listing nobody
    let busiest = match &load.unreadable {
        Some(why) => format!("busiest processes not read ({why})"),
        None if load.busiest.is_empty() => "no other process above 0 % CPU".to_owned(),
        None => format!("busiest: {}", describe(&load.busiest)),
    };
    format!("load: {}; {busiest}", load.uptime)
}

/// The load as the `load` object of a results file.
pub(crate) fn load_json(load: &Load) -> serde_json::Value {
    serde_json::json!({
        "uptime": load.uptime,
        "busiest": load.busiest.iter().map(|b| serde_json::json!({
            "pid": b.pid, "command": b.command, "cpu_percent": b.cpu_percent
        })).collect::<Vec<_>>(),
        "busiest_unreadable": load.unreadable,
        // D-03: `--check` marks the verdicts of a run with `quiet: false` as loaded
        "quiet": load.quiet,
        "tries": load.tries,
    })
}

/// Reads the load now: `uptime` and `top` for `QUIET_WINDOW_SECS`.
pub(crate) fn read_load(sampler: &dyn Sampler, uptime: &str) -> Load {
    load_from(uptime, sampler.busiest(QUIET_WINDOW_SECS), std::process::id())
}

/// Reads the load, prints it with `label`, and returns it. A busy machine never stops a run (revision 6 rule N1): the line and
/// the `load` object of the results file are what a reader uses to judge a number.
pub(crate) fn record_load(sampler: &dyn Sampler, label: &str, uptime: &str) -> Load {
    let load = read_load(sampler, uptime);
    println!("xtask: {label}: {}", describe_load(&load));
    load
}

/// `cargo xtask resource --quiet-check`: prints the load now and measures nothing (it never fails: the load is information).
pub(crate) fn status(sampler: &dyn Sampler) -> Result<(), String> {
    let busy = busy_now(sampler)?;
    // A busy machine is named, a quiet one says so; both end well
    if busy.is_empty() {
        println!("quiet: no other process above {QUIET_LIMIT_PERCENT} % CPU in {QUIET_WINDOW_SECS} s");
    } else {
        println!(
            "not quiet (information only, nothing is refused): these processes use more than {QUIET_LIMIT_PERCENT:.0} % of a CPU: {}",
            describe(&busy)
        );
    }
    Ok(())
}

/// Reads the machine for `QUIET_WINDOW_SECS` and returns the processes above the limit, except this harness and `top`.
fn busy_now(sampler: &dyn Sampler) -> Result<Vec<Busy>, String> {
    let text = sampler.busiest(QUIET_WINDOW_SECS)?;
    busy_processes(&text, QUIET_LIMIT_PERCENT, std::process::id())
}

/// The pre-run check of D-03: looks at the machine for `policy.window_secs`, and when a process is above the limit waits
/// `policy.wait` (through `sleep`, which a test replaces) and looks again, up to `policy.tries` looks in all. It always returns:
/// the last look, `quiet: true` when the machine was quiet and `quiet: false` after the last busy look, so the run is taken
/// anyway and carries the flag. Each look is printed.
pub(crate) fn await_quiet(
    sampler: &dyn Sampler,
    policy: &QuietPolicy,
    uptime: &mut dyn FnMut() -> String,
    sleep: &mut dyn FnMut(Duration),
) -> Load {
    let own = std::process::id();
    let mut tries = 0;
    // One look per turn; the loop ends by returning the load of the last look
    loop {
        tries += 1;
        let answer = sampler.busiest(policy.window_secs);
        // The `uptime` line of this look: its clock and load averages are read now, not at the start of a wait of 20 minutes
        let uptime = uptime();
        // Quiet only when the answer was read and nobody in it is above the limit (a blind check is not a quiet one)
        let quiet = answer
            .as_ref()
            .ok()
            .and_then(|text| busy_processes(text, policy.limit_percent, own).ok())
            .is_some_and(|busy| busy.is_empty());
        let mut load = load_from(&uptime, answer, own);
        load.quiet = quiet;
        load.tries = tries;
        // The last look, or a quiet one, ends the check
        let last = tries >= policy.tries;
        // What this look decided, for the console line
        let ending = if quiet {
            "quiet".to_owned()
        } else if last {
            "not quiet, the run is taken anyway and flagged loaded".to_owned()
        } else {
            format!("not quiet, waiting {} s", policy.wait.as_secs())
        };
        println!(
            "xtask: quiet check: try {tries} of {}: {}; {ending}",
            policy.tries,
            describe_load(&load)
        );
        // A quiet machine or the last allowed look ends the check; only a busy look with tries left pauses and looks again
        if quiet || last {
            // The run goes on with this load, flagged when it was not quiet
            return load;
        }
        sleep(policy.wait);
    }
}
