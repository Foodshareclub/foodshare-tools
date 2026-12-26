//! The pre-push check runner and summary printer.

use super::pre_push_checks::{CheckOutcome, check_build, check_lint, check_tests};
use super::pre_push_types::{PrePushCheckResult, PrePushConfig};
use foodshare_core::error::exit_codes;
use owo_colors::OwoColorize;
use std::time::{Duration, Instant};

#[allow(clippy::too_many_lines)]
/// Run pre-push validation checks
#[must_use]
pub fn run_pre_push_checks(config: &PrePushConfig) -> Vec<PrePushCheckResult> {
    let mut results = Vec::new();

    println!();
    println!("{}", "Pre-push Validation".bold());
    println!("{}", "═".repeat(50));
    println!();

    // A deadline for a check that does not exist protects nothing. The
    // repository is told, because a deadline it believes in is worse than
    // no deadline at all.
    let unknown = config.unknown_timeouts();
    if !unknown.is_empty() {
        println!(
            "  {} deadline(s) for checks that do not exist: {}",
            "⚠".yellow(),
            unknown.join(", ")
        );
        println!();
    }

    #[allow(clippy::items_after_statements)]
    // Define checks as a struct-based approach for type safety
    struct CheckDef {
        name: &'static str,
        description: &'static str,
        required: bool,
    }

    let checks = vec![
        CheckDef {
            name: "lint",
            description: "Swift lint check",
            required: true,
        },
        CheckDef {
            name: "build",
            description: "Build validation",
            required: true,
        },
        CheckDef {
            name: "test",
            description: "Unit tests",
            required: false,
        },
    ];

    for check in checks {
        // Skip if in skip list
        if config.skip_checks.iter().any(|s| s == check.name) {
            results.push(PrePushCheckResult {
                name: check.name.to_string(),
                success: true,
                duration: Duration::ZERO,
                output: None,
                skipped: true,
                required: check.required,
            });
            println!(
                "  {} {} {}",
                "⊘".dimmed(),
                check.name.dimmed(),
                "(skipped)".dimmed()
            );
            continue;
        }

        // Skip non-required in quick mode
        if config.quick_mode && !check.required {
            results.push(PrePushCheckResult {
                name: check.name.to_string(),
                success: true,
                duration: Duration::ZERO,
                output: None,
                skipped: true,
                required: check.required,
            });
            println!(
                "  {} {} {}",
                "⊘".dimmed(),
                check.name.dimmed(),
                "(quick mode)".dimmed()
            );
            continue;
        }

        // Run the check
        print!("  {} {}...", "●".blue(), check.description);
        std::io::Write::flush(&mut std::io::stdout()).ok();

        let start = Instant::now();
        let check_result = match check.name {
            "lint" => check_lint(config),
            "build" => check_build(config),
            "test" => check_tests(config),
            _ => Ok(CheckOutcome::Passed),
        };
        let duration = start.elapsed();

        match check_result {
            // The check could not run. A check that did not run is not a
            // check that passed, and the difference is the difference
            // between "there was nothing to find" and "we could not look".
            Ok(CheckOutcome::Skipped(reason)) => {
                results.push(PrePushCheckResult {
                    name: check.name.to_string(),
                    success: true,
                    duration,
                    output: Some(reason.clone()),
                    skipped: true,
                    required: check.required,
                });
                print!("\r");
                println!(
                    "  {} {} {}",
                    "⊘".dimmed(),
                    check.description.dimmed(),
                    format!("({reason})").dimmed()
                );
            }
            Ok(CheckOutcome::Passed) => {
                results.push(PrePushCheckResult {
                    name: check.name.to_string(),
                    success: true,
                    duration,
                    output: None,
                    skipped: false,
                    required: check.required,
                });
                print!("\r");
                println!(
                    "  {} {} {}",
                    "✓".green(),
                    check.description,
                    format!("({:.1}s)", duration.as_secs_f32()).dimmed()
                );
            }
            Err(output) => {
                results.push(PrePushCheckResult {
                    name: check.name.to_string(),
                    success: false,
                    duration,
                    output: Some(output.clone()),
                    skipped: false,
                    required: check.required,
                });
                print!("\r");
                if check.required {
                    println!(
                        "  {} {} {}",
                        "✗".red(),
                        check.description.red(),
                        format!("({:.1}s)", duration.as_secs_f32()).dimmed()
                    );

                    // Show first few lines of error
                    for line in output.lines().take(5) {
                        println!("    {}", line.dimmed());
                    }

                    if config.fail_fast {
                        break;
                    }
                } else {
                    println!(
                        "  {} {} {} {}",
                        "⚠".yellow(),
                        check.description.yellow(),
                        format!("({:.1}s)", duration.as_secs_f32()).dimmed(),
                        "(non-blocking)".dimmed()
                    );

                    for line in output.lines().take(3) {
                        println!("    {}", line.dimmed());
                    }
                }
            }
        }
    }

    results
}

/// Print pre-push summary
#[must_use]
pub fn print_pre_push_summary(results: &[PrePushCheckResult]) -> i32 {
    println!();
    println!("{}", "─".repeat(50));

    let passed = results.iter().filter(|r| r.success && !r.skipped).count();
    let failed_required = results.iter().filter(|r| !r.success && r.required).count();
    let warned = results.iter().filter(|r| !r.success && !r.required).count();
    let skipped = results.iter().filter(|r| r.skipped).count();
    let total_time: Duration = results.iter().map(|r| r.duration).sum();

    if failed_required == 0 {
        if warned > 0 {
            println!(
                "{} Checks passed with {} warning(s) ({} passed, {} skipped) in {:.1}s",
                "✓".green().bold(),
                warned,
                passed,
                skipped,
                total_time.as_secs_f32()
            );
        } else {
            println!(
                "{} All checks passed ({} passed, {} skipped) in {:.1}s",
                "✓".green().bold(),
                passed,
                skipped,
                total_time.as_secs_f32()
            );
        }
        println!();
        exit_codes::SUCCESS
    } else {
        println!(
            "{} {} check(s) failed ({} passed, {} warned, {} skipped)",
            "✗".red().bold(),
            failed_required,
            passed,
            warned,
            skipped
        );
        println!();

        // Show recovery hint
        println!(
            "  {} To push anyway: {}",
            "ℹ".blue(),
            "git push --no-verify".yellow()
        );
        println!();

        exit_codes::FAILURE
    }
}
