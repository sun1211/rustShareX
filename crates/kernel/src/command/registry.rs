//! Command registry with duplicate detection (invariant I12) and metadata search.

use super::erased::Typed;
use super::{Command, CommandError, CommandMeta, Ctx, ErasedCommand, ReadView};
use crate::contributions::Contributions;
use crate::events::EventBus;
use crate::store::StoreError;
use std::collections::BTreeMap;
use std::sync::Arc;
use sx_contracts::contrib::job_handler::JobHandler;
use sx_contracts::jobs::JobKind;

/// A feature could not install its contributions.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum InstallError {
    /// Two commands share an id.
    #[error("duplicate command id `{id}` (features `{first}` and `{second}`)")]
    DuplicateCommand {
        /// The id.
        id: String,
        /// Feature that registered it first.
        first: String,
        /// Feature that tried again.
        second: String,
    },
    /// Two contributions of one type share a key.
    #[error("duplicate {kind} contribution `{key}` (features `{first}` and `{second}`)")]
    DuplicateContribution {
        /// The contribution type name.
        kind: &'static str,
        /// The key.
        key: String,
        /// Feature that registered it first.
        first: String,
        /// Feature that tried again.
        second: String,
    },
    /// Two commands share a default shortcut.
    #[error("duplicate shortcut `{shortcut}` (commands `{first}` and `{second}`)")]
    DuplicateShortcut {
        /// The shortcut.
        shortcut: String,
        /// Command that has it.
        first: String,
        /// Command that wanted it.
        second: String,
    },
    /// Two features handle the same job.
    #[error("duplicate handler for job `{job}` (commands `{first}` and `{second}`)")]
    DuplicateJobHandler {
        /// The job name.
        job: String,
        /// First handler's command.
        first: String,
        /// Second handler's command.
        second: String,
    },
    /// A slice could not be registered.
    #[error("slice registration failed: {0}")]
    Slice(StoreError),
    /// A job handler names a command nobody registered.
    #[error("job `{job}` handler names unknown command `{command}`")]
    UnknownHandlerCommand {
        /// The job name.
        job: String,
        /// The missing command id.
        command: String,
    },
}

/// What a listing shows about one command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandInfo {
    /// Command id.
    pub id: &'static str,
    /// Owning feature id.
    pub feature: &'static str,
    /// Metadata.
    pub meta: CommandMeta,
}

struct Entry {
    command: Arc<dyn ErasedCommand>,
    feature: &'static str,
}

/// All installed commands, shortcuts and job handlers.
#[derive(Default)]
pub struct Registry {
    commands: BTreeMap<&'static str, Entry>,
    shortcuts: BTreeMap<&'static str, &'static str>,
    job_handlers: BTreeMap<usize, (JobKind, &'static str)>,
    events: EventBus,
    contributions: Contributions,
}

impl Registry {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// The subscriptions features registered, in install order.
    pub(crate) fn events_mut(&mut self) -> &mut EventBus {
        &mut self.events
    }

    /// Hands the event bus to the dispatcher.
    pub(crate) fn take_events(&mut self) -> EventBus {
        std::mem::take(&mut self.events)
    }

    /// The contributions features registered at install.
    pub fn contributions(&self) -> &Contributions {
        &self.contributions
    }

    /// Registration side of the contributions (install only).
    pub(crate) fn contributions_mut(&mut self) -> &mut Contributions {
        &mut self.contributions
    }

