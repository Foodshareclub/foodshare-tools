//! The loader: TOML I/O, the raw (de)serialization schema, and the
//! `Config` <-> `Raw` mapping. This is the only I/O-touching part of
//! the config module.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::schema::{Config, DEFAULT_FEED_CATEGORY, ProjConfig, RepoConfig, Status};

/// Failure loading the config file.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("config not found at {0}; copy ghsync.example.toml there and fill in the token")]
    /// The target does not exist.
    NotFound(PathBuf),
    #[error("config parse error: {0}")]
    /// The file could not be parsed.
    Parse(String),
    #[error("no token configured; set `token` or `token_command` in the config")]
    /// No GitHub token was configured.
    NoToken,
    #[error("token_command failed: {0}")]
    /// The token command failed to produce a token.
    TokenCommand(String),
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Raw {
    #[serde(skip_serializing_if = "Option::is_none")]
    board: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    org: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    api: Option<String>,
    repos: Vec<RawRepo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    default_assignee: Option<String>,
    profiles: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    allowed_intake_authors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    project: Option<RawProj>,
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    token_command: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state_path: Option<PathBuf>,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct RawRepo {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    default_milestone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    feed_category: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    discussions_enabled: bool,
    #[serde(skip_serializing_if = "is_false")]
    discussion_labels_enabled: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct RawProj {
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    project_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    assignee_field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    phase_field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_options: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    phase_options: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    assignee_options: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status_option_ids: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    phase_option_ids: Option<BTreeMap<String, String>>,
}

impl From<&Config> for Raw {
    fn from(c: &Config) -> Self {
        Self {
            board: Some(c.board.clone()),
            org: Some(c.org.clone()),
            api: Some(c.api.clone()),
            repos: c
                .repos
                .iter()
                .map(|r| RawRepo {
                    name: Some(r.name.clone()),
                    default_milestone: Some(r.default_milestone.clone()),
                    feed_category: Some(r.feed_category.clone()),
                    discussions_enabled: r.discussions_enabled,
                    discussion_labels_enabled: r.discussion_labels_enabled,
                })
                .collect(),
            default_assignee: Some(c.default_assignee.clone()),
            profiles: c.profiles.clone(),
            allowed_intake_authors: c.allowed_intake_authors.clone(),
            project: c.project.as_ref().map(|p| RawProj {
                number: Some(p.number),
                project_id: Some(p.project_id.clone()),
                status_field: Some(p.status_field.clone()),
                assignee_field: Some(p.assignee_field.clone()),
                phase_field: Some(p.phase_field.clone()),
                status_options: Some(
                    p.status_options
                        .iter()
                        .map(|(k, v)| (k.clone(), v.as_str().to_string()))
                        .collect(),
                ),
                phase_options: Some(p.phase_options.clone()),
                assignee_options: Some(p.assignee_options.clone()),
                status_option_ids: Some(p.status_option_ids.clone()),
                phase_option_ids: Some(p.phase_option_ids.clone()),
            }),
            token: c.token.clone(),
            token_command: c.token_command.clone(),
            state_path: Some(c.state_path.clone()),
        }
    }
}

impl Config {
    /// The token to authenticate with: the stdout of `token_command` when
    /// configured (run now, so it is fresh), else the static `token`.
    /// Neither the token nor the command's stderr is included in errors.
    ///
    /// # Errors
    ///
    /// Returns an error when a GitHub request fails or the response cannot be decoded.
    pub fn resolve_token(&self) -> Result<String, ConfigError> {
        let Some((program, args)) = self.token_command.split_first() else {
            return self
                .token
                .clone()
                .filter(|t| !t.is_empty())
                .ok_or(ConfigError::NoToken);
        };
        let out = std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .map_err(|e| ConfigError::TokenCommand(format!("cannot run `{program}`: {e}")))?;
        if !out.status.success() {
            return Err(ConfigError::TokenCommand(format!(
                "`{program}` exited with {}",
                out.status
            )));
        }
        let tok = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if tok.is_empty() {
            return Err(ConfigError::TokenCommand(format!(
                "`{program}` printed no token"
            )));
        }
        Ok(tok)
    }

    /// Load the TOML config at `path`; missing keys fall back to the
    /// defaults above.
    ///
    /// # Errors
    ///
    /// Returns an error when a GitHub request fails or the response cannot be decoded.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text =
            std::fs::read_to_string(path).map_err(|_| ConfigError::NotFound(path.to_path_buf()))?;
        let raw: Raw = toml::from_str(&text).map_err(|e| ConfigError::Parse(e.to_string()))?;
        Self::from_raw(raw)
    }

    /// Write the config back to `path`, preserving every key (including
    /// the token). The file carries a PAT: write a fresh temp file
    /// (random name, `0600` on unix) and rename it into place, so the
    /// config never exists on disk with a loose mode or a predictable
    /// temp name.
    ///
    /// # Errors
    ///
    /// Returns an error when a GitHub request fails or the response cannot be decoded.
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        let text = toml::to_string_pretty(&Raw::from(self))
            .map_err(|e| ConfigError::Parse(e.to_string()))?;
        let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
        let mut tmp = match dir {
            Some(dir) => {
                std::fs::create_dir_all(dir).map_err(|e| ConfigError::Parse(e.to_string()))?;
                tempfile::NamedTempFile::new_in(dir)
            }
            None => tempfile::NamedTempFile::new(),
        }
        .map_err(|e| ConfigError::Parse(e.to_string()))?;
        std::io::Write::write_all(&mut tmp, text.as_bytes())
            .map_err(|e| ConfigError::Parse(e.to_string()))?;
        tmp.as_file()
            .sync_all()
            .map_err(|e| ConfigError::Parse(e.to_string()))?;
        tmp.persist(path)
            .map_err(|e| ConfigError::Parse(e.error.to_string()))?;
        Ok(())
    }

    fn from_raw(raw: Raw) -> Result<Self, ConfigError> {
        let d = Self::default();
        let project = match raw.project {
            Some(p) => {
                let dp = d.project.as_ref().expect("default project");
                let status_options = match p.status_options {
                    Some(options) => {
                        let mut map = BTreeMap::new();
                        for (label, status) in options {
                            let status = Status::from_kanban(&status).ok_or_else(|| {
                                ConfigError::Parse(format!(
                                    "unknown kanban status `{status}` for project option `{label}`"
                                ))
                            })?;
                            map.insert(label, status);
                        }
                        map
                    }
                    None => dp.status_options.clone(),
                };
                Some(ProjConfig {
                    number: p.number.unwrap_or(dp.number),
                    project_id: p.project_id.unwrap_or(dp.project_id.clone()),
                    status_field: p.status_field.unwrap_or(dp.status_field.clone()),
                    assignee_field: p.assignee_field.unwrap_or(dp.assignee_field.clone()),
                    phase_field: p.phase_field.unwrap_or(dp.phase_field.clone()),
                    status_options,
                    phase_options: p.phase_options.unwrap_or_else(|| dp.phase_options.clone()),
                    assignee_options: p
                        .assignee_options
                        .unwrap_or_else(|| dp.assignee_options.clone()),
                    status_option_ids: p.status_option_ids.unwrap_or_default(),
                    phase_option_ids: p.phase_option_ids.unwrap_or_default(),
                })
            }
            None => d.project.clone(),
        };
        Ok(Self {
            board: raw.board.unwrap_or(d.board),
            org: raw.org.unwrap_or(d.org),
            api: raw.api.unwrap_or(d.api),
            repos: if raw.repos.is_empty() {
                d.repos
            } else {
                raw.repos
                    .into_iter()
                    .map(|r| {
                        Ok(RepoConfig {
                            name: r.name.ok_or_else(|| {
                                ConfigError::Parse("every repo entry needs a `name`".into())
                            })?,
                            default_milestone: r.default_milestone.unwrap_or_default(),
                            feed_category: r
                                .feed_category
                                .unwrap_or_else(|| DEFAULT_FEED_CATEGORY.into()),
                            discussions_enabled: r.discussions_enabled,
                            discussion_labels_enabled: r.discussion_labels_enabled,
                        })
                    })
                    .collect::<Result<Vec<RepoConfig>, ConfigError>>()?
            },
            default_assignee: raw.default_assignee.unwrap_or(d.default_assignee),
            profiles: if raw.profiles.is_empty() {
                d.profiles
            } else {
                raw.profiles
            },
            // Empty (or absent) means "deny all" — never the default.
            allowed_intake_authors: raw.allowed_intake_authors,
            project,
            token: raw.token,
            token_command: raw.token_command,
            state_path: raw
                .state_path
                .map(|p| crate::cli::expand_tilde(&p))
                .unwrap_or(d.state_path),
        })
    }
}
