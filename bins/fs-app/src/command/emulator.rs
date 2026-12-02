//! The `emulator` command: Android emulator management.

use foodshare_cli::output::Status;
use foodshare_core::error::exit_codes;

pub(crate) fn run_emulator(action: &str, name: Option<&str>) -> i32 {
    use fs_app::emulator;

    match action {
        "list" => match emulator::list_avds() {
            Ok(avds) => {
                println!("Available AVDs:");
                for avd in avds {
                    println!("  - {}", avd);
                }
                exit_codes::SUCCESS
            }
            Err(e) => {
                Status::error(&format!("Failed to list AVDs: {}", e));
                exit_codes::FAILURE
            }
        },
        "boot" => {
            let avd_name = name.unwrap_or("Pixel_7_API_34");
            Status::info(&format!("Booting {}...", avd_name));
            match emulator::boot(avd_name) {
                Ok(_) => {
                    Status::success(&format!("Started {}", avd_name));
                    exit_codes::SUCCESS
                }
                Err(e) => {
                    Status::error(&format!("Failed to boot: {}", e));
                    exit_codes::FAILURE
                }
            }
        }
        "shutdown" => match emulator::shutdown_all() {
            Ok(_) => {
                Status::success("Shutdown all emulators");
                exit_codes::SUCCESS
            }
            Err(e) => {
                Status::error(&format!("Failed to shutdown: {}", e));
                exit_codes::FAILURE
            }
        },
        _ => {
            Status::error(&format!("Unknown action: {}", action));
            exit_codes::FAILURE
        }
    }
}
