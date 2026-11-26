//! The `Feature` trait and the `Installer` a feature registers through (architect §7.0, §7.9).

use crate::command::{Command, InstallError, Registry};
use crate::store::{Slice, Store};
use sx_contracts::contrib::job_handler::JobHandler;

/// Core features install first; domain features may require core ones (architect §14.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureKind {
    /// Settings, notifications, recovery, logs and the like.
    Core,
    /// Capture, upload, editor and the rest.
    Domain,
}

/// A unit of behaviour: owns slices, commands, job handlers and subscriptions.
pub trait Feature: Send + Sync + 'static {
    /// Stable id such as `capture`.
    fn id(&self) -> &'static str;
    /// Core or domain.
    fn kind(&self) -> FeatureKind;
    /// Ids of the core features this one needs, installed before it.
    fn requires(&self) -> &'static [&'static str];
    /// Registers commands and contributions.
    fn install(&self, ins: &mut Installer) -> Result<(), InstallError>;
}

/// What a feature registers through while it installs.
pub struct Installer<'a> {
    feature: &'static str,
    registry: &'a mut Registry,
    store: &'a mut Store,
}

impl<'a> Installer<'a> {
    /// An installer for `feature` writing into `registry` and `store`.
    pub fn new(feature: &'static str, registry: &'a mut Registry, store: &'a mut Store) -> Self {
        Self {
            feature,
            registry,
            store,
        }
    }

    /// The feature being installed.
    pub fn feature(&self) -> &'static str {
        self.feature
    }

    /// Registers command `C`.
    pub fn command<C: Command>(&mut self) -> Result<(), InstallError> {
        self.registry.register::<C>(self.feature)
    }

    /// Registers a job handler.
    pub fn job_handler(&mut self, handler: JobHandler) -> Result<(), InstallError> {
        self.registry.register_job_handler(handler)
    }

    /// Registers a slice this feature owns; `shared` lets every feature read it.
    pub fn slice<T: Slice>(&mut self, shared: bool, initial: T) -> Result<(), InstallError> {
        self.store
            .register(self.feature, shared, initial)
            .map_err(InstallError::Slice)
    }
}
