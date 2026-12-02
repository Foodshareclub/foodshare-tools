//! The `secrets` command: scan the repository for committed secrets.

use foodshare_cli::output::Status;
use foodshare_core::config::Config;

pub(crate) fn run_secrets(all: bool, config: &Config) -> i32 {
    use foodshare_hooks::secrets;

    let files = if all {
        foodshare_core::file_scanner::scan_swift_files_excluding(
            std::path::Path::new("."),
            &config.schema.general.exclude_paths,
        )
        .unwrap_or_default()
    } else {
        match foodshare_core::git::GitRepo::open_current().and_then(|r| r.staged_files()) {
            Ok(files) => files,
            Err(e) => {
                // A repository that cannot be read is not a repository with
                // nothing staged. The difference is the difference between
                // "there is nothing to find" and "we could not look", and
                // a scan that never looked must not report a clean bill.
                Status::failure(&e);
                return e.exit_code();
            }
        }
    };

    let matches = secrets::scan_files(&files, &config.schema.secrets);
    secrets::print_results(&matches)
}
