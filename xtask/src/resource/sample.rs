//! What the OS tools say about one process: parsers of their text, and the sampler that runs them by argv.
//!
//! Original: none. Spec: plan v6 card P1 and recipes RR-3 / RR-4 (§13.4). Only the OS tools are used, never a shell
//! (convention §11.1): `footprint -p`, `ps -o rss=,time=`, `ps -M`, `lsof -p`, `top -l 2`, and `physfoot` (plan v7 §12.1, a
//! twelve-line C tool outside the repository that prints the footprint in bytes; found in `$RR_TOOLS`, else on `PATH`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use super::hotkey::{parse_frontmost, parse_winlist};

/// What `footprint -p <pid>` printed: the headline total and the dirty bytes of each category.
///
/// `footprint` prints sizes in powers of 1024 (`105 MB` is 105 × 1,048,576 bytes), so every gate in MB that reads this
/// is in MiB; the budget file says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Footprint {
    /// The `Footprint: N MB` of the first line (the physical footprint the OS charges to the process), in bytes.
    pub total_bytes: u64,
    /// Dirty bytes by category name (`Malloc Large`, `IOSurface`, …); the `TOTAL` row is not a category.
    pub categories: BTreeMap<String, u64>,
}

/// One row of `top`: the columns the harness asks for with `-stats pid,cpu,idlew,power,threads,ports`.
///
/// `top -l 2 -s <n>` prints two samples `n` seconds apart. `idle_wakeups` is a counter since the process started (the
/// wake-ups of the window are the difference of the two samples, see `wakeups_in_window`), `cpu_percent` and `power` are
/// read for the interval, `threads` and `ports` are the current counts.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TopRow {
    /// Process id.
    pub pid: u32,
    /// `%CPU` over the window.
    pub cpu_percent: f64,
    /// `IDLEW`: interrupt wake-ups from idle since the process started (a trailing `+` marks a counter that grew since the previous sample and is dropped).
    pub idle_wakeups: u64,
    /// `POWER`: the energy-impact score of the window.
    pub power: f64,
    /// `#TH`: threads.
    pub threads: u32,
    /// `#PORTS`: Mach ports.
    pub ports: u32,
}

/// Process facts that cost one `ps` or `lsof` call each (RR-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProcessSample {
    /// Resident set in KiB (`ps -o rss=`).
    pub rss_kb: u64,
    /// CPU time in milliseconds (`ps -o time=`, which counts in 10 ms steps).
    pub cpu_ms: u64,
    /// Threads: the lines of `ps -M` minus its header.
    pub threads: u32,
    /// Open file descriptors: the lines of `lsof -p` minus its header.
    pub fds: u32,
}

/// Reads a size such as `58 MB`, `5216 KB`, `8630 B` or `1 GB` as bytes (powers of 1024).
fn parse_size(number: &str, unit: &str) -> Option<u64> {
    let value: f64 = number.parse().ok()?;
    // The unit decides the factor; an unknown unit is not a size
    let factor: f64 = match unit {
        "B" => 1.0,
        "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        // Not a size unit: the caller skips the line
        _ => return None,
    };
    // Whole bytes: `footprint` prints at most three significant digits, so rounding loses nothing real
    Some((value * factor).round() as u64)
}

/// Reads the one line `physfoot <pid>` prints (`phys_footprint_bytes=<n>`) as bytes.
pub(crate) fn parse_physfoot(text: &str) -> Result<u64, String> {
    // The tool prints exactly one line, `phys_footprint_bytes=<n>`; anything else is not its answer
    let value = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("phys_footprint_bytes="))
        .ok_or_else(|| format!("physfoot: no `phys_footprint_bytes=` line in {text:?}"))?;
    // A value that is not a whole number is an error, never 0
    value
        .trim()
        .parse::<u64>()
        .map_err(|e| format!("physfoot: {value:?}: {e}"))
}

