//! Foodshare iOS CLI
//!
//! Git hooks and development tools for Foodshare iOS.

mod cli;
mod command;

use anyhow::Result;
use clap::Parser;
use foodshare_cli::output::Status;
use foodshare_core::config::Config;

use crate::cli::{Cli, Commands};
use crate::command::{
    analyze, build, commit_msg, doctor, deps, emulator, format, lint, migrations, project, protect,
    run, secrets, swift, supabase, verify,
};

fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.no_color {
        owo_colors::set_override(false);
    }

    let config = Config::load(cli.config.as_deref().map(|p| p.to_str().unwrap()))?;

    // The configuration may hold keys this build does not act on. They are
    // reported rather than dropped in silence: a repository that writes a
    // section the tool does not read should know that the section does
    // nothing. The report never fails the command.
    let report = config.unknown_keys_report();
    if !report.is_empty() {
        Status::warning(&report);
    }

    let exit_code = match cli.command {
        Commands::Format {
            files,
            check,
            staged,
            preview,
            backup,
            no_backup,
            show_diff,
            audit,
            snapshot,
            lang,
            no_snapshot,
        } => format::run_format(
            &files,
            &lang,
            check || preview,
            staged,
            preview,
            backup && !no_backup,
            show_diff,
            audit,
            snapshot && !no_snapshot,
            &config,
        ),
        Commands::Lint {
            files,
            strict,
            fix,
            lang,
        } => lint::run_lint(&files, strict, fix, &lang, &config),
        Commands::Analyze { paths } => analyze::run_analyze(&paths, &config),
        Commands::CommitMsg { file } => commit_msg::run_commit_msg(&file, &config),
        Commands::Secrets { all } => secrets::run_secrets(all, &config),
        Commands::Migrations { dir } => migrations::run_migrations(&dir, &config),
        Commands::Build {
            configuration,
            clean,
            platform,
            bundle,
        } => build::run_build(&configuration, clean, &platform, bundle, &config),
        Commands::Test { coverage, platform } => build::run_test(coverage, &platform, &config),
        Commands::Run {
            clean,
            logs,
            release,
            device,
        } => run::run_app(clean, logs, release, device.as_deref(), &config),
        Commands::Simulator { action, device } => {
            run::run_simulator(&action, device.as_deref(), &config)
        }
        Commands::Doctor { json } => doctor::run_doctor(json),
        Commands::Project { action } => project::run_project(action, &config),
        Commands::Verify => verify::run_verify(),
        Commands::PrePush {
            fail_fast,
            release,
            quick,
            skip,
            detailed,
        } => verify::run_pre_push(fail_fast, release, quick, skip, detailed, &config),
        Commands::Deps { action } => deps::run_deps(action),
        Commands::Protect { action } => protect::run_protect(action),

        Commands::Emulator { action, name } => emulator::run_emulator(&action, name.as_deref()),
        Commands::SwiftBuild {
            target,
            configuration,
        } => swift::run_swift_build(&target, &configuration),
        Commands::SwiftJava { action } => swift::run_swift_java(&action, &config),
        Commands::SwiftCore { action } => swift::run_swift_core(action),
        Commands::Supabase { action } => supabase::run_supabase(action),
    };

    std::process::exit(exit_code);
}
