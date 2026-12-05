//! The [`HealthCheck`] trait and its concrete implementations.

use crate::process::{command_exists, run_command};
use std::path::Path;
use std::time::Instant;

use super::types::CheckResult;

/// Trait for implementing health checks
pub trait HealthCheck: Send + Sync {
    /// Perform the health check and return a result
    fn check(&self) -> CheckResult;
}

/// Check if git is available and working
pub struct GitCheck;

impl HealthCheck for GitCheck {
    fn check(&self) -> CheckResult {
        let start = Instant::now();

        if !command_exists("git") {
            return CheckResult::unhealthy("git", "Git is not installed")
                .with_duration(start.elapsed());
        }

        match run_command("git", &["--version"]) {
            Ok(output) if output.success => {
                let version = output.stdout.trim().to_string();
                CheckResult::healthy("git")
                    .with_detail("version", version)
                    .with_duration(start.elapsed())
            }
            Ok(output) => {
                CheckResult::unhealthy("git", output.stderr).with_duration(start.elapsed())
            }
            Err(e) => CheckResult::unhealthy("git", e.to_string()).with_duration(start.elapsed()),
        }
    }
}

/// Check if a command is available
pub struct CommandCheck {
    command: String,
    version_arg: Option<String>,
    required: bool,
}

impl CommandCheck {
    /// Create a required command check
    pub fn new(command: impl Into<String>, version_arg: Option<&str>) -> Self {
        Self {
            command: command.into(),
            version_arg: version_arg.map(String::from),
            required: true,
        }
    }

    /// Create an optional command check (degraded if missing, not unhealthy)
    pub fn optional(command: impl Into<String>, version_arg: Option<&str>) -> Self {
        Self {
            command: command.into(),
            version_arg: version_arg.map(String::from),
            required: false,
        }
    }
}

impl HealthCheck for CommandCheck {
    fn check(&self) -> CheckResult {
        let start = Instant::now();

        if !command_exists(&self.command) {
            let result = if self.required {
                CheckResult::unhealthy(&self.command, format!("{} is not installed", self.command))
            } else {
                CheckResult::degraded(
                    &self.command,
                    format!("{} is not installed (optional)", self.command),
                )
            };
            return result.with_duration(start.elapsed());
        }

        if let Some(ref arg) = self.version_arg {
            match run_command(&self.command, &[arg]) {
                Ok(output) if output.success => {
                    let version = output
                        .stdout
                        .lines()
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    CheckResult::healthy(&self.command)
                        .with_detail("version", version)
                        .with_duration(start.elapsed())
                }
                _ => CheckResult::healthy(&self.command).with_duration(start.elapsed()),
            }
        } else {
            CheckResult::healthy(&self.command).with_duration(start.elapsed())
        }
    }
}

/// Check if an environment variable is set
pub struct EnvVarCheck {
    var_name: String,
    required: bool,
}

impl EnvVarCheck {
    /// Create a required environment variable check
    pub fn new(var_name: impl Into<String>) -> Self {
        Self {
            var_name: var_name.into(),
            required: true,
        }
    }

    /// Create an optional environment variable check
    pub fn optional(var_name: impl Into<String>) -> Self {
        Self {
            var_name: var_name.into(),
            required: false,
        }
    }
}

impl HealthCheck for EnvVarCheck {
    fn check(&self) -> CheckResult {
        match std::env::var(&self.var_name) {
            Ok(value) => CheckResult::healthy(&self.var_name).with_detail(
                "value",
                if value.len() > 50 {
                    format!("{}...", &value[..50])
                } else {
                    value
                },
            ),
            Err(_) => {
                if self.required {
                    CheckResult::unhealthy(&self.var_name, format!("{} is not set", self.var_name))
                } else {
                    CheckResult::degraded(
                        &self.var_name,
                        format!("{} is not set (optional)", self.var_name),
                    )
                }
            }
        }
    }
}

/// Check available disk space
pub struct DiskSpaceCheck {
    path: String,
    min_bytes: u64,
}

impl DiskSpaceCheck {
    /// Create a disk space check for a path with minimum required bytes
    pub fn new(path: impl Into<String>, min_bytes: u64) -> Self {
        Self {
            path: path.into(),
            min_bytes,
        }
    }
}

impl HealthCheck for DiskSpaceCheck {
    fn check(&self) -> CheckResult {
        // Use df command to check disk space
        match run_command("df", &["-k", &self.path]) {
            Ok(output) if output.success => {
                // Parse df output to get available space
                let lines: Vec<&str> = output.stdout.lines().collect();
                if lines.len() >= 2 {
                    let parts: Vec<&str> = lines[1].split_whitespace().collect();
                    if parts.len() >= 4 {
                        if let Ok(available_kb) = parts[3].parse::<u64>() {
                            let available_bytes = available_kb * 1024;
                            if available_bytes >= self.min_bytes {
                                return CheckResult::healthy("disk_space")
                                    .with_detail(
                                        "available_mb",
                                        (available_bytes / 1024 / 1024).to_string(),
                                    )
                                    .with_detail("path", &self.path);
                            }
                            return CheckResult::degraded(
                                "disk_space",
                                format!(
                                    "Low disk space: {} MB available",
                                    available_bytes / 1024 / 1024
                                ),
                            )
                            .with_detail(
                                "available_mb",
                                (available_bytes / 1024 / 1024).to_string(),
                            )
                            .with_detail(
                                "required_mb",
                                (self.min_bytes / 1024 / 1024).to_string(),
                            );
                        }
                    }
                }
                CheckResult::healthy("disk_space")
            }
            _ => CheckResult::healthy("disk_space"), // Can't check, assume OK
        }
    }
}

/// Check if a path exists and is accessible
pub struct PathCheck {
    path: String,
    check_writable: bool,
}

impl PathCheck {
    /// Create a check for a readable path
    pub fn readable(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            check_writable: false,
        }
    }

    /// Create a check for a writable path
    pub fn writable(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            check_writable: true,
        }
    }
}

impl HealthCheck for PathCheck {
    fn check(&self) -> CheckResult {
        let path = Path::new(&self.path);

        if !path.exists() {
            return CheckResult::unhealthy(&self.path, "Path does not exist");
        }

        if self.check_writable {
            // Try to check write permission
            let metadata = match std::fs::metadata(path) {
                Ok(m) => m,
                Err(e) => return CheckResult::unhealthy(&self.path, e.to_string()),
            };

            if metadata.permissions().readonly() {
                return CheckResult::unhealthy(&self.path, "Path is read-only");
            }
        }

        CheckResult::healthy(&self.path)
            .with_detail("exists", "true")
            .with_detail("writable", self.check_writable.to_string())
    }
}
