//! The `run` and `simulator` commands: build, install, launch and manage
//! the simulator.

use crate::command::shared::{bundle_id_of, device_of, scheme_of};
use foodshare_cli::output::Status;
use foodshare_core::config::Config;
use foodshare_core::error::exit_codes;

pub(crate) fn run_app(
    clean: bool,
    logs: bool,
    release: bool,
    device: Option<&str>,
    config: &Config,
) -> i32 {
    use fs_app::{simulator, xcode};

    let device_name = device.map_or_else(|| device_of(config), str::to_string);
    let configuration = if release { "Release" } else { "Debug" };
    let destination = format!("platform=iOS Simulator,name={}", device_name);

    // Step 1: Build
    Status::info(&format!("Building {} configuration...", configuration));
    match xcode::build(&scheme_of(config), configuration, &destination, clean) {
        Ok(result) => {
            if !result.success {
                Status::error("Build failed");
                eprintln!("{}", result.stderr);
                return exit_codes::FAILURE;
            }
            Status::success("Build succeeded");
        }
        Err(e) => {
            Status::error(&format!("Build error: {}", e));
            return exit_codes::FAILURE;
        }
    }

    // Step 2: Get booted device or boot one
    let device_udid = match simulator::get_booted_device() {
        Ok(Some(udid)) => udid,
        Ok(None) => {
            Status::info(&format!("Booting {}...", device_name));
            if let Err(e) = simulator::boot(&device_name) {
                Status::error(&format!("Failed to boot simulator: {}", e));
                return exit_codes::FAILURE;
            }
            // Wait a moment for boot
            std::thread::sleep(std::time::Duration::from_secs(2));
            match simulator::get_booted_device() {
                Ok(Some(udid)) => udid,
                _ => {
                    Status::error("Failed to get booted device");
                    return exit_codes::FAILURE;
                }
            }
        }
        Err(e) => {
            Status::error(&format!("Failed to check simulator status: {}", e));
            return exit_codes::FAILURE;
        }
    };

    // Step 3: Find the built app
    let derived_data = std::env::current_dir()
        .unwrap_or_default()
        .join("build")
        .join("Build")
        .join("Products")
        .join(format!("{}-iphonesimulator", configuration))
        .join("FoodShare.app");

    if !derived_data.exists() {
        Status::error(&format!("App not found at: {}", derived_data.display()));
        return exit_codes::FAILURE;
    }

    // Step 4: Install
    Status::info("Installing app...");
    match simulator::install_app(&device_udid, derived_data.to_str().unwrap()) {
        Ok(result) => {
            if !result.success {
                Status::error("Install failed");
                eprintln!("{}", result.stderr);
                return exit_codes::FAILURE;
            }
            Status::success("App installed");
        }
        Err(e) => {
            Status::error(&format!("Install error: {}", e));
            return exit_codes::FAILURE;
        }
    }

    // Step 5: Launch
    Status::info("Launching app...");
    match simulator::launch_app(&device_udid, &bundle_id_of(config)) {
        Ok(result) => {
            if !result.success {
                Status::error("Launch failed");
                eprintln!("{}", result.stderr);
                return exit_codes::FAILURE;
            }
            Status::success("App launched");
        }
        Err(e) => {
            Status::error(&format!("Launch error: {}", e));
            return exit_codes::FAILURE;
        }
    }

    // Step 6: Stream logs if requested
    if logs {
        Status::info("Streaming logs (Ctrl+C to stop)...");
        use std::process::{Command, Stdio};
        let mut child = Command::new("xcrun")
            .args([
                "simctl",
                "spawn",
                "booted",
                "log",
                "stream",
                "--predicate",
                &format!("subsystem == \"{}\"", bundle_id_of(config)),
                "--level",
                "info",
            ])
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("Failed to spawn log stream");
        let _ = child.wait();
    }

    exit_codes::SUCCESS
}

pub(crate) fn run_simulator(action: &str, device: Option<&str>, config: &Config) -> i32 {
    use fs_app::simulator;

    match action {
        "list" => match simulator::list_devices() {
            Ok(devices) => {
                println!("Available Simulators:");
                for d in devices.iter().filter(|d| d.is_available) {
                    let status = if d.state == "Booted" { "🟢" } else { "⚪" };
                    println!("  {} {} ({})", status, d.name, d.runtime);
                }
                exit_codes::SUCCESS
            }
            Err(e) => {
                Status::error(&format!("Failed to list simulators: {}", e));
                exit_codes::FAILURE
            }
        },
        "boot" => {
            let device_name = device.map_or_else(|| device_of(config), str::to_string);
            match simulator::boot(&device_name) {
                Ok(_) => {
                    Status::success(&format!("Booted {}", device_name));
                    exit_codes::SUCCESS
                }
                Err(e) => {
                    Status::error(&format!("Failed to boot: {}", e));
                    exit_codes::FAILURE
                }
            }
        }
        "shutdown" => match simulator::shutdown_all() {
            Ok(_) => {
                Status::success("Shutdown all simulators");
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