/// Parses the text of `footprint -p <pid>` (research report A.1).
pub(crate) fn parse_footprint(text: &str) -> Result<Footprint, String> {
    let mut total = None;
    let mut categories = BTreeMap::new();
    // 1. The headline: `name [pid]: 64-bit    Footprint: 105 MB (16384 bytes per page)`
    for line in text.lines() {
        // Only the line that names the footprint carries the total
        if let Some(rest) = line.split("Footprint:").nth(1) {
            let mut words = rest.split_whitespace();
            // Number and unit are the two words after the colon
            if let (Some(number), Some(unit)) = (words.next(), words.next()) {
                total = parse_size(number, unit);
            }
            // The first such line is the headline
            break;
        }
    }
    // 2. The table: `Dirty Clean Reclaimable Regions Category`; each row holds three sizes, a count and the name
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        // A row has three (number, unit) pairs, the region count and at least one word of the name
        if words.len() < 8 {
            continue;
        }
        let dirty = parse_size(words[0], words[1]);
        let clean = parse_size(words[2], words[3]);
        let reclaimable = parse_size(words[4], words[5]);
        // The region count must be a whole number, which separates a row from the prose around the table
        if clean.is_none() || reclaimable.is_none() || words[6].parse::<u64>().is_err() {
            continue;
        }
        // A row whose first size is not a size is not a category row
        let Some(dirty) = dirty else { continue };
        let name = words[7..].join(" ");
        // The last row sums the others; it is not a category
        if name == "TOTAL" {
            continue;
        }
        categories.insert(name, dirty);
    }
    let total_bytes = total.ok_or("footprint: no `Footprint: N MB` line in the output")?;
    Ok(Footprint {
        total_bytes,
        categories,
    })
}

/// Reads every sample of a `top` output (a header line `PID %CPU IDLEW …` and the row under it) in the order printed.
pub(crate) fn parse_top_samples(text: &str) -> Result<Vec<TopRow>, String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut samples = Vec::new();
    // Each header line opens one sample: the row under it holds the values, named by the header's columns
    for (at, header) in lines.iter().enumerate() {
        // Only the column header starts with `PID` and holds `%CPU`
        if header.split_whitespace().next() != Some("PID") || !header.contains("%CPU") {
            continue;
        }
        let columns: Vec<&str> = header.split_whitespace().collect();
        let row_line = lines[at + 1..]
            .iter()
            .find(|line| !line.trim().is_empty())
            .ok_or("top: a header has no row under it")?;
        let cells: Vec<&str> = row_line.split_whitespace().collect();
        // Header and row must agree on the number of columns, or a cell would be read as another column
        if cells.len() != columns.len() {
            return Err(format!(
                "top: {} columns in the header, {} in the row {row_line:?}",
                columns.len(),
                cells.len()
            ));
        }
        // A cell by column name, without the `+` / `-` of a moving counter and without the `/running` of `#TH`
        let cell = |name: &str| -> Result<&str, String> {
            let index = columns
                .iter()
                .position(|c| *c == name)
                .ok_or(format!("top: no column {name}"))?;
            Ok(cells[index]
                .split('/')
                .next()
                .unwrap_or("")
                .trim_end_matches(['+', '-']))
        };
        let int = |name: &str| -> Result<u64, String> {
            cell(name)?.parse().map_err(|e| format!("top {name}: {e}"))
        };
        let float = |name: &str| -> Result<f64, String> {
            cell(name)?.parse().map_err(|e| format!("top {name}: {e}"))
        };
        samples.push(TopRow {
            pid: u32::try_from(int("PID")?).map_err(|e| e.to_string())?,
            cpu_percent: float("%CPU")?,
            idle_wakeups: int("IDLEW")?,
            power: float("POWER")?,
            threads: u32::try_from(int("#TH")?).map_err(|e| e.to_string())?,
            ports: u32::try_from(int("#PORTS")?).map_err(|e| e.to_string())?,
        });
    }
    // An output without a sample is not a `top` output
    if samples.is_empty() {
        return Err("top: no `PID %CPU …` header in the output".to_owned());
    }
    Ok(samples)
}

