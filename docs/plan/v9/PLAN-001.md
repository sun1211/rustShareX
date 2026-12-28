---
plan_id: PLAN-001
title: Cut the copies of big buffers
status: done
size: M
created: 2026-12-27
base_version: cc04f8dd218f655f58569ad88e0c6347d682f5bd
---

# PLAN-001: Cut the copies of big buffers

## 0. At a glance

| | |
|---|---|
| **Goal** | Uploads, "copy image", the Studio preview and the editor stop holding or making extra copies of files and pictures. |
| **Finished when** | A 100 MiB upload peaks at 260 MiB or less (today 527 MiB), a copied picture is no longer encoded and decoded before the clipboard gets it (Linux, Windows), the Studio frame cache stays at 64 MiB or less per video, and no test that passes today fails. |
| **Main risk** | Step S3 changes the type of the request body in about 40 files; a wrong edit could change what is sent to an upload host. The existing request tests compare the bytes. |
| **Human needed for** | Approved by the owner on 2026-12-27 ("evaluate, refine, fully implement, test and verify"). Q1 and Q2 have a default, neither blocks. |

**Step map**

```mermaid
flowchart LR
    S1["S1<br/>benchmark script runs again"] --> S9["S9<br/>documents say the new limits"]
    S2["S2<br/>upload memory probe"] --> S3["S3<br/>request body is shared"]
    S3 --> S4["S4<br/>form body built once"]
    S4 --> S9
    S5["S5<br/>clipboard takes pixels"] --> S9
    S6["S6<br/>Studio cache has a byte limit"] --> S9
    S7["S7<br/>editor render moves its pixels"] --> S9
    S8["S8<br/>big blocks grow without a copy"] --> S9
    S9 --> V["Verify<br/>all tests"]
```

S1, S2, S5, S6, S7 and S8 do not depend on each other. One agent should still do them one after the other: they share one build folder.

**Progress**

| Step | Result | Depends on | Covers | Status |
|---|---|---|---|---|
| S1 | The Linux benchmark script finds its helper | none | R7 | done |
| S2 | A script measures the peak memory of an upload | none | R1 | done |
| S3 | The request body is shared, not copied | S2 | R1, R2 | done |
| S4 | The form body is built in one pass | S3 | R1, R2 | done |
| S5 | The clipboard takes pixels on Linux and Windows | none | R3 | done |
| S6 | The Studio frame cache has a byte limit | none | R4 | done |
| S7 | A full editor render moves its pixels | none | R5 | done |
| S8 | Big blocks grow without a copy on Linux | none | R6 | done |
| S9 | The documents say the new limits | S1, S4, S5, S6, S7, S8 | R7 | done |

## 0.1 Evaluation and refinements (2026-12-27, before the first step)

**Verdict: approved with the refinements below.** The base commit equals `HEAD`, and each copy the plan names was found in the
code at the named place. Goals, steps, limits and scope are unchanged.

| # | What was wrong or missing for this project | Refinement |
|---|---|---|
| E1 | T15 had the unfilled text `@@RES@@` as its expected result, so it could not pass or fail | The result is compared with the base commit on the same computer (T15) |
| E2 | The plan can only run on Linux x86-64; the owner works on macOS (Apple M1) | S1 to S9 are done on macOS; what is Linux only (S5 clipboard, S8, `VmHWM`) runs in a Linux arm64 container |
| E3 | The probe of S2 reads `/proc`, which macOS does not have | On macOS it reads the peak footprint of `/usr/bin/time -l`; same limits. (`ru_maxrss` was tried first: 384 to 518 MiB for the same upload, because macOS compresses pages) |
| E4 | S7 was proven by a `grep`, S6 by unit tests only. Neither shows that memory is saved | T16 measures both before and after: a real video and a 4K picture |
| E5 | No test drove the desktop app, although the changed code is used by it | T17 runs the E2E suites of upload, copy, editor and Studio in the real app |
| E6 | `docs/convention.md` section 4 wants plans in `docs/plan/` | The plan is `docs/plan/v9/PLAN-001.md` (closes A2) |
| E7 | S5 needs a rig that takes another clipboard | `features/domain/tasks/tests/common/mod.rs` is in the file list |
| E8 | The numbers of section 5 belong to another computer | The base commit was run again on both systems (section 5) |

**What each step gives per system** (so that nobody expects a gain where there is none):

| Step | macOS | Linux | Windows |
|---|---|---|---|
| S3, S4 upload | yes | yes | yes, not run |
| S5 clipboard | no: `NSPasteboard` wants a PNG (R3) | yes | yes, not run |
| S6 Studio, S7 editor | yes | yes | yes, not run |
| S8 `mremap` | no: macOS has no `mremap` | yes | no: the allocator is not used there |

## 1. Purpose

**Original request** (exact words):

> deep dive check the current, focus on performance, resource consumtion.
> This is simple report for other project, but the same struct, architect.
> I need improve performance, optimize resource consumption.
> Not implement, anythings, we need to make plan first.
>
> Things and create plan to do

**What it means:** Study how the ShareX Rust app uses memory and processor time, find what can be better, and write a plan. Change no product code. The request mentions a "simple report for other project", but no report was attached; this plan uses the reports inside this repository instead (see A1). "Things" is read as "think".

**Why it matters:** The app is already light while it waits (16.5 MB, 0 % processor on Linux). The waste is in active use: sending one file needs about five times its size in memory, so a long screen recording can use gigabytes. The people who feel it are users who upload recordings, copy large captures or edit videos in Studio.

**Requirements**

| ID | Requirement | Priority |
|---|---|---|
| R1 | An upload of a 100 MiB file through a custom uploader peaks at 260 MiB of resident memory or less, for a form body and for a binary body | must |
| R2 | The bytes sent to an upload host are the same as before | must |
| R3 | On Linux and Windows the step "Copy image to clipboard" gives the clipboard the pixels, with no PNG encode and no PNG decode before it; the pixels are the same as before. macOS still gets a PNG | must |
| R4 | One Studio frame cache holds 67,108,864 bytes (64 MiB) of pictures or less, or exactly one picture when a single one is larger | must |
| R5 | A full render of the editor picture does not copy the finished pixels a second time | should |
| R6 | On Linux, growing a block of 64 MiB or more to twice its size causes fewer than 1,000 minor page faults (today 16,386) | should |
| R7 | The project's Linux benchmark script starts, and `docs/architect.md` and `docs/convention.md` name the new limits | must |

**Out of scope:** The study found more than fits in one plan. These are separate plans, most important first:

- **PLAN-002, Windows start and window memory:** start to tray takes 1,955 ms (limit 200) and an open window 103 MB (limit 55); starting with OpenGL gave 340 to 400 ms and 55 MB. Needs a Windows computer with an unlocked screen.
- **PLAN-003, macOS long use:** 35 captures and 5 window cycles add 35 to 38 MB (limit 3), 5 editor sessions add 80 MB (limit 5), and a capture encodes the same PNG twice (clipboard and file). Needs a Mac.
- **PLAN-004, program size:** 49.18 MB on Linux (limit 38). The remaining savings were declined earlier, so the owner decides first.
- **PLAN-005, streaming uploads:** send files from disk instead of memory (peak near 0 × the file size). Changes the uploader interfaces.
- **PLAN-006, picture tiles and overlay:** the main window decodes up to 4 full-size pictures at once for small tiles; the region overlay keeps a second copy of each display.
- **PLAN-007, resource checks in CI for Linux and Windows:** `bench.yml` runs on macOS only.

