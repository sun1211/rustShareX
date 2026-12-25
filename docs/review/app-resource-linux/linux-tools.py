#!/usr/bin/env python3
"""Linux answers for the macOS programs that `cargo xtask resource` calls by name. One file, linked under each name.

Every number comes from the kernel (/proc) or the X server; nothing is estimated. Unknown calls of ps go to /usr/bin/ps.
"""
import os
import re
import subprocess
import sys
import time

TICK = os.sysconf("SC_CLK_TCK")
name, args = os.path.basename(sys.argv[0]), sys.argv[1:]


def footprint(pid):
    """Bytes in memory that belong to no file: the definition of `footprint_mib` in crates/e2e-client/src/harness.rs."""
    text = open(f"/proc/{pid}/smaps_rollup").read()
    return {k: int(re.search(rf"^{k}:\s+(\d+)", text, re.M).group(1)) * 1024 for k in ("Pss_Anon", "Pss_Shmem", "SwapPss")}


def cpu_seconds(pid):
    """User and system time of all threads, in steps of 10 ms."""
    fields = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / TICK


def switches(pid):
    """How often a thread of the process went to sleep and was woken again (voluntary context switches, all threads)."""
    total = 0
    for thread in os.listdir(f"/proc/{pid}/task"):
        text = open(f"/proc/{pid}/task/{thread}/status").read()
        total += int(re.search(r"^voluntary_ctxt_switches:\s+(\d+)", text, re.M).group(1))
    return total


def run(*argv):
    return subprocess.run(argv, capture_output=True, text=True).stdout


def windows(pid):
    """The managed windows of the process (the toast and the overlay are not managed)."""
    found = re.findall(r"0x[0-9a-f]+", run("xprop", "-root", "_NET_CLIENT_LIST"))
    return [w for w in found if run("xprop", "-id", w, "_NET_WM_PID").split()[-1:] == [pid]]


def busiest(seconds):
    def snapshot():
        out = {}
        for pid in filter(str.isdigit, os.listdir("/proc")):
            try:
                out[pid] = (cpu_seconds(pid), open(f"/proc/{pid}/comm").read().strip())
            except OSError:
                pass
        return out
    a = snapshot()
    time.sleep(seconds)
    b = snapshot()
    rows = sorted(((b[p][0] - a[p][0]) / seconds * 100, p, b[p][1]) for p in b if p in a)[::-1][:12]
    print("PID COMMAND %CPU")
    for share, pid, command in rows:
        print(pid, command, f"{share:.1f}")


def top_window(pid, seconds):
    def sample(cpu):
        print("PID %CPU IDLEW POWER #TH #PORTS")
        # POWER and #PORTS have no meaning on Linux: 0
        print(pid, f"{cpu:.1f}", switches(pid), "0.0", len(os.listdir(f"/proc/{pid}/task")), 0, flush=True)
    before = cpu_seconds(pid)
    sample(0.0)
    time.sleep(seconds)
    sample((cpu_seconds(pid) - before) / seconds * 100)


if name == "footprint":
    parts = footprint(args[1])
    total = sum(parts.values())
    print(f"app [{args[1]}]: 64-bit    Footprint: " + (f"{total} B" if "-f" in args else f"{total // 1024} KB"))
    for part, size in parts.items():
        print(f"{size // 1024} KB 0 B 0 B 1 {part}")
elif name == "physfoot":
    print(f"phys_footprint_bytes={sum(footprint(args[0]).values())}")
elif name == "ps" and args[:2] == ["-o", "rss=,time="]:
    status = open(f"/proc/{args[3]}/status").read()
    seconds = cpu_seconds(args[3])
    print(re.search(r"VmRSS:\s+(\d+)", status).group(1), f"{int(seconds // 60)}:{seconds % 60:05.2f}")
elif name == "ps" and args[:1] == ["-M"]:
    print("THREAD", *os.listdir(f"/proc/{args[2]}/task"), sep="\n")
elif name == "ps":
    os.execv("/usr/bin/ps", ["ps", *args])
elif name == "lsof":
    print("FD", *os.listdir(f"/proc/{args[1]}/fd"), sep="\n")
elif name == "top":
    seconds = int(args[args.index("-s") + 1])
    top_window(args[args.index("-pid") + 1], seconds) if "-pid" in args else busiest(seconds)
elif name == "sw_vers":
    print(run("sh", "-c", ". /etc/os-release; echo $PRETTY_NAME").strip())
elif name == "sysctl":
    print(re.search(r"model name\s*:\s*(.*)", open("/proc/cpuinfo").read()).group(1))
elif name == "system_profiler":
    print("\n".join("Resolution: " + line for line in run("xrandr").splitlines() if " connected" in line))
elif name == "lsappinfo":
    print(f'1) "app" (in front)\n    pid = {run("xdotool", "getwindowfocus", "getwindowpid").strip()} ')
elif name == "inject":
    # The harness presses the macOS default hotkeys; these are the Linux defaults of the same two jobs, and Escape
    subprocess.run(["xdotool", "key", {"18": "ctrl+Print", "19": "Print", "53": "Escape"}[args[0]]], check=True)
elif name == "axclose":
    for window in windows(args[0]):
        subprocess.run(["wmctrl", "-i", "-c", window], check=True)
elif name == "winlist":
    found = windows(args[0])
    for window in found:
        print("onscreen layer=0", window)
    print(f"total={len(found)} onscreen={len(found)}")
else:
    sys.exit(f"{name}: not known here")
