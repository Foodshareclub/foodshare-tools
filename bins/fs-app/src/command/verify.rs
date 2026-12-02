//! The `verify` and `pre-push` commands: setup verification and the
//! pre-push check battery.

use foodshare_cli::output::Status;
use foodshare_core::error::exit_codes;
use foodshare_core::config::Config;

pub(crate) fn run_verify() -> i32 {
    Status::info("Verifying setup...");

    // Check lefthook
    if foodshare_core::process::command_exists("lefthook") {
        Status::success("lefthook: installed");
    } else {
        Status::error("lefthook: not found");
        return exit_codes::FAILURE;
    }

    // Check git hooks
    let hooks_dir = std::path::Path::new(".git/hooks");
    if hooks_dir.exists() {
        Status::success("Git hooks directory exists");
    } else {
        Status::warning("Git hooks directory not found");
    }

    Status::success("Setup verified");
    exit_codes::SUCCESS
}

pub(crate) fn run_pre_push(
    fail_fast: Option<bool>,
    release: Option<bool>,
    quick: bool,
    skip: Vec<String>,
    detailed: bool,
    config: &Config,
) -> i32 {
    use fs_app::hooks::{PrePushConfig, print_pre_push_summary, run_pre_push_checks};

    // Check for quick mode environment variable
    let quick_mode = quick || std::env::var("FOODSHARE_QUICK_MODE").is_ok();

    // The flag wins over the configuration, and the configuration over the
    // default. A repository that writes `timeout = 1800` means it.
    let settings = &config.schema.pre_push;
    let fail_fast = fail_fast.unwrap_or(settings.fail_fast);
    let release = release.unwrap_or_else(|| {
        settings
            .configuration
            .as_deref()
            .is_some_and(|configuration| configuration.eq_ignore_ascii_case("release"))
    });

    let pre_push = PrePushConfig {
        fail_fast,
        release,
        quick_mode,
        skip_checks: skip,
        timeout: settings.timeout.map(std::time::Duration::from_secs),
        timeouts: settings
            .timeouts
            .iter()
            .map(|(name, seconds)| (name.clone(), std::time::Duration::from_secs(*seconds)))
            .collect(),
        scheme: config.schema.general.scheme.clone(),
        destination: config.schema.general.destination.clone(),
        lint_paths: config.schema.lint.paths.clone(),
        lint_strict: config.schema.lint.strict,
    };

    if detailed {
        println!("Pre-push configuration:");
        println!("  fail_fast: {}", pre_push.fail_fast);
        println!("  release: {}", pre_push.release);
        println!("  quick_mode: {}", pre_push.quick_mode);
        println!("  skip_checks: {:?}", pre_push.skip_checks);
        println!("  timeout: {:?}", pre_push.timeout);
        println!("  timeouts: {:?}", pre_push.timeouts);
        println!();
    }

    let results = run_pre_push_checks(&pre_push);
    print_pre_push_summary(&results)
}
