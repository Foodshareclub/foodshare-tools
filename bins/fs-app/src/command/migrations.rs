//! The `migrations` command: check the status of database migrations.

use foodshare_cli::output::Status;
use foodshare_core::config::Config;
use std::path::PathBuf;

#[allow(clippy::ref_option)]
pub(crate) fn run_migrations(dir: &Option<PathBuf>, config: &Config) -> i32 {
    use foodshare_hooks::migrations;

    // The flag wins over the configuration, and the configuration over the
    // path that used to be hardcoded here.
    let dir = dir.clone().unwrap_or_else(|| {
        PathBuf::from(
            config
                .schema
                .migrations
                .migrations_dir
                .clone()
                .unwrap_or_else(|| "supabase/migrations".to_string()),
        )
    });

    match migrations::check_migrations(&dir, true, true) {
        Ok(check) => migrations::print_results(&check),
        Err(e) => {
            Status::failure_of(&e);
            foodshare_core::error::exit_code_of(&e)
        }
    }
}
