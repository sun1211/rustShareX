//! `KernelBuilder`: installs features in declared order after validating their dependencies (architect §7.9).

use crate::command::{InstallError, Registry};
use crate::feature::{Feature, FeatureKind, Installer};
use crate::store::Store;
use std::collections::{BTreeMap, BTreeSet};

/// A start-up failure: the app does not run with an inconsistent feature set.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum BuildError {
    /// Two features share an id.
    #[error("duplicate feature id `{0}`")]
    DuplicateFeature(String),
    /// A required feature is not in the list.
    #[error("feature `{feature}` requires `{requires}`, which is not installed")]
    MissingDependency {
        /// The requiring feature.
        feature: String,
        /// The missing id.
        requires: String,
    },
    /// A feature requires a domain feature (only core features may be required).
    #[error("feature `{feature}` requires `{requires}`, which is not a core feature")]
    RequiresDomain {
        /// The requiring feature.
        feature: String,
        /// The domain feature.
        requires: String,
    },
    /// Requirements form a loop.
    #[error("dependency cycle: {}", .0.join(" -> "))]
    Cycle(Vec<String>),
    /// A requirement is declared after the feature that needs it.
    #[error("feature `{feature}` is declared before its requirement `{requires}`")]
    RequiresLater {
        /// The requiring feature.
        feature: String,
        /// The requirement declared too late.
        requires: String,
    },
    /// A core feature is declared after a domain feature.
    #[error("core feature `{core}` is declared after domain feature `{domain}`")]
    CoreAfterDomain {
        /// The late core feature.
        core: String,
        /// The earlier domain feature.
        domain: String,
    },
    /// A feature failed to install.
    #[error("feature `{feature}`: {source}")]
    Install {
        /// The feature.
        feature: String,
        /// Why.
        source: InstallError,
    },
}

/// The result of a successful build.
pub struct Kernel {
    /// Everything the features registered.
    pub registry: Registry,
    /// The slices the features registered, at version 0.
    pub store: Store,
    /// Feature ids in install order.
    pub order: Vec<&'static str>,
}

/// Collects features in catalog order, then validates and installs them.
#[derive(Default)]
pub struct KernelBuilder {
    features: Vec<Box<dyn Feature>>,
}

impl KernelBuilder {
    /// An empty builder.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a feature; declaration order is install order.
    #[must_use]
    #[allow(clippy::should_implement_trait)] // builder verb from the architecture skeleton, not arithmetic
    pub fn add(mut self, feature: impl Feature) -> Self {
        self.features.push(Box::new(feature));
        self
    }

    /// Validates the set and installs every feature.
    pub fn build(self) -> Result<Kernel, BuildError> {
        self.validate()?;
        let mut registry = Registry::new();
        let mut store = Store::new();
        // Install in declared order; the first failure aborts the whole build.
        for feature in &self.features {
            let mut installer = Installer::new(feature.id(), &mut registry, &mut store);
            feature
                .install(&mut installer)
                .map_err(|source| BuildError::Install {
                    feature: feature.id().to_owned(),
                    source,
                })?;
        }
        // Handlers may name commands of later features, so check them once everything is in.
        registry
            .validate_handlers()
            .map_err(|source| BuildError::Install {
                feature: "(job handlers)".to_owned(),
                source,
            })?;
        Ok(Kernel {
            registry,
            store,
            order: self.features.iter().map(|f| f.id()).collect(),
        })
    }

    fn validate(&self) -> Result<(), BuildError> {
        let mut position: BTreeMap<&str, usize> = BTreeMap::new();
        // Ids must be unique; remember where each one sits.
        for (index, feature) in self.features.iter().enumerate() {
            // insert returns the old slot when the id was already taken.
            if position.insert(feature.id(), index).is_some() {
                return Err(BuildError::DuplicateFeature(feature.id().to_owned()));
            }
        }
        // Every requirement must exist and be a core feature.
        for feature in &self.features {
            for required in feature.requires() {
                // A requirement with no matching feature is a build error.
                let Some(&at) = position.get(required) else {
                    return Err(BuildError::MissingDependency {
                        feature: feature.id().to_owned(),
                        requires: (*required).to_owned(),
                    });
                };
                // Only core features may be required by others.
                if self.features[at].kind() != FeatureKind::Core {
                    // The requiring feature and the offending requirement go into the error.
                    return Err(BuildError::RequiresDomain {
                        feature: feature.id().to_owned(),
                        requires: (*required).to_owned(),
                    });
                }
            }
        }
        self.check_cycles(&position)?;
        // Requirements must be declared before their users.
        for (index, feature) in self.features.iter().enumerate() {
            for required in feature.requires() {
                // A requirement positioned after its user would install too late.
                if position.get(required).is_some_and(|&at| at > index) {
                    return Err(BuildError::RequiresLater {
                        feature: feature.id().to_owned(),
                        requires: (*required).to_owned(),
                    });
                }
            }
        }
        // Core features install before every domain feature.
        let mut first_domain: Option<&str> = None;
        // Walk in declared order so the first domain feature is remembered.
        for feature in &self.features {
            // Pair the feature kind with whether a domain feature was already seen.
            match (feature.kind(), first_domain) {
                (FeatureKind::Domain, None) => first_domain = Some(feature.id()),
                (FeatureKind::Core, Some(domain)) => {
                    // A core feature after a domain feature breaks the core-first rule.
                    return Err(BuildError::CoreAfterDomain {
                        core: feature.id().to_owned(),
                        domain: domain.to_owned(),
                    });
                }
                (FeatureKind::Core, None) | (FeatureKind::Domain, Some(_)) => {}
            }
        }
        Ok(())
    }

    /// Depth-first search for a requirement loop.
    fn check_cycles(&self, position: &BTreeMap<&str, usize>) -> Result<(), BuildError> {
        let mut done: BTreeSet<usize> = BTreeSet::new();
        // Start a walk from every feature not yet proven loop-free.
        for start in 0..self.features.len() {
            let mut path: Vec<usize> = Vec::new();
            self.visit(start, position, &mut path, &mut done)?;
        }
        Ok(())
    }

    fn visit(
        &self,
        at: usize,
        position: &BTreeMap<&str, usize>,
        path: &mut Vec<usize>,
        done: &mut BTreeSet<usize>,
    ) -> Result<(), BuildError> {
        // Already proven loop-free.
        if done.contains(&at) {
            return Ok(());
        }
        // Seeing a feature that is still on the path means a loop; report it from its first occurrence.
        if let Some(first) = path.iter().position(|&p| p == at) {
            let mut ids: Vec<String> = path[first..]
                .iter()
                .map(|&i| self.features[i].id().to_owned())
                .collect();
            ids.push(self.features[at].id().to_owned());
            // The loop is the path from the first occurrence of this feature to here.
            return Err(BuildError::Cycle(ids));
        }
        path.push(at);
        // Follow each requirement that exists (missing ones were rejected before).
        for required in self.features[at].requires() {
            // Missing requirements were rejected earlier, so only existing ones are followed.
            if let Some(&next) = position.get(required) {
                self.visit(next, position, path, done)?;
            }
        }
        path.pop();
        done.insert(at);
        Ok(())
    }
}
