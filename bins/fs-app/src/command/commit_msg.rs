//! The `commit-msg` command: validate the commit message.

use foodshare_cli::output::Status;
use foodshare_core::config::Config;
use std::path::PathBuf;

pub(crate) fn run_commit_msg(file: &PathBuf, config: &Config) -> i32 {
    use foodshare_hooks::commit_msg;

    match commit_msg::validate_commit_message(file, &config.schema.commit_msg) {
        Ok(result) => {
            if result.valid {
                Status::success(result.message.as_deref().unwrap_or("Valid"));
            } else {
                commit_msg::print_error(
                    &std::fs::read_to_string(file).unwrap_or_default(),
                    &config.schema.commit_msg.types,
                );
            }
            result.exit_code
        }
        Err(e) => {
            // The error carries its code, and the code says what kind of
            // failure this was.
            Status::failure_of(&e);
            foodshare_core::error::exit_code_of(&e)
        }
    }
}
