//! The `swift-build`, `swift-java` and `swift-core` commands: Swift for
//! Android builds, bindings generation and the FoodshareCore library.

use clap::Subcommand;
use foodshare_cli::output::Status;
use foodshare_core::config::Config;
use foodshare_core::error::exit_codes;
use std::path::PathBuf;

#[derive(Subcommand)]
pub enum SwiftCoreAction {
    /// Check prerequisites for building Swift for Android
    Check,
    /// Build FoodshareCore for Android
    Build {
        /// Target: arm64, x86_64, all
        #[arg(long, default_value = "all")]
        target: String,
        /// Configuration: debug, release
        #[arg(long, default_value = "debug")]
        configuration: String,
        /// FoodshareCore project directory
        #[arg(long, default_value = "../foodshare-core")]
        project_dir: PathBuf,
        /// Output directory for built libraries
        #[arg(long)]
        output_dir: Option<PathBuf>,
        /// Android API level (default: 24 for Swift 6.2)
        #[arg(long, default_value = "24")]
        api_level: u8,
        /// Auto-copy to Android project
        #[arg(long)]
        copy: bool,
    },
    /// Copy built libraries to Android project
    Copy {
        /// Source directory with built libraries
        #[arg(long, default_value = "android-libs")]
        source_dir: PathBuf,
        /// Android project directory
        #[arg(long, default_value = ".")]
        android_dir: PathBuf,
    },
    /// Print setup instructions
    Setup,
}

pub(crate) fn run_swift_build(target: &str, configuration: &str) -> i32 {
    use fs_app::swift_android::{self, AndroidTarget};

    if !swift_android::has_swift() {
        Status::error("Swift not found");
        return exit_codes::FAILURE;
    }

    let android_target = match target {
        "arm64" => AndroidTarget::Arm64,
        "x86_64" => AndroidTarget::X86_64,
        _ => {
            Status::error(&format!("Unknown target: {}", target));
            return exit_codes::FAILURE;
        }
    };

    Status::info(&format!(
        "Building Swift for {} ({})...",
        target, configuration
    ));

    match swift_android::build(
        std::path::Path::new("swift-core"),
        android_target,
        configuration,
        28,
    ) {
        Ok(result) => {
            if result.success {
                Status::success("Swift build succeeded");
                exit_codes::SUCCESS
            } else {
                Status::error("Swift build failed");
                eprintln!("{}", result.stderr);
                exit_codes::FAILURE
            }
        }
        Err(e) => {
            Status::error(&format!("Build error: {}", e));
            exit_codes::FAILURE
        }
    }
}

pub(crate) fn run_swift_java(action: &str, config: &Config) -> i32 {
    use fs_app::swift_android;

    match action {
        "verify" => {
            if swift_android::has_swift_java() {
                Status::success("swift-java is installed");
                exit_codes::SUCCESS
            } else {
                Status::error("swift-java not found");
                exit_codes::FAILURE
            }
        }
        "generate" => {
            Status::info("Generating bindings...");
            // The bindings are named after the package the configuration
            // names, so the generated Java is in the package the app
            // declares.
            let package = config
                .schema
                .general
                .package_name
                .clone()
                .unwrap_or_else(|| "com.foodshare.swift".to_string());
            match swift_android::generate_bindings(
                std::path::Path::new("swift-core/Sources"),
                std::path::Path::new("app/src/main/java"),
                &package,
            ) {
                Ok(result) => {
                    if result.success {
                        Status::success("Bindings generated");
                        exit_codes::SUCCESS
                    } else {
                        Status::error("Binding generation failed");
                        eprintln!("{}", result.stderr);
                        exit_codes::FAILURE
                    }
                }
                Err(e) => {
                    Status::error(&format!("Generation error: {}", e));
                    exit_codes::FAILURE
                }
            }
        }
        _ => {
            Status::error(&format!("Unknown action: {}", action));
            exit_codes::FAILURE
        }
    }
}

