//! The plan's configuration surface: the options, the TOML-backed
//! [`PlanConfig`] and the data types it describes.

use serde::{Deserialize, Serialize};

use crate::domain::DomainKind;

/// The configuration file that may change the plan.
pub const CONFIG_FILE: &str = ".foodshare-verify.toml";

/// Options that change the shape of the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    /// Skip the WASM build, on the assumption the artefacts are cached.
    pub quick: bool,
    /// Run the web and backend domains one after another instead of
    /// together.
    pub sequential: bool,
    /// How many extra attempts a failing step gets.
    ///
    /// `None` keeps the default. A caller that names a number gets that
    /// number: a flag that is parsed and then dropped is a flag that
    /// does nothing.
    pub max_retries: Option<u32>,
}

/// The plan, as a configuration file may change it.
///
/// A file changes two things: which domains run, and what a domain runs.
/// Everything else keeps the built-in shape, so a file with one line in
/// it does not have to restate the whole plan.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PlanConfig {
    /// The domains to leave out.
    #[serde(default)]
    pub skip: Vec<String>,
    /// The domains whose steps the file replaces.
    #[serde(default)]
    pub domain: Vec<DomainConfig>,
    /// The stages of the full verification, when the file gives them.
    ///
    /// The built-in stages — the toolchain policy check and the disk
    /// healing — come first and are not replaced; these are the stages
    /// after them.
    #[serde(default, rename = "verify")]
    pub verify: Vec<StepConfig>,
    /// The built-in verification stages to leave out: `node-guard` and
    /// `disk`.
    #[serde(default, rename = "verify_skip")]
    pub verify_skip: Vec<String>,
}

/// A domain whose steps a configuration file replaces.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DomainConfig {
    /// The domain, by its name.
    pub name: String,
    /// The steps that replace the domain's built-in ones. They run in
    /// order.
    #[serde(default, rename = "step")]
    pub steps: Vec<StepConfig>,
}

/// A step, as a configuration file describes it.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct StepConfig {
    /// What the step is called.
    pub label: String,
    /// The program to run.
    pub program: String,
    /// The arguments to pass.
    #[serde(default)]
    pub args: Vec<String>,
    /// The directory to run in, relative to the workspace root.
    pub cwd: String,
    /// Extra environment variables, as `KEY=VALUE`.
    #[serde(default)]
    pub env: Vec<String>,
}

impl PlanConfig {
    /// Read the configuration file, if there is one.
    ///
    /// A file that is not there is not an error: the built-in plan is
    /// the plan.
    ///
    /// # Errors
    ///
    /// Returns an error when the plan, step or history operation fails.
    pub fn load(root: &std::path::Path) -> crate::Result<Self> {
        Self::load_from(&root.join(CONFIG_FILE))
    }

    /// Read a configuration file.
    ///
    /// # Errors
    ///
    /// Returns an error when the plan, step or history operation fails.
    pub fn load_from(path: &std::path::Path) -> crate::Result<Self> {
        if !path.is_file() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(path).map_err(|e| {
            foodshare_core::error::Error::config(format!(
                "Failed to read the plan configuration {}: {e}",
                path.display()
            ))
        })?;
        toml::from_str(&content).map_err(|e| {
            foodshare_core::error::Error::config(format!(
                "Failed to parse the plan configuration {}: {e}",
                path.display()
            ))
        })
    }

    /// The domains the file leaves out.
    #[must_use]
    pub fn skipped(&self) -> Vec<DomainKind> {
        self.skip
            .iter()
            .filter_map(|name| DomainKind::from_name(name))
            .collect()
    }

    /// The steps the file gives a domain, if it gives it any.
    #[must_use]
    pub fn steps_for(&self, kind: DomainKind) -> Option<&[StepConfig]> {
        self.domain
            .iter()
            .find(|d| d.name == kind.name())
            .map(|d| d.steps.as_slice())
    }
}
