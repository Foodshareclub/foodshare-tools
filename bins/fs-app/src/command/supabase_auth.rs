//! The auth-hook half of the `supabase` command: resolve and verify the
//! auth hook configuration ("Hook requires authorization token").

use foodshare_cli::output::Status;
use foodshare_core::error::exit_codes;
use std::path::PathBuf;
use owo_colors::OwoColorize;
use crate::command::supabase::has_supabase_cli;

/// Fix auth hook configuration - resolves "Hook requires authorization token" error
pub(crate) fn run_supabase_auth_fix(
    secret: Option<String>,
    yes: bool,
    check: bool,
    backend_path: &PathBuf,
) -> i32 {
    use std::io::{self, Write};

    println!();
    println!("{}", "═".repeat(60));
    println!("{}", "SUPABASE AUTH HOOK FIX".bold());
    println!("{}", "═".repeat(60));
    println!();
    println!(
        "  {} Resolves: \"Hook requires authorization token\" error",
        "🔧".yellow()
    );
    println!(
        "  {} Caused by: Missing BEFORE_USER_CREATED_HOOK_SECRET",
        "📋".dimmed()
    );
    println!();

    // Check if Supabase CLI is available
    if !has_supabase_cli() {
        Status::error("Supabase CLI not found. Install with: bun add -g supabase");
        return exit_codes::FAILURE;
    }

    // Verify backend path exists
    if !backend_path.exists() {
        Status::error(&format!(
            "Backend path not found: {}",
            backend_path.display()
        ));
        println!();
        println!("  Hint: Make sure you're running from the iOS project directory");
        println!("  Or specify: --backend-path /path/to/foodshare-backend/supabase");
        return exit_codes::FAILURE;
    }

    // Check mode - just verify current configuration
    if check {
        return run_supabase_auth_check(backend_path);
    }

    // Get the secret
    let webhook_secret = if let Some(s) = secret {
        s
    } else {
        println!(
            "{}",
            "Step 1: Get webhook secret from Supabase Dashboard"
                .cyan()
                .bold()
        );
        println!();
        println!("  1. Open: https://studio.foodshare.club/project/default/auth/hooks");
        println!("  2. Find the 'Before User Created' hook");
        println!(
            "  3. Copy the webhook secret (starts with {})",
            "v1,whsec_...".green()
        );
        println!();

        if yes {
            Status::error(
                "Cannot auto-confirm without --secret. Provide the secret or run interactively.",
            );
            return exit_codes::FAILURE;
        }

        print!("  Paste webhook secret: ");
        io::stdout().flush().unwrap();

        let mut input = String::new();
        if io::stdin().read_line(&mut input).is_err() {
            Status::error("Failed to read input");
            return exit_codes::FAILURE;
        }

        input.trim().to_string()
    };

    if webhook_secret.is_empty() {
        Status::error("No secret provided");
        return exit_codes::FAILURE;
    }

    // Validate secret format
    if !webhook_secret.starts_with("v1,whsec_") {
        println!();
        println!("  {} Secret doesn't start with 'v1,whsec_'", "⚠️".yellow());
        println!("  Make sure you copied the full secret from Supabase Dashboard.");

        if !yes {
            print!("  Continue anyway? (y/n): ");
            io::stdout().flush().unwrap();

            let mut confirm = String::new();
            if io::stdin().read_line(&mut confirm).is_err() {
                Status::error("Failed to read confirmation");
                return exit_codes::FAILURE;
            }

            if !confirm.trim().eq_ignore_ascii_case("y") {
                Status::info("Aborted");
                return exit_codes::SUCCESS;
            }
        }
    }

    println!();
    println!(
        "{}",
        "Step 2: Setting secret in Supabase Edge Functions"
            .cyan()
            .bold()
    );
    println!();

    // Run supabase secrets set
    let output = std::process::Command::new("bunx")
        .args([
            "--bun",
            "supabase",
            "secrets",
            "set",
            &format!("BEFORE_USER_CREATED_HOOK_SECRET={}", webhook_secret),
        ])
        .current_dir(backend_path)
        .output();

    match output {
        Ok(result) => {
            if result.status.success() {
                println!("  {} Secret configured successfully", "✓".green());
            } else {
                Status::error("Failed to set secret");
                eprintln!("{}", String::from_utf8_lossy(&result.stderr));
                return exit_codes::FAILURE;
            }
        }
        Err(e) => {
            Status::error(&format!("Failed to run supabase CLI: {}", e));
            return exit_codes::FAILURE;
        }
    }

    println!();
    println!(
        "{}",
        "Step 3: Deploying geolocate-user Edge Function"
            .cyan()
            .bold()
    );
    println!();

    // Deploy the function
    let deploy_output = std::process::Command::new("bunx")
        .args(["--bun", "supabase", "functions", "deploy", "geolocate-user"])
        .current_dir(backend_path)
        .output();

    match deploy_output {
        Ok(result) => {
            if result.status.success() {
                println!("  {} Function deployed successfully", "✓".green());
            } else {
                Status::error("Failed to deploy function");
                eprintln!("{}", String::from_utf8_lossy(&result.stderr));
                return exit_codes::FAILURE;
            }
        }
        Err(e) => {
            Status::error(&format!("Failed to deploy function: {}", e));
            return exit_codes::FAILURE;
        }
    }

    println!();
    println!("{}", "═".repeat(60));
    println!("{}", "FIX COMPLETE!".green().bold());
    println!("{}", "═".repeat(60));
    println!();
    println!("  Next steps:");
    println!("    1. Test Apple Sign In on a physical device");
    println!("    2. Test Email/Password sign up");
    println!("    3. Test Google Sign In");
    println!("    4. If all tests pass, resubmit to App Store");
    println!();
    println!("  Monitor logs:");
    println!(
        "    {} supabase logs geolocate-user --tail",
        "bunx --bun".dimmed()
    );
    println!();

    exit_codes::SUCCESS
}

/// Check current auth hook configuration
pub(crate) fn run_supabase_auth_check(backend_path: &PathBuf) -> i32 {
    println!("{}", "Checking auth hook configuration...".cyan());
    println!();

    // Check if secret is set
    let output = std::process::Command::new("bunx")
        .args(["--bun", "supabase", "secrets", "list"])
        .current_dir(backend_path)
        .output();

    match output {
        Ok(result) => {
            let stdout = String::from_utf8_lossy(&result.stdout);

            if stdout.contains("BEFORE_USER_CREATED_HOOK_SECRET") {
                println!(
                    "  {} BEFORE_USER_CREATED_HOOK_SECRET is configured",
                    "✓".green()
                );
            } else {
                println!(
                    "  {} BEFORE_USER_CREATED_HOOK_SECRET is NOT configured",
                    "✗".red()
                );
                println!();
                println!("  Run {} to fix this", "fs-app supabase auth-fix".cyan());
                return exit_codes::FAILURE;
            }
        }
        Err(e) => {
            Status::error(&format!("Failed to check secrets: {}", e));
            return exit_codes::FAILURE;
        }
    }

    println!();
    Status::success("Auth hook configuration looks good");
    exit_codes::SUCCESS
}
