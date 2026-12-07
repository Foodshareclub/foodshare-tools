//! The `supabase` command: secrets, deploy and logs. The auth-hook
//! half of the command lives in `supabase_auth` and is dispatched from here.

use crate::command::supabase_auth::run_supabase_auth_fix;
use clap::Subcommand;
use foodshare_cli::output::Status;
use foodshare_core::error::exit_codes;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum SupabaseAction {
    /// Fix auth hook configuration (resolves "Hook requires authorization token" error)
    #[command(name = "auth-fix")]
    AuthFix {
        /// Webhook secret from Supabase Dashboard (starts with v1,whsec_)
        #[arg(long)]
        secret: Option<String>,
        /// Skip confirmation prompts
        #[arg(long)]
        yes: bool,
        /// Only verify current configuration without making changes
        #[arg(long)]
        check: bool,
        /// Backend directory path
        #[arg(long, default_value = "../foodshare-backend/supabase")]
        backend_path: PathBuf,
    },

    /// Check Supabase secrets status
    #[command(name = "secrets")]
    Secrets {
        /// List all configured secrets
        #[arg(long)]
        list: bool,
        /// Backend directory path
        #[arg(long, default_value = "../foodshare-backend/supabase")]
        backend_path: PathBuf,
    },

    /// Deploy Edge Functions
    #[command(name = "deploy")]
    Deploy {
        /// Function name (deploys all if not specified)
        function: Option<String>,
        /// Backend directory path
        #[arg(long, default_value = "../foodshare-backend/supabase")]
        backend_path: PathBuf,
    },

    /// View Edge Function logs
    #[command(name = "logs")]
    Logs {
        /// Function name
        function: String,
        /// Follow logs in real-time
        #[arg(long)]
        tail: bool,
        /// Number of log entries to show
        #[arg(long, default_value = "20")]
        limit: usize,
        /// Backend directory path
        #[arg(long, default_value = "../foodshare-backend/supabase")]
        backend_path: PathBuf,
    },
}

// =============================================================================
// Supabase Operations
// =============================================================================

pub(crate) fn run_supabase(action: SupabaseAction) -> i32 {
    match action {
        SupabaseAction::AuthFix {
            secret,
            yes,
            check,
            backend_path,
        } => run_supabase_auth_fix(secret, yes, check, &backend_path),
        SupabaseAction::Secrets { list, backend_path } => run_supabase_secrets(list, &backend_path),
        SupabaseAction::Deploy {
            function,
            backend_path,
        } => run_supabase_deploy(function.as_deref(), &backend_path),
        SupabaseAction::Logs {
            function,
            tail,
            limit,
            backend_path,
        } => run_supabase_logs(&function, tail, limit, &backend_path),
    }
}

pub(crate) fn run_supabase_secrets(list: bool, backend_path: &PathBuf) -> i32 {
    if !has_supabase_cli() {
        Status::error("Supabase CLI not found");
        return exit_codes::FAILURE;
    }

    if !backend_path.exists() {
        Status::error(&format!(
            "Backend path not found: {}",
            backend_path.display()
        ));
        return exit_codes::FAILURE;
    }

    if list {
        Status::info("Listing Supabase secrets...");
        let output = std::process::Command::new("bunx")
            .args(["--bun", "supabase", "secrets", "list"])
            .current_dir(backend_path)
            .status();

        match output {
            Ok(status) if status.success() => exit_codes::SUCCESS,
            Ok(_) => exit_codes::FAILURE,
            Err(e) => {
                Status::error(&format!("Failed to list secrets: {}", e));
                exit_codes::FAILURE
            }
        }
    } else {
        Status::info("Use --list to view configured secrets");
        exit_codes::SUCCESS
    }
}

pub(crate) fn run_supabase_deploy(function: Option<&str>, backend_path: &PathBuf) -> i32 {
    if !has_supabase_cli() {
        Status::error("Supabase CLI not found");
        return exit_codes::FAILURE;
    }

    if !backend_path.exists() {
        Status::error(&format!(
            "Backend path not found: {}",
            backend_path.display()
        ));
        return exit_codes::FAILURE;
    }

    let mut args = vec!["--bun", "supabase", "functions", "deploy"];
    if let Some(name) = function {
        args.push(name);
        Status::info(&format!("Deploying function: {}", name));
    } else {
        Status::info("Deploying all functions...");
    }

    let output = std::process::Command::new("bunx")
        .args(&args)
        .current_dir(backend_path)
        .status();

    match output {
        Ok(status) if status.success() => {
            Status::success("Deployment complete");
            exit_codes::SUCCESS
        }
        Ok(_) => {
            Status::error("Deployment failed");
            exit_codes::FAILURE
        }
        Err(e) => {
            Status::error(&format!("Failed to deploy: {}", e));
            exit_codes::FAILURE
        }
    }
}

pub(crate) fn run_supabase_logs(
    function: &str,
    tail: bool,
    limit: usize,
    backend_path: &PathBuf,
) -> i32 {
    if !has_supabase_cli() {
        Status::error("Supabase CLI not found");
        return exit_codes::FAILURE;
    }

    if !backend_path.exists() {
        Status::error(&format!(
            "Backend path not found: {}",
            backend_path.display()
        ));
        return exit_codes::FAILURE;
    }

    let mut args = vec!["--bun", "supabase", "functions", "logs", function];

    if tail {
        args.push("--tail");
    } else {
        args.push("--limit");
        // Need to convert limit to string and keep it alive
    }

    Status::info(&format!("Fetching logs for: {}", function));

    let limit_str = limit.to_string();
    if !tail {
        args.push(&limit_str);
    }

    let output = std::process::Command::new("bunx")
        .args(&args)
        .current_dir(backend_path)
        .status();

    match output {
        Ok(status) if status.success() => exit_codes::SUCCESS,
        Ok(_) => exit_codes::FAILURE,
        Err(e) => {
            Status::error(&format!("Failed to fetch logs: {}", e));
            exit_codes::FAILURE
        }
    }
}

pub(crate) fn has_supabase_cli() -> bool {
    std::process::Command::new("bunx")
        .args(["--bun", "supabase", "--version"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}