    /// Registers `C` on behalf of `feature`.
    pub fn register<C: Command>(&mut self, feature: &'static str) -> Result<(), InstallError> {
        // Same id twice is a build-time failure.
        if let Some(existing) = self.commands.get(C::ID) {
            return Err(InstallError::DuplicateCommand {
                id: C::ID.to_owned(),
                first: existing.feature.to_owned(),
                second: feature.to_owned(),
            });
        }
        // Shortcuts must be unique too; check before inserting anything so a failure leaves no trace.
        if let Some(shortcut) = C::metadata().default_shortcut
            && let Some(first) = self.shortcuts.get(shortcut)
        {
            // Name both commands so the clash can be fixed at its source.
            return Err(InstallError::DuplicateShortcut {
                shortcut: shortcut.to_owned(),
                first: (*first).to_owned(),
                second: C::ID.to_owned(),
            });
        }
        // Record the shortcut owner, then the command itself.
        if let Some(shortcut) = C::metadata().default_shortcut {
            self.shortcuts.insert(shortcut, C::ID);
        }
        self.commands.insert(
            C::ID,
            Entry {
                command: Arc::new(Typed::<C>::new()),
                feature,
            },
        );
        Ok(())
    }

    /// Binds a job to its handler command (one handler per job).
    pub fn register_job_handler(&mut self, handler: JobHandler) -> Result<(), InstallError> {
        let key = handler.job as usize;
        // A second handler for the same job is a build-time failure.
        if let Some((_, first)) = self.job_handlers.get(&key) {
            return Err(InstallError::DuplicateJobHandler {
                job: handler.job.row().name.to_owned(),
                first: (*first).to_owned(),
                second: handler.command.to_owned(),
            });
        }
        self.job_handlers.insert(key, (handler.job, handler.command));
        Ok(())
    }

    /// Checks that every job handler names a registered command (call after all features installed).
    pub fn validate_handlers(&self) -> Result<(), InstallError> {
        // Walk every handler and make sure its command exists.
        for (job, command) in self.job_handlers.values() {
            // A handler that points at no command would fail only at dispatch time; fail the build instead.
            if !self.commands.contains_key(command) {
                return Err(InstallError::UnknownHandlerCommand {
                    job: job.row().name.to_owned(),
                    command: (*command).to_owned(),
                });
            }
        }
        Ok(())
    }

    /// The command with `id`.
    pub fn get(&self, id: &str) -> Option<&Arc<dyn ErasedCommand>> {
        self.commands.get(id).map(|e| &e.command)
    }

    /// The feature that registered command `id`.
    pub fn feature_of(&self, id: &str) -> Option<&'static str> {
        self.commands.get(id).map(|e| e.feature)
    }

    /// The command that handles `job`.
    pub fn handler_for(&self, job: JobKind) -> Option<&'static str> {
        self.job_handlers.get(&(job as usize)).map(|(_, c)| *c)
    }

    /// Number of commands.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// True when nothing is registered.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Commands whose id or label key contains `filter` (case-insensitive), in id order.
    pub fn commands(&self, filter: Option<&str>) -> Vec<CommandInfo> {
        let needle = filter.map(str::to_lowercase);
        self.commands
            .iter()
            .map(|(id, e)| CommandInfo {
                id,
                feature: e.feature,
                meta: e.command.meta(),
            })
            .filter(|info| {
                // No filter keeps everything; otherwise match the id or the label key.
                needle.as_deref().is_none_or(|n| {
                    info.id.to_lowercase().contains(n) || info.meta.label_key.to_lowercase().contains(n)
                })
            })
            .collect()
    }

    /// Runs a command by id with JSON params (no policy or transaction: R1-05 wraps this).
    pub fn run_raw(
        &self,
        id: &str,
        ctx: &mut Ctx,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, CommandError> {
        // An unknown id is the caller's error.
        let Some(command) = self.get(id) else {
            return Err(CommandError::Unknown(id.to_owned()));
        };
        command.run(ctx, params)
    }

    /// Checks the precondition of a command by id.
    pub fn enabled(&self, id: &str, view: &ReadView, params: &serde_json::Value) -> Result<(), CommandError> {
        // An unknown id is the caller's error.
        let Some(command) = self.get(id) else {
            return Err(CommandError::Unknown(id.to_owned()));
        };
        command.enabled(view, params).map_err(CommandError::Disabled)
    }
}