Also not included: Wayland, a real graphics card, GIF conversion memory (596 MB in FFmpeg), and any new setting.

## 2. Context

| | Now | After this plan |
|---|---|---|
| Copies of the file alive while a form upload is built | 4 | 2 |
| Copies alive while it is sent (form or binary) | 5 | 2 |
| Peak memory, 100 MiB form upload | 527 MiB | 260 MiB or less |
| Peak memory, 100 MiB binary upload | 527 MiB | 260 MiB or less |
| PNG work for "copy image" on Linux | encode, decode, encode again | one encode, inside the clipboard library |
| Processor time of that extra work, 4K picture | about 640 ms (encode 570 to 584, decode 69 to 72); Full HD: about 160 ms. Measured for this plan in a release build, 2 runs of 7 rounds, on an artificial picture | 0 ms |
| Studio frame cache | 64 pictures of any size: 127 MiB at 960x540, up to 2.0 GiB for a 4K recording cropped to a quarter of its width | 64 MiB |
| Copies made by a full editor render | one extra (8.3 MB at Full HD, 33 MB at 4K) | none |
| Growing a mapped block on Linux | new block, copy, free | the kernel moves the pages |

**Facts to know**

| Fact | Source |
|---|---|
| An upload holds the whole file: it is read into `Data.bytes` and passed on as `&[u8]` | `features/domain/tasks/src/pipeline/upload/step.rs:366` |
| `send_file` copies the file into a `Part`, `create_multipart` copies it into a segment, `to_bytes` copies it into the body | `libs/uploaders/src/request.rs:477`, `libs/http-codec/src/multipart.rs:127`, `libs/http-codec/src/multipart.rs:145` |
| The body is then copied three more times: into the request, into the platform request, and into the worker thread's job | `libs/uploaders/src/request.rs:333`, `features/domain/upload/src/transport.rs:45`, `crates/platform/src/native/common/net/http.rs:126` |
| The worker of the HTTP client may outlive the call (a cancelled call returns at once), so it cannot borrow the body; it can share it | `crates/platform/src/native/common/net/http.rs`, module text |
| The header of a form part does not depend on how the file body is held | `libs/http-codec/src/multipart.rs:80` |
| "Copy image" encodes a PNG; the Linux and Windows clipboard decodes it and hands pixels to `arboard` | `features/domain/tasks/src/pipeline/image_steps.rs:492`, `crates/platform/src/native/desktop/clipboard.rs:93` |
| `arboard` 3.7.0 encodes those pixels to PNG again on Linux | `arboard-3.7.0/src/platform/linux/x11.rs:1072` |
| "Copy image" and "Save image" are both on by default, so this runs on nearly every capture | `libs/config/src/generated.rs:198` |
| The Studio cache counts pictures (64), not bytes | `features/domain/studio/src/decode.rs:14` |
| A preview is at most 960 pixels wide, but a cropped recording is decoded larger, up to its full size | `features/domain/studio/src/hub.rs:30`, `features/domain/studio/src/hub.rs:159` |
| The cache is used for still pictures (seeking), not while playing | `features/domain/studio/src/hub.rs:527` |
| A full editor render ends with `rendered.data().to_vec()` although `into_data()` moves the bytes | `features/domain/editor/src/composite.rs:152`, `libs/raster/src/image.rs:111` |
| The large-block allocator has no `mremap`; growing 1 MiB to 128 MiB took 175 to 189 ms with copies and 71 to 78 ms with `mremap` | `crates/platform/src/native/memory/large.rs:87`; measured for this plan in a stand-alone program, 2 runs of 9 rounds |
| The benchmark script points to a folder that was renamed | `docs/review/2026-12-26_0441-linux/bench/run.sh:16` names `docs/review/app-resource-linux`, which does not exist |
| Waiting in the tray is already good and is not a target here | `docs/review/2026-12-26_0441-linux/04-performance.md`, section 2 |

**Files and places**

| Path or place | What it is | Action |
|---|---|---|
| `docs/review/2026-12-26_0441-linux/bench/run.sh` | Linux benchmark script | change (S1) |
| `scripts/measure/upload-peak.py` | memory probe for uploads | create (S2) |
| `libs/http-codec/src/{http,multipart,oauth2,loopback}.rs` | request and form body types | change (S3, S4) |
| `libs/uploaders/src/request.rs`, `libs/uploaders/src/replay.rs`, `libs/uploaders/src/destinations/**` | build the requests | change (S3, S4) |
| `libs/uploaders/tests/**` | request tests | change, type only (S3); add a test (S4) |
| `crates/platform/src/net.rs`, `crates/platform/src/native/common/{updater.rs,net/**}`, `crates/platform/src/fake/net.rs`, `crates/platform/src/contract/data.rs`, `crates/platform/src/tests_r111.rs` | platform HTTP request | change (S3) |
| `features/domain/upload/src/**`, `features/domain/upload/tests/**` | upload feature | change (S3) |
| Every other file that builds an `HttpRequest`: `features/domain/{editor/src/host.rs,history/src/commands/edit.rs,update/src/feed.rs,tools-data/src/ocr/real.rs,recording/src/ffmpeg/{commands,install}.rs,tools-image/src/{real,models}.rs,studio/src/speech.rs}`, `apps/desktop/src/upload_host.rs`, `apps/cli/src/commands/upload.rs` | other users of the HTTP client | change only where the compiler asks (S3) |
| `crates/platform/src/clipboard.rs`, `crates/platform/src/native/desktop/clipboard.rs` | clipboard trait and the Linux/Windows clipboard | change (S5) |
| `features/domain/tasks/src/pipeline/image_steps.rs`, `features/domain/tasks/tests/{image.rs,common/mod.rs}` | the copy step and its tests | change (S5) |
| `features/domain/studio/src/decode.rs` | Studio decoder | change (S6) |
| `features/domain/editor/src/composite.rs` | editor picture | change (S7) |
| `crates/platform/src/native/memory/large.rs`, `crates/platform/tests/large_alloc.rs` | allocator and its tests | change (S8) |
| `docs/architect.md`, `docs/convention.md` | limits and rules | change (S9) |
| `crates/platform/src/native/macos/clipboard.rs`, `xtask/budgets/*.toml` | macOS clipboard, accepted limits | read only |

**Terms:** *Peak memory* is `VmHWM` of `/proc/<pid>/status`, the largest resident size a process reached. *Form body* is `multipart/form-data`. *Studio* is the video editor of the app. *Gate* is a check of `cargo xtask`.

## 3. Analysis and decisions

**Options compared**

| Option | Good | Bad | Chosen |
|---|---|---|---|
| A. Remove copies inside the present interfaces (share the body, hand pixels over, limit by bytes) | Proven on Linux in this container; every step can be undone alone; same bytes and pixels | Uploads still need twice the file size | yes |
| B. Stream uploads from disk | Peak near 0 × the file size | Changes the interface of every uploader; hosts that sign or hash the body need two passes; large risk for R2 | no, later as PLAN-005 |
| C. Start with Windows start time or macOS long use | Largest numbers a user sees | Cannot be run or checked here; a wrong graphics choice can make the overlay black | no, PLAN-002 and PLAN-003 |

