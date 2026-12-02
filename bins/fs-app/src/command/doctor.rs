//! The `doctor` command: diagnose the environment and report as text or JSON.

use foodshare_cli::output::Status;
use foodshare_core::error::exit_codes;

/// What the environment check found.
pub(crate) struct DoctorReport {
    xcode: Option<String>,
    swift: Option<String>,
    swiftformat: bool,
    swiftlint: bool,
}

impl DoctorReport {
    /// The tools the build cannot do without.
    fn missing_required(&self) -> Vec<&str> {
        let mut missing = Vec::new();
        if self.xcode.is_none() {
            missing.push("Xcode");
        }
        if self.swift.is_none() {
            missing.push("Swift");
        }
        missing
    }
}

/// Check the environment.
pub(crate) fn doctor_report() -> DoctorReport {
    use fs_app::{swift_tools, xcode};

    DoctorReport {
        xcode: xcode::is_xcode_available()
            .then(|| xcode::xcode_version().ok())
            .flatten(),
        swift: swift_tools::swift_version().ok(),
        swiftformat: swift_tools::has_swiftformat(),
        swiftlint: swift_tools::has_swiftlint(),
    }
}

pub(crate) fn run_doctor(json: bool) -> i32 {
    let report = doctor_report();

    if json {
        // The report is the answer. A `--json` flag that prints text, or
        // that prints nothing, is a flag that lies about the format.
        let output = serde_json::json!({
            "xcode": {
                "available": report.xcode.is_some(),
                "version": report.xcode,
            },
            "swift": {
                "available": report.swift.is_some(),
                "version": report.swift,
            },
            "swiftformat": { "available": report.swiftformat },
            "swiftlint": { "available": report.swiftlint },
            "missing": report.missing_required(),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&output)
                .unwrap_or_else(|e| format!("{{\"error\": \"{e}\"}}"))
        );
    } else {
        println!("Environment Check");
        println!();

        // Xcode
        match &report.xcode {
            Some(version) => Status::success(&format!("Xcode: {}", version)),
            None => Status::error("Xcode: not found"),
        }

        // Swift
        match &report.swift {
            Some(version) => Status::success(&format!("Swift: {}", version)),
            None => Status::error("Swift: not found"),
        }

        // swiftformat
        if report.swiftformat {
            Status::success("swiftformat: installed");
        } else {
            Status::warning("swiftformat: not found (optional)");
        }

        // swiftlint
        if report.swiftlint {
            Status::success("swiftlint: installed");
        } else {
            Status::warning("swiftlint: not found (optional)");
        }
    }

    // A diagnostic that reports a missing tool and then says "success" is
    // a diagnostic that reports and does nothing. Xcode and Swift are what
    // the build needs; the formatters are a convenience.
    let missing = report.missing_required();
    if !missing.is_empty() {
        Status::error(&format!("Missing: {}", missing.join(", ")));
        return exit_codes::FAILURE;
    }

    exit_codes::SUCCESS
}
