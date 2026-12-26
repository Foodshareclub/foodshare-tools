//! The command-line surface of `fs-app`: the top-level parser and the
//! subcommand definitions. Action enums live next to their handlers (see
//! `command/`); the one exception is `ProtectAction`, kept here so the
//! `protect` handler stays under the 400-line limit.

use clap::{Parser, Subcommand};
use std::path::PathBuf;

use crate::command::deps::DepsAction;
use crate::command::project::ProjectAction;
use crate::command::supabase::SupabaseAction;
use crate::command::swift::SwiftCoreAction;

#[derive(Parser)]
#[command(name = "fs-app")]
#[command(about = "Git hooks and development tools for Foodshare iOS")]
#[command(version)]
pub struct Cli {
    /// Config file path
    #[arg(short, long, global = true)]
    pub config: Option<PathBuf>,

    /// Increase output verbosity
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    pub verbose: u8,

    /// Suppress non-error output
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// Disable colored output
    #[arg(long, global = true)]
    pub no_color: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Format Swift code with enterprise-grade safety features
    Format {
        /// Files to format
        #[arg(trailing_var_arg = true)]
        files: Vec<PathBuf>,
        /// Check only, don't modify (legacy flag, use --preview)
        #[arg(long)]
        check: bool,
        /// Format only staged files
        #[arg(long)]
        staged: bool,
        /// Preview mode: show what would change without modifying files
        #[arg(long)]
        preview: bool,
        /// Language: ios, android, both
        #[arg(long, default_value = "ios")]
        lang: String,
        /// Create a stash backup before formatting (default: true)
        #[arg(long, default_value = "true")]
        backup: bool,
        /// Disable backup (equivalent to --backup=false)
        #[arg(long)]
        no_backup: bool,
        /// Show detailed diff of changes
        #[arg(long, default_value = "true")]
        show_diff: bool,
        /// Enable audit logging
        #[arg(long, default_value = "true")]
        audit: bool,
        /// Create a snapshot before formatting (Code Protection System, default: true)
        #[arg(long, default_value = "true")]
        snapshot: bool,
        /// Disable snapshot creation
        #[arg(long)]
        no_snapshot: bool,
    },

    /// Lint Swift code
    Lint {
        /// Files to lint
        #[arg(trailing_var_arg = true)]
        files: Vec<PathBuf>,
        /// Language: ios, android, both
        #[arg(long, default_value = "ios")]
        lang: String,
        /// Enable strict mode (defaults to the configuration)
        #[arg(long)]
        strict: Option<bool>,
        /// Auto-fix violations
        #[arg(long)]
        fix: bool,
    },

    /// Count the TODOs, the FIXMEs and the force unwraps
    Analyze {
        /// The paths to analyze (defaults to the configuration)
        #[arg(long)]
        paths: Vec<String>,
    },

    /// Validate commit message
    #[command(name = "commit-msg")]
    CommitMsg {
        /// Path to commit message file
        file: PathBuf,
    },

    /// Scan for secrets
    Secrets {
        /// Check all files
        #[arg(long)]
        all: bool,
    },

    /// Check migrations status
    Migrations {
        /// Migrations directory (defaults to the configuration)
        #[arg(long)]
        dir: Option<PathBuf>,
    },

    /// Build project
    Build {
        /// Build configuration
        #[arg(long, default_value = "debug")]
        configuration: String,
        /// Target platform: ios, android
        #[arg(long, default_value = "ios")]
        platform: String,
        /// Build bundle (AAB) instead of APK (Android only)
        #[arg(long)]
        bundle: bool,
        /// Clean before building
        #[arg(long)]
        clean: bool,
    },

    /// Run tests
    Test {
        /// Target platform: ios, android
        #[arg(long, default_value = "ios")]
        platform: String,
        /// Enable coverage
        #[arg(long)]
        coverage: bool,
    },

    /// Build, install, and run the app on simulator
    Run {
        /// Clean before building
        #[arg(long)]
        clean: bool,
        /// Stream app logs after launch
        #[arg(long)]
        logs: bool,
        /// Use release configuration
        #[arg(long)]
        release: bool,
        /// Device name or UDID
        #[arg(long)]
        device: Option<String>,
    },

