//! Command-line surface of the TUI.

use clap::{Parser, Subcommand};

use foodshare_orchestrator::DomainKind;

#[derive(Parser)]
#[command(name = "fs-tui", version, about = "FoodShare live build/test TUI")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Watch a daemon that is already running, rather than starting an
    /// orchestrator of its own. Also read from
    /// `FOODSHARE_ORCHESTRATOR_URL`.
    #[arg(long, global = true, env = "FOODSHARE_ORCHESTRATOR_URL")]
    pub daemon: Option<String>,

    /// Where the run history is kept. Defaults to the state directory.
    #[arg(long, global = true)]
    pub state: Option<std::path::PathBuf>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Run full verify (Rust→WASM→Web→Backend→Mobile)
    Verify,
    /// Run Rust workspace tests
    Rust,
    /// Run WASM build
    Wasm,
    /// Run Web checks
    Web,
    /// Run Backend Deno tests
    Backend,
    /// Run Mobile Maestro syntax + Gradle
    Mobile,
}

impl Commands {
    /// The domain the command runs, or `None` for the whole plan.
    pub(crate) const fn domain(self) -> Option<DomainKind> {
        match self {
            Self::Verify => None,
            Self::Rust => Some(DomainKind::Rust),
            Self::Wasm => Some(DomainKind::Wasm),
            Self::Web => Some(DomainKind::Web),
            Self::Backend => Some(DomainKind::Backend),
            Self::Mobile => Some(DomainKind::Mobile),
        }
    }
}
