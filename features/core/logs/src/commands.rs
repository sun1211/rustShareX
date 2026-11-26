//! The commands of the logs feature (architect §7.1).

use crate::format::{Chunk, LogContext, LogLevel, format_log_line, plan_writes};
use crate::state::{FileSink, LogsEnv, LogsState, MAX_CAPACITY};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use sx_kernel::effects::Effect;
use sx_kernel::redact::redact;
use sx_kernel::{Command, CommandError, CommandMeta, CommandRequest, Ctx, InstallError, Installer};
use sx_platform::fs::FileSystem;

/// `logs.write` params.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WriteParams {
    /// Severity.
    pub level: LogLevel,
    /// The message; redacted before anything keeps it.
    pub message: String,
    /// Allow-listed context keys; others are dropped.
    #[serde(default)]
    pub context: LogContext,
    /// Milliseconds since the epoch (commands have no clock; the caller stamps the line).
    #[serde(default)]
    pub time_ms: i64,
}

/// Answer of `logs.write`.
#[derive(Serialize)]
pub struct WriteOutput {
    /// The line was kept (false while logging is disabled).
    pub recorded: bool,
}

/// Records one line: redact, format, keep the last `capacity`, queue for the file.
pub struct Write;

impl Command for Write {
    const ID: &'static str = "logs.write";
    type Params = WriteParams;
    type Output = WriteOutput;

    fn metadata() -> CommandMeta {
        // Any feature logs from its reactions too.
        CommandMeta {
            reaction_safe: true,
            ..CommandMeta::new("cmd.logs.write")
        }
    }

    fn run(ctx: &mut Ctx, p: WriteParams) -> Result<WriteOutput, CommandError> {
        // Logging switched off by setting or policy: nothing is kept anywhere.
        if ctx.read::<LogsState>()?.disabled {
            return Ok(WriteOutput { recorded: false });
        }
        // Messages are redacted here so no sink can forget to.
        let message = redact(&p.message);
        let line = format_log_line(p.level, &message, &p.context, p.time_ms);
        let entry = json!({ "level": p.level, "message": message, "context": p.context, "time": p.time_ms });
        let mut first_pending = false;
        ctx.write::<LogsState, _>(|s| {
            s.lines.push(line);
            // The window shows the recent history only.
            if s.lines.len() > s.capacity {
                let extra = s.lines.len() - s.capacity;
                s.lines.drain(..extra);
            }
            s.count = s.lines.len();
            s.revision += 1;
            // With the file sink on, the entry waits for the next flush.
            if s.file.enabled {
                first_pending = s.pending.is_empty();
                s.pending.push(format!("{entry}\n"));
            }
        })?;
        // One flush per batch: later lines join the batch the first one started.
        if first_pending {
            ctx.enqueue(CommandRequest {
                id: "logs.flush".into(),
                params: json!(null),
            });
        }
        Ok(WriteOutput { recorded: true })
    }
}

/// `path.N` for a rotated file.
fn numbered(path: &Path, n: u32) -> PathBuf {
    let mut name: OsString = path.as_os_str().to_owned();
    name.push(format!(".{n}"));
    PathBuf::from(name)
}

/// Rotates the live file: drop the oldest, shift every older file up by one, the live file becomes `.1`.
fn rotate(fs: &dyn FileSystem, file: &FileSink) {
    // Failures are dropped: logging never fails into the app.
    let _ = fs.delete(&numbered(&file.path, file.keep));
    // Each older rotated file moves up by one, the newest last.
    for i in (1..file.keep).rev() {
        let from = numbered(&file.path, i);
        // Only existing files move.
        if fs.stat(&from).is_ok() {
            let _ = fs.rename(&from, &numbered(&file.path, i + 1));
        }
    }
    let _ = fs.rename(&file.path, &numbered(&file.path, 1));
}

/// Writes one batch: the live file's size is read once, then counted; rotation happens between lines.
fn write_batch(fs: &dyn FileSystem, file: &FileSink, lines: &[String]) {
    // A file that is not there is empty.
    let size = fs.stat(&file.path).map_or(0, |s| s.size);
    // Each planned chunk is appended, rotating first where the plan says so.
    for Chunk { rotate_first, text } in plan_writes(size, file.max_bytes, lines) {
        // The live file was full before this chunk.
        if rotate_first {
            rotate(fs, file);
        }
        // A failed append drops the rest of the batch, like the `$TS` sink.
        if fs.append(&file.path, text.as_bytes()).is_err() {
            return;
        }
    }
}