/// The wake-ups of the window: how much the `IDLEW` counter grew from the first sample to the last.
///
/// `IDLEW` is a counter of interrupt wake-ups **since the process started**, not a count over the window: two separate
/// `top` runs on the same process printed `83+` then `83` (plan E-02, real run 2026-12-18). The sample taken at the end of
/// the window carries a `+` when the counter grew since the one before.
pub(crate) fn wakeups_in_window(samples: &[TopRow]) -> Result<u64, String> {
    // A window needs its start and its end
    let (Some(first), Some(last)) = (samples.first(), samples.last()) else {
        return Err("top: no samples".to_owned());
    };
    // A window needs two samples, one at each end
    if samples.len() < 2 {
        return Err("top: one sample is not a window".to_owned());
    }
    Ok(last.idle_wakeups.saturating_sub(first.idle_wakeups))
}

/// Reads the `ps` CPU time (`0:00.46`, `12:03.50` or `1:02:03.00`) as milliseconds.
pub(crate) fn parse_cpu_time_ms(text: &str) -> Result<u64, String> {
    let mut seconds = 0.0_f64;
    // From the seconds field leftwards each field is worth 60 times the one to its right
    for (place, field) in text.trim().rsplit(':').enumerate() {
        let value: f64 = field.parse().map_err(|e| format!("ps time {text:?}: {e}"))?;
        seconds += value * 60.0_f64.powi(i32::try_from(place).unwrap_or(0));
    }
    Ok((seconds * 1000.0).round() as u64)
}

/// Reads the one line `ps -o rss=,time=` prints: resident KiB and CPU time.
pub(crate) fn parse_ps_rss_time(text: &str) -> Result<(u64, u64), String> {
    let mut words = text.split_whitespace();
    let rss = words.next().ok_or("ps: empty output")?;
    let time = words.next().ok_or("ps: no time column")?;
    Ok((
        rss.parse().map_err(|e| format!("ps rss {rss:?}: {e}"))?,
        parse_cpu_time_ms(time)?,
    ))
}

/// The number of data rows under a one-line header (`ps -M`: threads; `lsof`: descriptors).
pub(crate) fn rows_under_header(text: &str) -> u32 {
    let lines = text.lines().filter(|l| !l.trim().is_empty()).count();
    u32::try_from(lines.saturating_sub(1)).unwrap_or(u32::MAX)
}

