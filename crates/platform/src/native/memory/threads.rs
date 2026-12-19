//! The names of the threads of this process (the tests of the worker pools and the diagnostics of plan v6 card C4).
//!
//! A thread that was not given a name is listed as an empty string. Where the OS gives no way to list threads the answer is
//! empty, so a test that counts threads by name must say which OS it needs.

/// The name of every thread of this process, in no particular order.
#[must_use]
pub fn thread_names() -> Vec<String> {
    // One implementation per OS; the others have no way to list threads
    #[cfg(target_os = "macos")]
    {
        macos_thread_names()
    }
    #[cfg(target_os = "linux")]
    {
        linux_thread_names()
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        Vec::new()
    }
}

/// `proc_pidinfo`: `PROC_PIDLISTTHREADS` (6) lists the handles of the threads, `PROC_PIDTHREADINFO` (5) answers a
/// `proc_threadinfo` with the name of the thread of one handle (the values of `sys/proc_info.h`).
#[cfg(target_os = "macos")]
fn macos_thread_names() -> Vec<String> {
    const LIST_THREADS: libc::c_int = 6;
    // SAFETY: `getpid` has no arguments and cannot fail
    let pid = unsafe { libc::getpid() };
    // Room for 1,024 threads, far more than the app starts
    let mut handles = vec![0_u64; 1024];
    let capacity = libc::c_int::try_from(handles.len() * size_of::<u64>()).unwrap_or(libc::c_int::MAX);
    // SAFETY: `handles` is writable for `capacity` bytes
    let filled = unsafe { libc::proc_pidinfo(pid, LIST_THREADS, 0, handles.as_mut_ptr().cast(), capacity) };
    // A refusal means no list
    let count = usize::try_from(filled).unwrap_or(0) / size_of::<u64>();
    let mut names = Vec::new();
    // One question per thread; a thread that ended meanwhile is skipped
    for handle in handles.iter().take(count) {
        // SAFETY: a zeroed `proc_threadinfo` is a valid value (plain integers and a byte array)
        let mut info: libc::proc_threadinfo = unsafe { std::mem::zeroed() };
        let size = libc::c_int::try_from(size_of::<libc::proc_threadinfo>()).unwrap_or(0);
        // SAFETY: `info` is writable for `size` bytes
        let got = unsafe {
            libc::proc_pidinfo(
                pid,
                libc::PROC_PIDTHREADINFO,
                *handle,
                (&raw mut info).cast(),
                size,
            )
        };
        // Only a complete answer has a name
        if got == size {
            let bytes: Vec<u8> = info
                .pth_name
                .iter()
                .take_while(|c| **c != 0)
                .map(|c| c.cast_unsigned())
                .collect();
            names.push(String::from_utf8_lossy(&bytes).into_owned());
        }
    }
    names
}

/// `/proc/self/task/<tid>/comm` holds the name of each thread.
#[cfg(target_os = "linux")]
fn linux_thread_names() -> Vec<String> {
    // Without /proc there is no list
    let Ok(tasks) = std::fs::read_dir("/proc/self/task") else {
        // Nothing to list
        return Vec::new();
    };
    tasks
        .flatten()
        .filter_map(|task| std::fs::read_to_string(task.path().join("comm")).ok())
        .map(|name| name.trim_end().to_owned())
        .collect()
}