/// Writes the queued entries to the file as a background effect.
pub struct Flush;

impl Command for Flush {
    const ID: &'static str = "logs.flush";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.logs.flush")
    }

    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        let state = ctx.read::<LogsState>()?;
        // Nothing queued or the sink was switched off meanwhile: nothing to do.
        if state.pending.is_empty() || !state.file.enabled {
            return Ok(());
        }
        let file = state.file.clone();
        let lines = state.pending.clone();
        // The file system handle the effect writes through.
        let fs = ctx.read::<LogsEnv>()?.0.clone();
        // The batch counts as written once the effect owns it.
        ctx.write::<LogsState, _>(|s| {
            s.written += lines.len() as u64;
            s.pending.clear();
        })?;
        ctx.effect(Effect {
            name: "logs.write_file",
            run: Box::new(move |_env| {
                write_batch(fs.as_ref(), &file, &lines);
                None
            }),
            failure: None,
        });
        Ok(())
    }
}

/// `logs.configure` params.
#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConfigureParams {
    /// Lines kept in memory (1–10 000).
    #[serde(default)]
    pub capacity: Option<usize>,
    /// Nothing is recorded (`DisableLogging`).
    #[serde(default)]
    pub disabled: bool,
    /// Write lines to the file too.
    #[serde(default)]
    pub file_enabled: bool,
    /// The live file.
    #[serde(default)]
    pub file_path: Option<String>,
    /// Rotate at this size.
    #[serde(default)]
    pub max_bytes: Option<u64>,
    /// Rotated files kept (at least one).
    #[serde(default)]
    pub keep: Option<u32>,
}

/// Applies the log settings.
pub struct Configure;

impl Command for Configure {
    const ID: &'static str = "logs.configure";
    type Params = ConfigureParams;
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.logs.configure")
    }

    fn run(ctx: &mut Ctx, p: ConfigureParams) -> Result<(), CommandError> {
        // A file sink needs a file.
        let path = p.file_path.filter(|f| !f.is_empty());
        // Enabling the sink without a path is refused.
        if p.file_enabled && path.is_none() {
            // Nothing changes.
            return Err(CommandError::InvalidParams(
                "filePath is required for the file sink".to_owned(),
            ));
        }
        ctx.write::<LogsState, _>(|s| {
            // A new capacity shrinks the kept lines at once.
            if let Some(c) = p.capacity {
                s.capacity = c.clamp(1, MAX_CAPACITY);
                // Drop the oldest lines beyond the new capacity.
                if s.lines.len() > s.capacity {
                    let extra = s.lines.len() - s.capacity;
                    s.lines.drain(..extra);
                }
                s.count = s.lines.len();
            }
            s.disabled = p.disabled;
            s.file.enabled = p.file_enabled;
            // The path only changes when one is given.
            if let Some(path) = path {
                s.file.path = PathBuf::from(path);
            }
            // The rotation size only changes when one is given.
            if let Some(m) = p.max_bytes {
                s.file.max_bytes = m;
            }
            // At least one file is kept.
            if let Some(k) = p.keep {
                s.file.keep = k.max(1);
            }
            s.file_enabled = s.file.enabled;
            // Switching the sink off drops what was waiting for it.
            if !s.file.enabled {
                s.pending.clear();
            }
            s.revision += 1;
        })?;
        Ok(())
    }
}

/// Empties the debug window's buffer (the file stays).
pub struct Clear;

impl Command for Clear {
    const ID: &'static str = "logs.clear";
    type Params = ();
    type Output = ();

    fn metadata() -> CommandMeta {
        CommandMeta::new("cmd.logs.clear")
    }

    fn run(ctx: &mut Ctx, _p: ()) -> Result<(), CommandError> {
        // Empty the window; the file is not touched.
        ctx.write::<LogsState, _>(|s| {
            s.lines.clear();
            s.count = 0;
            s.revision += 1;
        })?;
        Ok(())
    }
}

/// Registers every command.
pub fn install(ins: &mut Installer) -> Result<(), InstallError> {
    // Writing, flushing, configuring and clearing.
    ins.command::<Write>()?;
    ins.command::<Flush>()?;
    ins.command::<Configure>()?;
    ins.command::<Clear>()?;
    Ok(())
}
