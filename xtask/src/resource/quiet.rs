//! The quiet-environment check (row N-27, owner answer S5 of 2026-12-19): a measuring scenario counts only on a machine where
//! no other process uses more than 5 % of a CPU (plan P-02 step 2).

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

/// The CPU share above which another process makes the machine not quiet (plan P-02 step 2).
pub(crate) const QUIET_LIMIT_PERCENT: f64 = 5.0;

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

/// The message of a scenario that was not measured because the machine is not quiet: the verdict word first, the busy
/// processes, what was not written and the command to run in a quiet environment.
pub(crate) fn not_verified_message(scenario: &str, busy: &[Busy], command: &str) -> String {
    format!(
        "NOT VERIFIED: `{scenario}` counts only in a quiet environment, and these processes use more than {QUIET_LIMIT_PERCENT:.0} % of a CPU: {}. Nothing was measured and no results file was written. To measure it, run this in a quiet environment: {command}",
        describe(busy)
    )
}

/// Reads the machine for `QUIET_WINDOW_SECS` and returns the processes above the limit, except this harness and `top`.
fn busy_now(sampler: &dyn Sampler) -> Result<Vec<Busy>, String> {
    let text = sampler.busiest(QUIET_WINDOW_SECS)?;
    busy_processes(&text, QUIET_LIMIT_PERCENT, std::process::id())
}

/// The gate of a measuring scenario (`label`) or case: `Ok` on a quiet machine, else the NOT VERIFIED message with `command`.
pub(crate) fn require_quiet(sampler: &dyn Sampler, label: &str, command: &str) -> Result<(), String> {
    let busy = busy_now(sampler)?;
    // Another process above the limit: nothing is measured
    if !busy.is_empty() {
        return Err(not_verified_message(label, &busy, command));
    }
    println!(
        "xtask: quiet check ok (no other process above {QUIET_LIMIT_PERCENT} % CPU in {QUIET_WINDOW_SECS} s)"
    );
    Ok(())
}

/// `cargo xtask resource --quiet-check`: says whether the machine is quiet now and measures nothing.
pub(crate) fn status(sampler: &dyn Sampler) -> Result<(), String> {
    let busy = busy_now(sampler)?;
    // A busy machine is NOT VERIFIED (exit code 3), the same verdict as a scenario that would have been refused
    if !busy.is_empty() {
        return Err(format!(
            "NOT VERIFIED: the machine is not quiet, these processes use more than {QUIET_LIMIT_PERCENT:.0} % of a CPU: {}",
            describe(&busy)
        ));
    }
    println!("quiet: no other process above {QUIET_LIMIT_PERCENT} % CPU in {QUIET_WINDOW_SECS} s");
    Ok(())
}
