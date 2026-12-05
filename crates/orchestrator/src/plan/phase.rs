//! The [`Phase`] struct: a named group of parallel steps.

use serde::Serialize;

use crate::domain::{DomainKind, Step};

/// One phase of a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Phase {
    /// What the phase is called.
    pub label: String,
    /// The groups of steps. Steps in a group run in parallel.
    pub groups: Vec<Vec<Step>>,
}

impl Phase {
    /// The domains the phase touches, in the order they appear.
    #[must_use]
    pub fn domains(&self) -> Vec<DomainKind> {
        let mut domains = Vec::new();
        for step in self.groups.iter().flatten() {
            if !domains.contains(&step.domain) {
                domains.push(step.domain);
            }
        }
        domains
    }
}