/// The OS tools behind a trait so another OS (track G5) adds its own implementation.
pub(crate) trait Sampler {
    /// `footprint -p <pid>`.
    fn footprint(&self, pid: u32) -> Result<Footprint, String>;
    /// The physical footprint in bytes and the name of the method that read it.
    fn physical_footprint_bytes(&self, pid: u32) -> Result<(u64, &'static str), String>;
    /// `ps` and `lsof` facts of the process.
    fn process(&self, pid: u32) -> Result<ProcessSample, String>;
    /// The CPU time alone, for the two reads that fence a CPU window (one `ps` call, no `lsof`).
    fn cpu_ms(&self, pid: u32) -> Result<u64, String>;
    /// `top -l 2 -s <seconds>` for the process: blocks for the window and returns both samples.
    fn top_window(&self, pid: u32, seconds: u64) -> Result<Vec<TopRow>, String>;
    /// `footprint -p <pid>` as the tool printed it (the categories, for a file of evidence).
    fn footprint_text(&self, pid: u32) -> Result<String, String>;
    /// `vmmap -summary <pid>` as the tool printed it.
    fn vmmap_summary(&self, pid: u32) -> Result<String, String>;
    /// `top -l 2 -s <seconds>` for the busiest processes of the machine, as the tool printed it (row N-27).
    fn busiest(&self, seconds: u64) -> Result<String, String>;
    /// Types the key `code` with the modifiers `modifiers` (any of `c a s m`) at the HID level (`TOOLS/inject`, RR-5).
    fn press_key(&self, _code: u16, _modifiers: &str) -> Result<(), String> {
        Err("this sampler cannot type keys".to_owned())
    }
    /// Whether the frontmost application is the process `pid` (`lsappinfo`).
    fn is_frontmost(&self, _pid: u32) -> Result<bool, String> {
        Err("this sampler cannot ask for the frontmost application".to_owned())
    }
    /// The pids of every running `sharex-desktop*` process (the owner's ShareX would answer a hotkey instead of the app).
    fn other_instances(&self) -> Result<Vec<u32>, String> {
        Err("this sampler cannot list processes".to_owned())
    }
    /// Presses the close button of every window of `pid` (`TOOLS/axclose`, RR-7).
    fn close_windows(&self, _pid: u32) -> Result<(), String> {
        Err("this sampler cannot close windows".to_owned())
    }
    /// How many normal windows of `pid` are on screen (`TOOLS/winlist`, layer 0: not the toast).
    fn onscreen_windows(&self, _pid: u32) -> Result<usize, String> {
        Err("this sampler cannot list windows".to_owned())
    }
    /// How many displays are on (`system_profiler SPDisplaysDataType`).
    fn display_count(&self) -> Result<usize, String> {
        Err("this sampler cannot count displays".to_owned())
    }
}

/// The macOS tools.
pub(crate) struct MacSampler;

/// A tool of the real-run set (Appendix D of plan v6): in `$RR_TOOLS`, else on the search path.
fn rr_tool(name: &str) -> PathBuf {
    std::env::var_os("RR_TOOLS").map_or_else(|| PathBuf::from(name), |dir| PathBuf::from(dir).join(name))
}

/// Runs `program args…` and returns its standard output as text; an unstartable tool is an error, a non-zero exit is not
/// (`lsof` and `footprint` exit non-zero for harmless warnings), an empty answer is.
fn output_of(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| format!("cannot start {program}: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    // A tool that printed nothing has nothing to parse; its stderr says why
    if text.trim().is_empty() {
        return Err(format!(
            "{program} {}: no output ({})",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(text)
}

impl Sampler for MacSampler {
    fn footprint_text(&self, pid: u32) -> Result<String, String> {
        // The same call as `footprint`, without the parsing
        output_of("footprint", &["-p", &pid.to_string()])
    }

    fn busiest(&self, seconds: u64) -> Result<String, String> {
        // Two samples: the first is "since launch", the second is the window; the busiest twelve are enough to find one above 5 %
        output_of(
            "top",
            &[
                "-l",
                "2",
                "-s",
                &seconds.to_string(),
                "-n",
                "12",
                "-o",
                "cpu",
                "-stats",
                "pid,command,cpu",
            ],
        )
    }

    fn vmmap_summary(&self, pid: u32) -> Result<String, String> {
        // `-summary` prints the region table; the full listing would be thousands of lines
        output_of("vmmap", &["-summary", &pid.to_string()])
    }

    fn footprint(&self, pid: u32) -> Result<Footprint, String> {
        parse_footprint(&output_of("footprint", &["-p", &pid.to_string()])?)
    }

    fn physical_footprint_bytes(&self, pid: u32) -> Result<(u64, &'static str), String> {
        // 1. The tool of plan v7 §12.1 (`proc_pid_rusage`): the dir of the real-run tools (Appendix D), else the search path
        let tool = std::env::var_os("RR_TOOLS").map_or_else(
            || PathBuf::from("physfoot"),
            |dir| PathBuf::from(dir).join("physfoot"),
        );
        // A tool that is missing, refused the pid or printed something else is not an error yet: the fallback reads the same number
        if let Ok(out) = Command::new(&tool).arg(pid.to_string()).output() {
            // Only a clean exit and a line that parses count
            if out.status.success()
                && let Ok(bytes) = parse_physfoot(&String::from_utf8_lossy(&out.stdout))
            {
                // The method of the plan answered: its number is the one the gate reads
                return Ok((bytes, "physfoot"));
            }
        }
        // 2. Fallback of card P7-02: `footprint -f bytes` prints the headline in bytes (`Footprint: 108479232 B`)
        let text = output_of("footprint", &["-p", &pid.to_string(), "-f", "bytes"])?;
        Ok((parse_footprint(&text)?.total_bytes, "footprint -f bytes"))
    }

    fn process(&self, pid: u32) -> Result<ProcessSample, String> {
        let pid = pid.to_string();
        let (rss_kb, cpu_ms) = parse_ps_rss_time(&output_of("ps", &["-o", "rss=,time=", "-p", &pid])?)?;
        Ok(ProcessSample {
            rss_kb,
            cpu_ms,
            threads: rows_under_header(&output_of("ps", &["-M", "-p", &pid])?),
            // `lsof` prints nothing for a process that has just gone: that is an error the caller reports
            fds: rows_under_header(&output_of("lsof", &["-p", &pid])?),
        })
    }

    fn cpu_ms(&self, pid: u32) -> Result<u64, String> {
        Ok(parse_ps_rss_time(&output_of("ps", &["-o", "rss=,time=", "-p", &pid.to_string()])?)?.1)
    }

    fn top_window(&self, pid: u32, seconds: u64) -> Result<Vec<TopRow>, String> {
        let text = output_of(
            "top",
            &[
                "-l",
                "2",
                "-s",
                &seconds.to_string(),
                "-pid",
                &pid.to_string(),
                "-stats",
                "pid,cpu,idlew,power,threads,ports",
            ],
        )?;
        parse_top_samples(&text)
    }

    fn press_key(&self, code: u16, modifiers: &str) -> Result<(), String> {
        // `inject <keycode> <c|a|s|m…>` posts the key down and up at the HID level; it lives with the other real-run tools
        let tool = rr_tool("inject");
        let out = Command::new(&tool)
            .arg(code.to_string())
            .arg(modifiers)
            .output()
            .map_err(|e| format!("cannot start {}: {e}", tool.display()))?;
        // A tool that refused the key typed nothing
        if !out.status.success() {
            return Err(format!(
                "inject {code} {modifiers:?} failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(())
    }

    fn close_windows(&self, pid: u32) -> Result<(), String> {
        // `axclose <pid>` presses the close button of every window of the process through the Accessibility API (RR-7)
        let tool = rr_tool("axclose");
        let out = Command::new(&tool)
            .arg(pid.to_string())
            .output()
            .map_err(|e| format!("cannot start {}: {e}", tool.display()))?;
        // A tool that failed closed nothing
        if !out.status.success() {
            return Err(format!(
                "axclose {pid} failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(())
    }

    fn onscreen_windows(&self, pid: u32) -> Result<usize, String> {
        // `winlist <pid>` lists the windows of the process and ends with `total=N onscreen=M`
        let tool = rr_tool("winlist");
        let out = Command::new(&tool)
            .arg(pid.to_string())
            .output()
            .map_err(|e| format!("cannot start {}: {e}", tool.display()))?;
        parse_winlist(&String::from_utf8_lossy(&out.stdout)).ok_or(format!("winlist {pid}: no summary line"))
    }

    fn is_frontmost(&self, pid: u32) -> Result<bool, String> {
        let text = output_of("lsappinfo", &["list"])?;
        Ok(parse_frontmost(&text) == Some(pid))
    }

    fn other_instances(&self) -> Result<Vec<u32>, String> {
        // `pgrep -x` matches the whole process name against the pattern: `sharex-desktop` and the copies of it with a suffix.
        // It exits 1 when nothing matches, which is the answer we want, so the exit code is not read.
        let out = Command::new("pgrep")
            .args(["-x", "sharex-desktop.*"])
            .output()
            .map_err(|e| format!("cannot start pgrep: {e}"))?;
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|line| line.trim().parse().ok())
            .collect())
    }

    fn display_count(&self) -> Result<usize, String> {
        // One `Resolution:` line per display that is on
        let text = output_of("system_profiler", &["SPDisplaysDataType"])?;
        Ok(text.lines().filter(|l| l.contains("Resolution:")).count())
    }
}