**Decision:** Option A. It has the best gain for its risk, and every result can be checked on Linux. The implementer does not reopen this.

Smaller decisions, also closed:

- The shared body is `Arc<Vec<u8>>`, not `Arc<[u8]>`: turning a `Vec` into `Arc<[u8]>` copies it.
- The clipboard gets a second method instead of a changed one, so macOS and the test clipboard keep their behavior.
- The Studio limit is 64 MiB: 32 pictures at 960x540 instead of 64. Seeking back further than that decodes again.

**Assumptions**

| ID | Assumption | How to check | If it is wrong |
|---|---|---|---|
| A1 (accepted by the owner's approval) | The missing "report for other project" would not change this plan | Ask the owner to attach it | Compare it with section 1, change the plan before S1 |
| A2 (closed, see E6) | The owner wants the plan in `plans/`, as the request says, although the project keeps plans in `docs/plan/` | Ask the owner | Move the file, nothing else changes |
| A3 | Windows gains from S5 as Linux does; only its code was read, it was not run | On Windows: copy a capture, paste it in Paint | Make `takes_pixels` return `cfg!(target_os = "linux")` and record it in the Log |
| A4 | A Studio cache of 32 pictures instead of 64 is not noticed when seeking | In Studio, step back and forth over 40 frames | Raise `CACHE_BYTES` to 128 MiB and record it in the Log |
| A5 (changed, see E2) | The implementer works on macOS and a Linux arm64 container with network access to crates.io and github.com (`skia-safe` downloads a prebuilt library) | `cargo fetch --locked`, exit code 0 | Stop |
| A6 | The memory of the 4K cropped case (2.0 GiB) is worked out from the code (3840 × 2160 × 4 bytes × 64), not measured | The unit test of S6 | No effect on the step: the byte limit covers every size |

**Open questions**

| ID | Question | Blocking | Default if no answer |
|---|---|---|---|
| Q1 | Is a Windows computer or a Mac available for PLAN-002 and PLAN-003? They hold the largest remaining problems | no | Do PLAN-001 first |
| Q2 | Is 64 MiB per Studio video right, or should seeking keep more pictures? | no | 64 MiB |

## 4. Rules for the agent using this plan

**If you are asked to implement:** check that the plan status is `ready` or `in_progress`, run section 5, set the plan status to `in_progress`, then do section 6 from the first step that is not `done`. You may edit only the statuses, Evidence and the Log. When all steps are `done`, set the plan status to `verifying`.

**If you are asked to verify:** use a session that did not do the work. Follow section 8. Do not trust earlier evidence and do not fix anything. You may edit only section 8, the Log and the statuses.

**Rules**

1. Read the whole plan before you change anything.
2. Do the steps in dependency order. Start a step only when every step it depends on is `done`.
3. A step is `done` only after its check passes. Paste the real output as evidence.
4. Change only the files listed in section 2. If you need another file, write the reason in the Log first.
5. Never change a requirement, test or expected result to make something pass. In S3 a test may change only from `body: x` to `body: x.into()`, from `Body::Bytes(x)` to `Body::Bytes(x.into())`, or by adding `*` / `&` where the compiler asks for it.
6. If a check fails, use the step's "If it fails" line. After 2 failed fixes, stop.
7. Read `CLAUDE.md` first. From it: write the new test before the change and show that it fails; comment every guard, loop, match and formula; commit as Conventional Commits with the line `Refs: PLAN-001` and no `Co-Authored-By` or AI line; one commit per step.

**Stop and ask the human when:**

- 2 fixes for the same step have failed
- the plan and the real project do not match
- an assumption in section 3 is wrong, and its row says to stop
- the next action deletes data, costs money, publishes something or needs a password or key
- a test shows that the bytes sent to a host changed

When you stop, set the step and the plan to `blocked` and write in the Log: what you tried, the exact error, and what you need. After the human answers, record the answer in the Log, set both back to `doing` and `in_progress`, and continue.

**Do not touch:** `crates/platform/src/native/macos/`, `vendor/`, `fixtures/`, `xtask/budgets/`, expected values in any test, the after-capture order of steps, and the PNG settings of saved files.

## 5. Before you start

Run everything from the repository root on Linux. Install once: `apt-get install -y xvfb xauth dbus-x11 openbox xdotool wmctrl picom hsetroot x11-xserver-utils x11-utils pulseaudio gnome-keyring mesa-vulkan-drivers ffmpeg` and the `-dev` packages named in `.github/workflows/ci.yml`.

| Check | How | Expected |
|---|---|---|
| Project is at the planned version | `git diff --stat cc04f8dd218f655f58569ad88e0c6347d682f5bd HEAD -- . ':!docs/plan/v9'` | no output |
| Tools are installed | `cargo --version && python3 --version && ffmpeg -version \| head -1` | `cargo 1.100.0`, Python 3.x, an FFmpeg version line (without FFmpeg the Studio decoder tests skip themselves) |
| Tests pass before any change | `TEST` (below) | `passed 1103 failed 2 ignored 2`. The 2 failures come from the container and are explained in `docs/review/2026-12-26_0441-linux/03-linux-health.md`: `kill_tree_stops_grandchildren` (ended processes are not collected) and `a_creation_the_os_delivers_twice_is_reported_once` (`fs.inotify.max_user_instances` is 128). On a normal computer both may pass |
| Gates pass before any change | `GATES` (below) | nine lines, each ends with `exit 0` |

**The same baseline on the owner's computer** (base commit, 2026-12-27; `TEST` without `xvfb-run … linux-session.sh` on macOS):

| System | Tests | Failed |
|---|---|---|
| macOS (Apple M1) | `passed 1117 failed 0 ignored 2` | none |
| Linux (arm64 container, `--init`) | `passed 1103 failed 2 ignored 2` | `another_recording_is_put_into_the_timeline`, `playback_runs_in_real_time_and_stops_at_the_end`: time limits, while macOS built at the same time. Alone, both pass 3 of 3 |

`TEST` is this command. The first build takes long; run it in the background.

```bash
xvfb-run -a -s "-screen 0 1280x800x24 -noreset" dbus-run-session -- ./scripts/ci/linux-session.sh cargo test --locked --no-fail-fast -p sx-http-codec -p sx-uploaders -p sx-platform -p sx-feature-upload -p sx-feature-studio -p sx-feature-editor -p sx-feature-tasks > target/plan-001-tests.log 2>&1; awk '/^test result/{p+=$4;f+=$6;i+=$8} END{print "passed",p,"failed",f,"ignored",i}' target/plan-001-tests.log
```

`GATES` is this command. It prints one line per check.

```bash
for g in layers boundaries contracts duplicates comments ui-rule settings-readers resource-rules i18n; do cargo xtask $g > target/gate-$g.log 2>&1; echo "$g exit $?"; done
```

`cargo xtask ci` as a whole is not used: it stops at the first failure and its E2E suites take about two hours. `GATES`, `TEST` and T14 run the parts this plan can break. The CI of a pull request runs `cargo xtask ci` (with `--no-e2e` on Linux) on all three systems; that includes `cargo deny`, which needs a tool that may not be installed.

## 6. Steps

### S1: Repair the path in the Linux benchmark script

- **Why:** the resource limits can only be checked on Linux with this script, and it fails today.
- **Depends on:** none
- **Covers:** R7
- **Files or place:** `docs/review/2026-12-26_0441-linux/bench/run.sh`

**Do**

1. Replace `docs/review/app-resource-linux/linux-tools.py` with `docs/review/2026-12-26_1101_app-resource-linux/linux-tools.py`.

**Expected result:** the links the script makes in `target/linux-tools` point to a file that exists.

**Check:**

```bash
p=$(grep -o 'docs/review/[^"]*linux-tools.py' docs/review/2026-12-26_0441-linux/bench/run.sh); echo "$p"; test -f "$p" && echo found; bash -n docs/review/2026-12-26_0441-linux/bench/run.sh && echo syntax-ok
```

**Pass when:** the output is the new path, `found` and `syntax-ok`.

**If it fails:** the review folder was renamed again; find it with `git ls-files | grep linux-tools.py`.

**Undo:** `git checkout -- docs/review/2026-12-26_0441-linux/bench/run.sh`

**Evidence:**

```text
docs/review/2026-12-26_1101_app-resource-linux/linux-tools.py
found
syntax-ok
```

### S2: Add a script that measures the peak memory of an upload

- **Why:** R1 is a number, so it needs a measurement that anybody can repeat.
- **Depends on:** none
- **Covers:** R1
- **Files or place:** `scripts/measure/upload-peak.py` (new)

**Do**

1. Create the file with exactly this content:

```python
#!/usr/bin/env python3
"""Peak memory of `sharex-cli upload` for a file sent to a server on this computer (PLAN-001, R1).

usage: upload-peak.py <sharex-cli binary> <size in MiB> multipart|binary [limit in MiB]
Exit code 1 when the upload fails, the server gets a wrong size, or the peak is above the limit.
"""
import http.server, json, os, subprocess, sys, tempfile, threading, time

EXE, MIB, MODE = os.path.abspath(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
LIMIT = float(sys.argv[4]) if len(sys.argv) > 4 else None
received = []


class Host(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        left = total = int(self.headers["Content-Length"])
        # Read and drop the body in small pieces, so this script stays small
        while left:
            piece = self.rfile.read(min(1 << 20, left))
            if not piece:
                break
            left -= len(piece)
        received.append(total - left)
        answer = b"http://localhost/abc"
        self.send_response(200)
        self.send_header("Content-Length", str(len(answer)))
        self.end_headers()
        self.wfile.write(answer)

    def log_message(self, *_):
        pass


def peak_kib(pid):
    # The process may end between two looks
    try:
        with open(f"/proc/{pid}/status") as status:
            return next((int(l.split()[1]) for l in status if l.startswith("VmHWM")), 0)
    except OSError:
        return 0


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Host)
threading.Thread(target=server.serve_forever, daemon=True).start()
with tempfile.TemporaryDirectory() as folder:
    data, uploader = f"{folder}/data.bin", f"{folder}/local.sxcu"
    with open(data, "wb") as out:
        out.write(b"x")
        # Random bytes, so that nothing can be compressed or shared
        for _ in range(MIB):
            out.write(os.urandom(1 << 20))
    item = {
        "Version": "17.0.0", "Name": "local", "DestinationType": "FileUploader", "RequestMethod": "POST",
        "RequestURL": f"http://127.0.0.1:{server.server_port}/", "URL": "{response}",
        "Body": "MultipartFormData" if MODE == "multipart" else "Binary",
    }
    if MODE == "multipart":
        item["FileFormName"] = "file"
    with open(uploader, "w") as out:
        json.dump(item, out)
    env = {k: v for k, v in os.environ.items() if "proxy" not in k.lower()} | {"HOME": folder}
    run = subprocess.Popen([EXE, "upload", data, "--uploader", uploader], env=env, stdout=subprocess.PIPE, text=True)
    peak = 0
    while run.poll() is None:
        peak = max(peak, peak_kib(run.pid))
        time.sleep(0.005)
    url = run.stdout.read().strip()
    size = os.path.getsize(data)
peak /= 1024
# A form body is a little longer than the file, a binary body is exactly the file
sent_ok = len(received) == 1 and (received[0] == size if MODE == "binary" else size < received[0] < size + 1024)
ok = run.returncode == 0 and url == "http://localhost/abc" and sent_ok and (LIMIT is None or peak <= LIMIT)
print(f"{MODE} {MIB} MiB: peak {peak:.0f} MiB, exit {run.returncode}, server got {received}, {'PASS' if ok else 'FAIL'}")
sys.exit(0 if ok else 1)
```

2. Run the check below and paste the two numbers as the "before" values.

**Expected result:** the script prints the peak of today.

**Check:**

```bash
cargo build --locked -p sharex-cli && for m in multipart binary; do python3 scripts/measure/upload-peak.py target/debug/sharex-cli 100 $m; done
```

**Pass when:** both lines end with `PASS`, and the peaks are within 10 % of 527 MiB (multipart) and 527 MiB (binary).

**If it fails:** a `FAIL` with exit 1 and an empty server list means the upload did not reach the server; look for a proxy variable whose name does not contain "proxy".

**Undo:** `rm scripts/measure/upload-peak.py`

**Evidence:**

The base commit, before any change (2 runs each, all equal within 1 MiB):

```text
macOS   multipart 100 MiB: peak 505 MiB, exit 0, server got [104857825], PASS
macOS   binary 100 MiB: peak 505 MiB, exit 0, server got [104857601], PASS
Linux   multipart 100 MiB: peak 518 MiB, exit 0, server got [104857825], PASS
Linux   binary 100 MiB: peak 519 MiB, exit 0, server got [104857601], PASS
```

Both are within 10 % of 527 MiB. With a limit below the peak the script answers `FAIL` and exit code 1.

### S3: Share the request body instead of copying it

- **Why:** three of the five copies are made only to pass the body from one layer to the next.
- **Depends on:** S2
- **Covers:** R1, R2
- **Files or place:** the rows marked S3 in section 2

**Do**

1. Write the test first, in `features/domain/upload/tests/transport.rs`: `the_body_reaches_the_client_without_a_copy`. It uses a small client that implements `HttpClient`, stores `request.body.as_ptr() as usize` and answers status 200. The test sends a `Body::Bytes` of 1,000,000 bytes and asserts that the stored address equals the address of the bytes in the request it sent. Run it: it must fail.
2. In `libs/http-codec/src/http.rs` change `Body::Bytes(Vec<u8>)` to `Body::Bytes(Arc<Vec<u8>>)` (`std::sync::Arc`).
3. In `libs/uploaders/src/request.rs` change `RequestOptions::body` from `Vec<u8>` to `Arc<Vec<u8>>`. In `send`, use `Body::Bytes(Arc::clone(&options.body))`.
4. In `crates/platform/src/net.rs` change `HttpRequest::body` from `Vec<u8>` to `Arc<Vec<u8>>`. Update its comment: the body is shared, cloning a request copies no bytes.
5. In `features/domain/upload/src/transport.rs` use `Arc::clone(bytes)` for `Body::Bytes`, and `Arc::default()` for `Body::Empty`. Do the same in `features/domain/upload/src/accounts.rs:93`.
6. Leave `request: request.clone()` in `crates/platform/src/native/common/net/http.rs:126` as it is; it now copies a pointer. Add a comment that says so.
7. Run `cargo check --workspace --all-targets`, and again with `--features sx-platform/native-tests,sharex-desktop/e2e` (without it the network tests are not compiled), and correct each reported place. A `Vec` becomes a body with `.into()`. Do not add `.to_vec()` or `(*body).clone()` anywhere.

**Expected result:** from the finished body to the socket there is one buffer.

**Check:**

```bash
cargo check --workspace --all-targets 2>&1 | tail -1; cargo test --locked -p sx-http-codec -p sx-uploaders -p sx-feature-upload 2>&1 | grep -E '^test result|FAILED|without_a_copy'; cargo build --locked -p sharex-cli && python3 scripts/measure/upload-peak.py target/debug/sharex-cli 100 binary 260
```

**Pass when:** the first line starts with `Finished`, `the_body_reaches_the_client_without_a_copy ... ok` appears, every `test result` line says `ok` with `0 failed`, and the last line ends with `PASS`.

**If it fails:** a peak near 300 MiB or more means one layer still copies; search the changed files for `.to_vec()` and `.clone()` on a body.

**Undo:** `git revert` of the commit of this step

**Evidence:**

The new test on the old code: `left: [(529174364160, 1000000)] right: [(529175379968, 1000000)]` (two buffers). After the change:

```text
Finished `dev` profile [unoptimized] target(s) in 4.36s        (cargo check --workspace --all-targets)
test the_body_reaches_the_client_without_a_copy ... ok
every test result line of the three crates: ok, 0 failed
binary 100 MiB: peak 205 MiB, exit 0, server got [104857601], PASS
```

The tests changed in type only (`.into()`, `*`). A form upload was at 405 MiB here; S4 removes the rest.

### S4: Build the form body in one pass

- **Why:** a form upload copies the file into the part, into a segment and into the body. Only the last one is needed.
- **Depends on:** S3
- **Covers:** R1, R2
- **Files or place:** `libs/http-codec/src/multipart.rs`, `libs/uploaders/src/request.rs`

**Do**

1. Write the test first, in the test module of `libs/http-codec/src/multipart.rs`: `a_streamed_file_fills_to_the_same_bytes`. It encodes one field and one file, once with `FileBody::Bytes(data.clone())` and `to_bytes()`, and once with `FileBody::Stream { length: Some(data.len() as u64) }` and `fill(&data)`. It asserts that both results are equal, and that the capacity of the filled buffer equals its length. Use the data `b"abc"` and empty data. It must fail to compile before point 2.
2. Add to `impl Multipart`: `pub fn fill(&self, file: &[u8]) -> Vec<u8>`. It starts with `Vec::with_capacity(content_length)` (0 when unknown), appends each `Segment::Bytes`, and appends `file` for a `Segment::Stream`. Its doc comment says that it is for a form with one streamed file.
3. In `send_file` in `libs/uploaders/src/request.rs`, in the branch without `related_data`, use `FileBody::Stream { length: u64::try_from(data.len()).ok() }` instead of `FileBody::Bytes(data.to_vec())`, and `multipart.fill(data)` instead of `multipart.to_bytes().unwrap_or_default()`.
4. In the branch with `related_data`, make the tail first and create the buffer with the full capacity (`head.len() + data.len() + tail.len()`), then append head, data and tail.

**Expected result:** a form upload holds the file and one body.

**Check:**

```bash
cargo test --locked -p sx-http-codec -p sx-uploaders -p sx-feature-upload 2>&1 | grep -E '^test result|FAILED|same_bytes'; cargo build --locked -p sharex-cli && python3 scripts/measure/upload-peak.py target/debug/sharex-cli 100 multipart 260
```

**Pass when:** `a_streamed_file_fills_to_the_same_bytes ... ok` appears, every `test result` line says `ok` with `0 failed`, and the last line ends with `PASS`.

**If it fails:** a request test that reports other bytes means the order of the segments changed; compare `fill` with `to_bytes`. Do not change the test.

**Undo:** `git revert` of the commit of this step

**Evidence:**

```text
error[E0599]: no method named `fill` found for struct `Multipart`        (the test before the method)
test multipart::tests::a_streamed_file_fills_to_the_same_bytes ... ok
passed 352 failed 0 ignored 0                                            (sx-http-codec, sx-uploaders, sx-feature-upload)
multipart 100 MiB: peak 205 MiB, exit 0, server got [104857825], PASS    (limit 260)
```

The test also compares both bodies with the text of the wire written out by hand.

### S5: Hand pixels to the clipboard on Linux and Windows

- **Why:** the picture is encoded and decoded for nothing before the clipboard library gets its pixels.
- **Depends on:** none
- **Covers:** R3
- **Files or place:** `crates/platform/src/clipboard.rs`, `crates/platform/src/native/desktop/clipboard.rs`, `features/domain/tasks/src/pipeline/image_steps.rs`, `features/domain/tasks/tests/image.rs`

**Do**

1. Write the test first, in `features/domain/tasks/tests/image.rs`: `copy_image_hands_pixels_to_a_clipboard_that_takes_them`. It uses a clipboard that forwards to `RecordingClipboard`, answers `true` to `takes_pixels`, stores width, height and bytes of `write_pixels`, and counts `write_image` calls. After a capture of a 4x4 picture with `COPY_IMAGE_TO_CLIPBOARD`, the task is `Completed`, the stored bytes equal the captured bytes, and the `write_image` count is 0. If the test rig cannot take another clipboard, add a parameter to it in `features/domain/tasks/tests/common/mod.rs` and note the file in the Log.
2. Add two methods with a default to `trait Clipboard`: `fn takes_pixels(&self) -> bool { false }` and `fn write_pixels(&self, width: u32, height: u32, rgba: &[u8]) -> PlatformResult<()>`, whose default is `Err(PlatformError::Unsupported("clipboard.pixels"))`. The comments say: `write_pixels` replaces the clipboard with a picture, and is for clipboards whose system library wants pixels.
3. In `NativeClipboard` return `true` from `takes_pixels`. `write_pixels` first checks that `rgba.len()` equals `width * height * 4` with checked multiplication and that no side is 0, else returns `PlatformError::Invalid` and leaves the clipboard as it was. Then it calls `set_image` as `write_image` does today. Let `write_image` decode and call `write_pixels`.
4. In `copy_image`, when `p.clipboard.takes_pixels()`, call `write_pixels(image.width(), image.height(), image.data())`; else keep the present way. Both ways keep the message "The picture could not be copied".
5. Add a test in `crates/platform/src/native/desktop/clipboard.rs` for a wrong length and for a side of 0: both are `Invalid`. Put the length check in a function without a display, so the test needs none.

**Expected result:** no PNG is made for "copy image" outside the clipboard library. macOS and the test clipboard answer `false` and work as before.

**Check:**

```bash
xvfb-run -a dbus-run-session -- cargo test --locked --no-fail-fast -p sx-platform -p sx-feature-tasks --features sx-platform/native-tests 2>&1 | grep -E '^test result|FAILED|takes_them|copy_image_puts_a_png'
```

**Pass when:** `copy_image_hands_pixels_to_a_clipboard_that_takes_them ... ok` and `copy_image_puts_a_png_on_the_clipboard_and_pin_runs_its_hook ... ok` appear, and every `test result` line has no more failures than in section 5.

**If it fails:** if the old test fails, the default of `takes_pixels` is not `false`.

**Undo:** `git revert` of the commit of this step

**Evidence:**

The new test on the old step: `left: [] right: [(4, 4, [108, 78, ...` (no pixels arrived). After the change, on Linux with a real X11 clipboard:

```text
test copy_image_hands_pixels_to_a_clipboard_that_takes_them ... ok
test copy_image_puts_a_png_on_the_clipboard_and_pin_runs_its_hook ... ok
test native::desktop::clipboard::tests::pixels_of_a_wrong_size_are_invalid ... ok
test native::linux::tests::the_clipboard_passes_the_contract ... ok
passed 1114 failed 0 ignored 2        (the seven crates; the base commit: passed 1103 failed 2 ignored 2)
```

### S6: Limit the Studio frame cache by bytes

- **Why:** 64 pictures are 127 MiB for a normal preview and up to 2.0 GiB for a cropped 4K recording.
- **Depends on:** none
- **Covers:** R4
- **Files or place:** `features/domain/studio/src/decode.rs`

**Do**

1. Move the cache into a private type `FrameCache { frames: VecDeque<Arc<Frame>>, bytes: usize }` with the methods `get(number, size)` and `keep(frame) -> Arc<Frame>`. `FrameSource::cache` becomes `Mutex<FrameCache>`.
2. Replace `CACHE_FRAMES` with `const CACHE_BYTES: usize = 64 * 1024 * 1024;`. The comment gives the reason: a limit by number let a cropped 4K recording hold 2 GiB.
3. `keep` adds the new picture at the back, then removes pictures from the front while `bytes > CACHE_BYTES` and more than one picture is left. `get` moves the picture to the back, as today.
4. Write these tests in the same file before point 3, and see them fail with the old rule. They need no FFmpeg; use `Frame` values with zeroed pixels:
   - `the_cache_holds_its_byte_limit`: keep 40 pictures of 960x540; 32 are left, and `bytes` is 66,355,200.
   - `a_large_picture_leaves_room_for_few`: keep 5 pictures of 3840x2160; 2 are left.
   - `one_picture_over_the_limit_stays`: keep one picture of 8192x4096 (134,217,728 bytes); 1 is left and `get` finds it.
   - `the_picture_used_last_stays`: keep numbers 0 to 31 at 960x540, `get` number 0, keep number 32; number 0 is still there and number 1 is gone.

**Expected result:** each open video keeps 64 MiB of pictures or less.

**Check:**

```bash
cargo test --locked -p sx-feature-studio 2>&1 | grep -E '^test result|FAILED|byte_limit|room_for_few|limit_stays|used_last'
```

**Pass when:** the 4 new tests are `ok`, and every `test result` line has no more failures than in section 5.

**If it fails:** if only `the_picture_used_last_stays` fails, `get` does not move the picture to the back.

**Undo:** `git revert` of the commit of this step

**Evidence:**

The 4 tests on the old rule: `left: (40, 82944000) right: (32, 66355200)`, `left: (5, 165888000) right: (2, 66355200)`, `left: (2, 136291328) right: (1, 134217728)`, `the oldest picture stayed`. After the change all 4 are `ok`, and 70 seeks in a real video (macOS, `/usr/bin/time -l`):

```text
before  70 seeks at (1920, 1080), pixels-hash 1ffc194bb7d571db   545932080  peak memory footprint
after   70 seeks at (1920, 1080), pixels-hash 1ffc194bb7d571db    79053304  peak memory footprint
before  70 seeks at (960, 540), pixels-hash a055dffce4c07160     144245312  peak memory footprint
after   70 seeks at (960, 540), pixels-hash a055dffce4c07160      79151608  peak memory footprint
```

### S7: Move the pixels out of a full editor render

- **Why:** every full render copies the finished picture once more, also on each pointer move while a spotlight is dragged.
- **Depends on:** none
- **Covers:** R5
- **Files or place:** `features/domain/editor/src/composite.rs`

**Do**

1. In `render_full`, read `let (width, height) = (rendered.width(), rendered.height());` first, then set `pixels: rendered.into_data()` instead of `rendered.data().to_vec()`.
2. Add a comment: the render owns its buffer, so it moves; only the bare picture after a failed render is copied, because the core still holds it.

**Expected result:** same picture, one copy less.

**Check:**

```bash
grep -c 'rendered.data().to_vec()' features/domain/editor/src/composite.rs; cargo test --locked -p sx-feature-editor --test composite 2>&1 | grep -E '^test '
```

**Pass when:** the first line is `0`, all 4 tests of `composite` are `ok`, and the last line says `4 passed; 0 failed`.

**If it fails:** a compile error "borrow of moved value" means width and height are read after `into_data()`.

**Undo:** `git revert` of the commit of this step

**Evidence:**

```text
grep -c: 0
test result: ok. 4 passed; 0 failed                                  (--test composite)
before  round 0: Full allocated 132710 KB, peak +66355 KB, pixels-hash e3578c6c03d0eb6f, picture is 33177 KB
after   round 0: Full allocated 99533 KB, peak +66355 KB, pixels-hash e3578c6c03d0eb6f, picture is 33177 KB
```

One picture less is copied per render; the highest use during the render is the same.

### S8: Let big blocks grow without a copy on Linux

- **Why:** a buffer that grows (a PNG being written, a download) is copied at every doubling. `mremap` moves the pages instead.
- **Depends on:** none
- **Covers:** R6
- **Files or place:** `crates/platform/src/native/memory/large.rs`, `crates/platform/tests/large_alloc.rs`

**Do**

1. Write the test first, in `crates/platform/tests/large_alloc.rs`, for Linux only (`#[cfg(target_os = "linux")]`): `a_mapped_block_grows_without_a_copy`. Take `ONE_AT_A_TIME`. Make a `Vec<u8>` of 64 MiB + 123 bytes filled with 1. Read the minor page faults of the process (field `minflt`, the 10th of `/proc/self/stat`; split the line after the last `)` first, then it is the 8th word). Call `reserve_exact` for the same size again, read the faults again. Assert that the difference is below 1,000 and that the first and the last old byte are still 1. It must fail before point 2 with about 16,386.
2. In `realloc`, after the case "both sides small", add for Linux the case "both sides mapped": call `libc::mremap(ptr.cast(), layout.size(), new_size, libc::MREMAP_MAYMOVE)`. Return null for `libc::MAP_FAILED` (the old block stays valid, as `realloc` must), else the new address. Write a `// SAFETY:` comment. The other systems keep the present way.
3. Extend `realloc_keeps_the_bytes_across_the_threshold` with one more list of targets as a new test `realloc_keeps_the_bytes_of_a_mapped_block`: 2 MiB, then 16 MiB + 123, then 3 MiB.
4. Change the comment "there is no `mremap` here" so that it is true again.

**Expected result:** growing a big block costs no copy on Linux.

**Check:**

```bash
cargo test --locked -p sx-platform --test large_alloc 2>&1 | grep -E '^test '
```

**Pass when:** 5 tests are `ok`, with `a_mapped_block_grows_without_a_copy` and `realloc_keeps_the_bytes_of_a_mapped_block` among them, and `0 failed`.

**If it fails:** a crash means a block that came from `System` was passed to `mremap`; both `is_mapped(layout)` and `is_mapped(new_layout)` must be true.

**Undo:** `git revert` of the commit of this step

**Evidence:**

On Linux, the new test on the old allocator: `growing caused 16385 page faults`, FAILED. After the change:

```text
test a_mapped_block_grows_without_a_copy ... ok
test realloc_keeps_the_bytes_of_a_mapped_block ... ok
```

The other 3 tests of `large_alloc` are `ok` too. On macOS the Linux-only test does not exist: 4 tests, all `ok`.

### S9: Write the new limits into the documents

- **Why:** the next person must know the limits, or the copies come back.
- **Depends on:** S1, S4, S5, S6, S7, S8
- **Covers:** R7
- **Files or place:** `docs/architect.md`, `docs/convention.md`

**Do**

1. In `docs/architect.md` section 16, in the table "Budgets that are not resource gates keep their rows", add the row: `Peak memory of a 100 MiB upload`, the measured value before (from S2), and `≤ 260 MiB (scripts/measure/upload-peak.py)`.
2. In the table "Concern / Answer" of the same section, add the row `Studio seeking` with the answer: decoded pictures are kept up to 64 MiB per video (`CACHE_BYTES`).
3. In `docs/convention.md` section 7, in the paragraph "Global allocator", add one sentence: on Linux a mapped block grows with `mremap`, without a copy.
4. In `docs/convention.md` section 7.0 add rule 5: a request body is shared (`Arc<Vec<u8>>`) from the uploader to the socket; do not copy it with `.to_vec()` or by cloning the bytes.

**Expected result:** both documents describe the code as it is now.

**Check:**

```bash
grep -c 'upload-peak.py\|CACHE_BYTES' docs/architect.md; grep -c 'mremap\|Arc<Vec<u8>>' docs/convention.md
```

**Pass when:** both numbers are `2`.

**If it fails:** two of the texts are on one line, or one is missing; read the four places.

**Undo:** `git revert` of the commit of this step

**Evidence:**

```text
2
2
```

The row "Capture → clipboard" of `docs/architect.md` section 16 also names the way of S5; it said that a PNG is always made.

## 7. Tests

| ID | Type | Covers | Setup | Action | Expected result |
|---|---|---|---|---|---|
| T1 | normal | R1 | `cargo build --locked -p sharex-cli` | `python3 scripts/measure/upload-peak.py target/debug/sharex-cli 100 multipart 260` | ends with `PASS`, exit code 0 |
| T2 | normal | R1 | as T1 | `python3 scripts/measure/upload-peak.py target/debug/sharex-cli 100 binary 260` | ends with `PASS`, exit code 0 |
| T3 | edge | R1, R2 | as T1 | the script of T1 with size `0` (a file of 1 byte), for `multipart` and `binary` | both end with `PASS`; the server got exactly 1 byte for `binary` |
| T4 | normal | R2 | none | `cargo test --locked -p sx-http-codec -p sx-uploaders -p sx-feature-upload` | every `test result` line says `ok`, `0 failed`; the output has `a_streamed_file_fills_to_the_same_bytes ... ok` and `the_body_reaches_the_client_without_a_copy ... ok` |
| T5 | error | R1, R2 | none | `cargo test --locked -p sx-platform --features native-tests net_cancel -- --include-ignored --test-threads=1` | `0 failed`: a cancelled upload still stops and answers `Cancelled` (if `net_cancel_mid_upload_stops_the_body` alone fails, run it 3 more times; the project lists it as unstable, it must pass at least 2 of 3) |
| T6 | normal | R3 | none | `cargo test --locked -p sx-feature-tasks --test image copy_image` | `2 passed; 0 failed` |
| T7 | error | R3 | none | `cargo test --locked -p sx-platform --features native-tests --lib native::desktop::clipboard` (without the feature this file is not compiled and nothing is tested) | `0 failed`; a wrong length and a side of 0 are `Invalid` |
| T8 | normal | R3 | a display: put `xvfb-run -a dbus-run-session --` before the command | `cargo test --locked -p sx-platform --features native-tests clipboard -- --test-threads=1` | `0 failed`: a picture written to the real clipboard is read back |
| T9 | edge | R4 | none | `cargo test --locked -p sx-feature-studio --lib decode` | the 4 tests of S6 are `ok`, `4 passed; 0 failed` |
| T10 | normal | R5 | none | the check of S7 | `0`, then `4 passed; 0 failed` |
| T11 | normal | R6 | none | the check of S8 | `5 passed; 0 failed` |
| T12 | normal | R7 | none | the checks of S1 and S9 | as in S1 and S9 |
| T13 | regression | all | none | `TEST` of section 5 | no failed test that is not in section 5, and at least 10 more passed tests |
| T14 | regression | all | none | `GATES` of section 5, `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` | each gate has the same exit code as in section 5; the last two have exit code 0 |
| T15 | regression | all | `cargo build --release --locked -p sharex-desktop`; nothing else runs on the computer | the command below this table | The app starts, `size`, `start-silent` and `idle-real` are measured, and no gate that is `ok` for a release build of the base commit on the same computer is `FAIL` after the change. (The three size gates fail before the change too: 49.18 MB against 38, PLAN-004.) |
| T16 | normal | R4, R5 | FFmpeg; the base commit and the changed code in two folders, each with the two probes of the log | 70 seeks in a real 1920x1080 video; three full renders of a 3840x2160 picture | Studio: the peak falls by at least 350 MiB (64 pictures of 7.9 MiB are 506 MiB, the limit is 64). Editor: 33,177 KB less allocated per render. The pixels are equal before and after |
| T17 | regression | all | an unlocked screen | `cargo xtask e2e --suite <name>` for the suites that upload, copy a picture, edit and use Studio | no case fails that passes at the base commit |

Command of T15 on macOS: `cargo xtask resource --scenario <name> --bin <binary> --out <folder>` for the three scenarios, then `--check`.

Command of T15 on Linux (about 3 minutes after the build):

```bash
mkdir -p target/linux-tools && for n in footprint physfoot ps lsof top sw_vers sysctl system_profiler lsappinfo inject axclose winlist; do ln -sf "$PWD/docs/review/2026-12-26_1101_app-resource-linux/linux-tools.py" "target/linux-tools/$n"; done
xvfb-run -a -s "-screen 0 1920x1080x24 -noreset" dbus-run-session -- ./scripts/ci/linux-session.sh bash -c 'export PATH=$PWD/target/linux-tools:$PATH RR_TOOLS=$PWD/target/linux-tools; for s in "size" "start-silent --runs 10" "idle-real --runs 1 --window 60"; do cargo xtask resource --scenario $s --bin $PWD/target/release/sharex-desktop --out $PWD/target/resource; done; cargo xtask resource --check --out $PWD/target/resource'
```

## 8. Verification and verdict

**How to verify**

1. Start clean: `git clone` the repository into a new folder, check out the branch with the work, and use that folder's own `target`.
2. Run every test in section 7. Write the real result, not "OK".
3. Compare the changed files with section 2: `git diff --stat cc04f8dd218f655f58569ad88e0c6347d682f5bd HEAD`. Any extra file needs a reason in the Log.
4. Read the changes of the test files in S3. A changed expected value is a FAIL.

**Results**

| Test | Real result | Pass or fail |
|---|---|---|
| T1 | macOS `multipart 100 MiB: peak 205 MiB … PASS` (before: 505). Linux `peak 219 MiB … PASS` (before: 518) | pass |
| T2 | macOS `binary 100 MiB: peak 205 MiB … PASS` (before: 505). Linux `peak 219 MiB … PASS` (before: 519) | pass |
| T3 | `multipart 0 MiB … server got [225], PASS`, `binary 0 MiB … server got [1], PASS` on both systems | pass |
| T4 | macOS `passed 352 failed 0 ignored 0`, both named tests `ok` | pass |
| T5 | Linux `6 passed; 0 failed`. macOS: not reliable, `net_cancel_mid_upload_stops_the_body` and `net_cancel_mid_download_returns_quickly` passed once under load and fail otherwise; at the base commit both fail 4 of 4 | pass on Linux; macOS NOT VERIFIED |
| T6 | both tests `ok` on macOS and Linux | pass |
| T7 | Linux `pixels_of_a_wrong_size_are_invalid ... ok`, `1 passed; 0 failed` | pass |
| T8 | Linux `the_clipboard_passes_the_contract ... ok`, `3 passed; 0 failed`. Also the real release app: 10 captures, `10 of 10 clipboard pictures equal the saved file`; processor time per capture 2.28 s before, 1.93 s after (median, includes the toast, drawn by the processor); peak 78 and 71 MiB | pass |
| T9 | the 4 tests `ok` | pass |
| T10 | `0`; `4 passed; 0 failed` | pass |
| T11 | Linux: 5 tests `ok`; on the old allocator `growing caused 16385 page faults` | pass |
| T12 | path, `found`, `syntax-ok`; `2` and `2` | pass |
| T13 | macOS `passed 1125 failed 0 ignored 2` (+8, all new tests of this plan). Linux `passed 1114 failed 0 ignored 2` (+11: 9 new tests, and the 2 with a time limit) | pass |
| T14 | 9 gates `exit 0`, fmt `0`, clippy `0` (macOS, workspace); clippy of the changed crates on Linux: no warning | pass |
| T15 | No gate goes from `ok` to `FAIL`. Linux, 30 starts of each, in turns: median 199.9 ms before, 199.7 after (the first 10 alone gave 198.2 and 205.5, on both sides of the 200 ms gate); idle memory 17.23 and 17.18 MB. macOS, 20 starts of each: 206.2 and 201.5 ms; idle 24.83 and 24.92 MB; program 37,593,680 and 37,610,192 bytes. Idle processor time 0.00 % everywhere. The macOS computer was in use in most of these runs, and the Linux build had no LTO, so its size is not judged | pass |
| T16 | Studio, 70 seeks at 1920x1080: peak 545,932,080 bytes before, 79,053,304 after. Editor: 132,710 KB allocated per render before, 99,533 after. Equal pixels | pass |
| T17 | macOS, 23 suites: 228 passed, 9 failed, 1 ignored. The 9 (`visual_editor` 8, `custom_uploader` 1) need a display wider than 1080 px and fail with the same messages at the base commit | pass (no new failure) |

**Verdict rules**

- **PASS:** every test for a "must" requirement passes, the regression tests pass, and no unexplained file changed. List any failed "should" test for the human to accept.
- **FAIL:** any of those is not true. Write which test failed and which step to return to.
- **BLOCKED:** a test could not be run. Write why. This is never a PASS.

Windows and macOS are not tested by this plan. Write them in the verdict as NOT VERIFIED, with the command for the owner: `cargo test --locked -p sx-platform -p sx-feature-tasks -p sx-feature-upload`.

After the verdict, set the plan status: PASS is `done`, FAIL is `in_progress`, BLOCKED is `blocked`. For FAIL, also set the step to return to as `failed`, so the implementer starts there.

**Verdict:** PASS on Linux and macOS, with these limits:

- Windows: NOT VERIFIED. Command for the owner: `cargo test --locked -p sx-platform -p sx-feature-tasks -p sx-feature-upload`, and the paste check of A3. The CI of a pull request did not run.
- T5 on macOS: NOT VERIFIED (see the table). The two tests are older than this plan.
- The independent check ran T1 to T5, T9, T13 and T14 on macOS, read the changes of the tests, and broke the code in 9 ways. The implementer ran T6 to T8, T10 to T12, T15 to T17 and all Linux runs.
- 8 of the 9 breaks were found by tests. A copy put back into `Requester::send` (`libs/uploaders/src/request.rs`) is found only by the probe of T2 (`peak 305 MiB`), not by a cargo test.

**Verified by, date:** a separate Sonnet session in a clean clone at 6674cdf9, and claude-cli, 2026-12-27

## 9. Risks and full undo

| Risk | Chance | Damage | How we prevent or notice it |
|---|---|---|---|
| S3 or S4 changes the bytes sent to a host | low | high | T4 compares requests byte for byte with recorded ones; tests may change in type only |
| A caller changes a body after it was shared | low | medium | `Arc<Vec<u8>>` cannot be changed while it is shared; the compiler refuses it |
| Pictures pasted on Windows look different | low | medium | the clipboard library gets the same pixels as before; A3 names the check for the owner |
| Seeking in Studio is slower beyond 32 pictures | medium | low | A4; the limit is one constant |
| `mremap` breaks a block and the app crashes | low | high | both sizes must be mapped; T11 checks the bytes; S8 can be undone alone |
| macOS or Windows does not compile, because only Linux is built here | medium | medium | the CI of the pull request builds all three; do not merge before it is green |

**Undo everything:** `git revert` the commits with `Refs: PLAN-001`, newest first. No data, setting or file format changes, so nothing is left behind.

## 10. Log

| Date and time | Who | Step | What happened | What is next |
|---|---|---|---|---|
| 2026-12-27 03:10 UTC | planner | none | Plan created. Measured in a cloud container (4 cores, no graphics card); no product code changed | Human approval |
| 2026-12-27 | owner | none | Approved: evaluate, refine to this project, implement, test, verify | S1 |
| 2026-12-27 | claude-cli | none | Refinements E1 to E8 (section 0.1). The plan moved to `docs/plan/v9/` | S1 |
| 2026-12-27 | claude-cli | S3 | The check of the plan did not compile the tests behind the feature `native-tests`; they still held `Vec` bodies. Corrected with `.into()` in `crates/platform/src/native/common/net/{tests,tests_clients}.rs` (inside the file list), and the command of S3 now names the feature | S5 |
| 2026-12-27 | claude-cli | S7 | The render allocates one picture less, but its highest memory use is the same (+66 MB before and after): that peak lies inside the render. The gain is the copy | S8 |
| 2026-12-27 | claude-cli | T17 | `apps/desktop/tests/e2e/E2E-REPORT.md` changed: `xtask e2e` writes the results there, a rule of the project | verdict |
| 2026-12-27 | verifier | none | One test (`a_panicking_sink_does_not_unwind_out_of_the_callback`) failed while the screen was locked, at the base commit too; it passes unlocked. Verdict written | Windows and CI |
