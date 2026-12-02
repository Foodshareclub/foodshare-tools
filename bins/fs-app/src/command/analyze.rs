//! The `analyze` command: count TODOs, FIXMEs and force unwraps, and fail
//! on the thresholds the configuration names.

use foodshare_cli::output::Status;
use foodshare_core::error::exit_codes;
use foodshare_core::config::Config;
use crate::command::shared::{paths_or_default};

/// Count the markers, and check them against the thresholds.
///
/// The thresholds are limits. A limit that only prints a warning is a
/// limit that gets ignored, so the command fails when one is passed.
pub(crate) fn run_analyze(paths: &[String], config: &Config) -> i32 {
    use fs_app::analyze;

    let settings = &config.schema.analyze;
    let paths = if paths.is_empty() {
        paths_or_default(&settings.paths, ".")
    } else {
        paths.to_vec()
    };

    let mut totals = analyze::Analysis::default();

    for path in &paths {
        let found = analyze::analyze(std::path::Path::new(path));
        totals.files_scanned += found.files_scanned;
        totals.lines_scanned += found.lines_scanned;
        totals.todos += found.todos;
        totals.fixmes += found.fixmes;
        totals.force_unwraps += found.force_unwraps;
    }

    println!("Analysis");
    println!("  files:   {}", totals.files_scanned);
    println!("  lines:   {}", totals.lines_scanned);
    println!("  TODOs:   {}", totals.todos);
    println!("  FIXMEs:  {}", totals.fixmes);
    println!("  unwraps: {}", totals.force_unwraps);
    println!();

    let mut over = Vec::new();
    if totals.todos > settings.threshold_todos {
        over.push(format!(
            "{} TODO(s) over the limit of {}",
            totals.todos, settings.threshold_todos
        ));
    }
    if totals.fixmes > settings.threshold_fixmes {
        over.push(format!(
            "{} FIXME(s) over the limit of {}",
            totals.fixmes, settings.threshold_fixmes
        ));
    }
    if totals.force_unwraps > settings.threshold_force {
        over.push(format!(
            "{} force unwrap(s) over the limit of {}",
            totals.force_unwraps, settings.threshold_force
        ));
    }

    if over.is_empty() {
        Status::success("Every count is within its limit");
        exit_codes::SUCCESS
    } else {
        for line in &over {
            Status::error(line);
        }
        exit_codes::VALIDATION_ERROR
    }
}