    /// List simulators
    Simulator {
        /// Action: list, boot, shutdown
        action: String,
        /// Device name or UDID
        #[arg(long)]
        device: Option<String>,
    },

    /// Diagnose environment
    Doctor {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },

    /// Xcode project management
    Project {
        #[command(subcommand)]
        action: ProjectAction,
    },

    /// Verify setup
    Verify,

    /// Pre-push checks - validates build, lint, and tests before push
    #[command(name = "pre-push")]
    PrePush {
        /// Fail fast on first error (defaults to the configuration)
        #[arg(long)]
        fail_fast: Option<bool>,
        /// Use release build for validation (defaults to the configuration)
        #[arg(long)]
        release: Option<bool>,
        /// Quick mode: skip optional checks (tests)
        #[arg(long)]
        quick: bool,
        /// Skip specific checks (comma-separated: lint,build,test)
        #[arg(long, value_delimiter = ',')]
        skip: Vec<String>,
        /// Show detailed output for pre-push checks
        #[arg(long)]
        detailed: bool,
    },

    /// Manage Swift package dependencies
    Deps {
        #[command(subcommand)]
        action: DepsAction,
    },

    /// Code protection system - snapshots, recovery, and safety guards
    Protect {
        #[command(subcommand)]
        action: ProtectAction,
    },

    /// Manage Android emulators
    Emulator {
        /// Action: list, boot, shutdown
        action: String,
        /// AVD name
        #[arg(long)]
        name: Option<String>,
    },

    /// Build Swift for Android
    #[command(name = "swift-build")]
    SwiftBuild {
        /// Target: arm64, `x86_64`, all
        #[arg(long, default_value = "arm64")]
        target: String,
        /// Configuration: debug, release
        #[arg(long, default_value = "debug")]
        configuration: String,
    },

    /// Generate Swift-Java bindings
    #[command(name = "swift-java")]
    SwiftJava {
        /// Action: generate, verify
        action: String,
    },

    /// Build `FoodshareCore` Swift library for Android
    #[command(name = "swift-core")]
    SwiftCore {
        #[command(subcommand)]
        action: SwiftCoreAction,
    },

    /// Supabase backend operations
    Supabase {
        #[command(subcommand)]
        action: SupabaseAction,
    },
}

#[derive(Subcommand)]
pub enum ProtectAction {
    /// List all code snapshots
    List {
        /// Maximum number of snapshots to show
        #[arg(long, default_value = "20")]
        limit: usize,
    },

    /// Create a manual snapshot of current state
    Snapshot {
        /// Description of why this snapshot was created
        #[arg(long, default_value = "Manual snapshot")]
        description: String,
        /// Specific files to snapshot (default: all modified)
        #[arg(trailing_var_arg = true)]
        files: Vec<PathBuf>,
    },

    /// Restore files from a snapshot
    Restore {
        /// Restore from the latest snapshot
        #[arg(long)]
        latest: bool,
        /// Snapshot ID to restore from
        #[arg(long)]
        snapshot: Option<String>,
        /// Specific files to restore (default: all files in snapshot)
        #[arg(long)]
        file: Option<PathBuf>,
        /// Preview what would be restored without making changes
        #[arg(long)]
        dry_run: bool,
    },

    /// Show what would be committed (Commit Guard)
    #[command(name = "commit-guard")]
    CommitGuard,

    /// Show what would be pushed (Push Guard)
    #[command(name = "push-guard")]
    PushGuard {
        /// Remote name (default: origin)
        #[arg(long, default_value = "origin")]
        remote: String,
        /// Branch name (default: current branch)
        #[arg(long)]
        branch: Option<String>,
    },

    /// Verify build after changes (Build Verification)
    #[command(name = "verify-build")]
    VerifyBuild {
        /// Quick syntax check only
        #[arg(long)]
        quick: bool,
    },

    /// Show operation history
    History {
        /// Number of recent operations to show
        #[arg(long, default_value = "20")]
        limit: usize,
    },

    /// Show protection status and configuration
    Status,
}
