//! OS readings of this process: the numbers `footprint`, `top` and `ps` print, read in-process so they are exact.
//!
//! `phys_footprint` is what `footprint -p` shows and what the plan's gates T1 use; `pkg_idle_wkups` is the `IDLEW` column
//! of `top` (a counter since the start of the process, so a wake-up rate is the growth between two readings).

use std::ffi::c_void;

/// `rusage_info_v2` of `<libproc.h>`: every field is a `u64` after the 16-byte uuid.
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct RusageInfoV2 {
    uuid: [u8; 16],
    user_time: u64,
    system_time: u64,
    pkg_idle_wkups: u64,
    interrupt_wkups: u64,
    pageins: u64,
    wired_size: u64,
    resident_size: u64,
    phys_footprint: u64,
    proc_start_abstime: u64,
    proc_exit_abstime: u64,
    child_user_time: u64,
    child_system_time: u64,
    child_pkg_idle_wkups: u64,
    child_interrupt_wkups: u64,
    child_pageins: u64,
    child_elapsed_abstime: u64,
    diskio_bytesread: u64,
    diskio_byteswritten: u64,
}

/// `mach_timebase_info_data_t`: CPU times of `rusage_info` are in mach ticks, not nanoseconds.
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct MachTimebase {
    numer: u32,
    denom: u32,
}

/// `RUSAGE_INFO_V2` flavour number of `proc_pid_rusage`.
const RUSAGE_INFO_V2: i32 = 2;

unsafe extern "C" {
    /// `<libproc.h>`: resource usage of a process in the flavour asked.
    fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut c_void) -> i32;
    /// `<mach/mach_time.h>`: the ratio between mach ticks and nanoseconds.
    fn mach_timebase_info(info: *mut MachTimebase) -> i32;
}

/// One reading of this process.
#[derive(Debug, Clone, Copy, Default)]
pub struct Snapshot {
    /// `phys_footprint` in bytes (the value of `footprint -p <pid>`).
    pub footprint_bytes: u64,
    /// User plus system CPU time in milliseconds.
    pub cpu_ms: f64,
    /// Idle wake-ups since the start of the process (`top` column `IDLEW`).
    pub idle_wakeups: u64,
    /// Threads of the process.
    pub threads: u32,
}

impl Snapshot {
    /// The footprint in MiB, the unit of `footprint`.
    pub fn footprint_mb(&self) -> f64 {
        self.footprint_bytes as f64 / (1024.0 * 1024.0)
    }
}

/// Reads this process now; a failed call leaves its fields at 0 so the report shows the gap instead of hiding it.
pub fn snapshot() -> Snapshot {
    let pid = std::process::id() as i32;
    let mut usage = RusageInfoV2::default();
    // SAFETY: `usage` is a `repr(C)` buffer at least as large as `rusage_info_v2`, which is what flavour 2 writes.
    let status = unsafe { proc_pid_rusage(pid, RUSAGE_INFO_V2, (&mut usage as *mut RusageInfoV2).cast()) };
    let mut out = Snapshot::default();
    // A zero status means the buffer was filled
    if status == 0 {
        let mut base = MachTimebase::default();
        // SAFETY: `base` is a valid out-parameter of the right layout.
        unsafe { mach_timebase_info(&mut base) };
        // Mach ticks to nanoseconds, then to milliseconds; a zero denominator would be a broken OS answer
        let ns_per_tick = if base.denom == 0 {
            1.0
        } else {
            f64::from(base.numer) / f64::from(base.denom)
        };
        out.footprint_bytes = usage.phys_footprint;
        out.cpu_ms = (usage.user_time + usage.system_time) as f64 * ns_per_tick / 1.0e6;
        out.idle_wakeups = usage.pkg_idle_wkups;
    }
    out.threads = thread_count(pid);
    out
}

/// Threads of `pid` through `proc_pidinfo(PROC_PIDTASKINFO)`; 0 when the call fails.
fn thread_count(pid: i32) -> u32 {
    // SAFETY: `proc_taskinfo` is a plain C struct of integers, for which all-zero bytes are a valid value.
    let mut info: libc::proc_taskinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_taskinfo>() as i32;
    // SAFETY: `info` is a zeroed `proc_taskinfo` and `size` is its size, as the call requires.
    let written = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDTASKINFO,
            0,
            (&mut info as *mut libc::proc_taskinfo).cast(),
            size,
        )
    };
    // The call returns the number of bytes written; anything else is a failure
    if written == size {
        info.pti_threadnum as u32
    } else {
        0
    }
}

/// Seconds since the first call of this function (the clock of the progress trace).
pub fn uptime_secs() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

/// The lines of `vmmap -summary <this pid>` that name the categories the plan lists after Down (IOSurface, IOAccelerator,
/// Malloc, `__DATA`), trimmed. Run as a separate process, so it is read only at a few fixed moments.
pub fn vmmap_categories() -> Vec<String> {
    let pid = std::process::id().to_string();
    // A machine without `vmmap` reports that instead of failing the run
    let Ok(out) = std::process::Command::new("vmmap")
        .args(["-summary", &pid])
        .output()
    else {
        // The row says why the categories are missing
        return vec!["vmmap could not be started".to_owned()];
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = Vec::new();
    // Keep the region-type rows of the summary table that match one of the listed categories
    for line in text.lines() {
        let name = line.trim_start();
        // A row of one of the categories the card lists after Down
        if [
            "IOSurface",
            "IOAccelerator",
            "MALLOC",
            "Malloc",
            "__DATA",
            "VM_ALLOCATE",
            "Metal",
        ]
        .iter()
        .any(|key| name.starts_with(key))
        {
            lines.push(name.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    lines
}