pub(crate) fn run_swift_core(action: SwiftCoreAction) -> i32 {
    use fs_app::swift_core::{self, BuildConfig, SwiftAndroidTarget};
    use owo_colors::OwoColorize;

    match action {
        SwiftCoreAction::Check => match swift_core::check_prerequisites() {
            Ok(status) => {
                status.print_status();
                if status.is_ready() {
                    println!();
                    Status::success("Ready to build Swift for Android");
                    exit_codes::SUCCESS
                } else {
                    println!();
                    Status::error("Prerequisites not met");
                    swift_core::print_setup_instructions();
                    exit_codes::FAILURE
                }
            }
            Err(e) => {
                Status::error(&format!("Check failed: {}", e));
                exit_codes::FAILURE
            }
        },
        SwiftCoreAction::Build {
            target,
            configuration,
            project_dir,
            output_dir,
            api_level,
            copy,
        } => {
            println!("{}", "Building FoodshareCore for Android".bold());
            println!("Architecture: {}", target);
            println!("Configuration: {}", configuration);
            println!();

            // Check prerequisites first
            match swift_core::check_prerequisites() {
                Ok(status) => {
                    if !status.is_ready() {
                        status.print_status();
                        Status::error(
                            "Prerequisites not met. Run 'swift-core setup' for instructions.",
                        );
                        return exit_codes::FAILURE;
                    }
                }
                Err(e) => {
                    Status::error(&format!("Prerequisite check failed: {}", e));
                    return exit_codes::FAILURE;
                }
            }

            // Determine output directory
            let out_dir = output_dir.unwrap_or_else(|| project_dir.join("android-libs"));

            // Auto-detect Android project for copy
            let android_project_dir = if copy {
                swift_core::detect_android_project(&project_dir)
            } else {
                None
            };

            let config = BuildConfig {
                project_dir,
                output_dir: out_dir,
                api_level,
                configuration,
                static_stdlib: false,
                android_project_dir,
            };

            let results = match target.as_str() {
                "arm64" => swift_core::build_for_target(SwiftAndroidTarget::Arm64, &config)
                    .map(|r| vec![r]),
                "x86_64" => swift_core::build_for_target(SwiftAndroidTarget::X86_64, &config)
                    .map(|r| vec![r]),
                "all" => swift_core::build_all(&config),
                _ => {
                    Status::error(&format!(
                        "Unknown target: {}. Use arm64, x86_64, or all",
                        target
                    ));
                    return exit_codes::FAILURE;
                }
            };

            match results {
                Ok(build_results) => {
                    println!();
                    let success_count = build_results.iter().filter(|r| r.success).count();
                    let total = build_results.len();

                    if success_count == total {
                        Status::success(&format!("Built {} target(s) successfully", total));
                        println!();
                        println!("{}", "Build complete!".green().bold());
                        exit_codes::SUCCESS
                    } else {
                        for result in &build_results {
                            if !result.success {
                                Status::error(&format!(
                                    "{}: {}",
                                    result.target.display_name(),
                                    result.error.as_deref().unwrap_or("Unknown error")
                                ));
                            }
                        }
                        exit_codes::FAILURE
                    }
                }
                Err(e) => {
                    Status::error(&format!("Build failed: {}", e));
                    exit_codes::FAILURE
                }
            }
        }
        SwiftCoreAction::Copy {
            source_dir,
            android_dir,
        } => {
            Status::info("Copying libraries to Android project...");

            match swift_core::copy_to_android_project(&source_dir, &android_dir) {
                Ok(()) => {
                    Status::success("Libraries copied successfully");
                    exit_codes::SUCCESS
                }
                Err(e) => {
                    Status::error(&format!("Copy failed: {}", e));
                    exit_codes::FAILURE
                }
            }
        }
        SwiftCoreAction::Setup => {
            swift_core::print_setup_instructions();
            exit_codes::SUCCESS
        }
    }
}
