//! fs-image: CLI tool for image processing and optimization.

mod cli;
mod command;

use clap::Parser;

use cli::{Cli, Commands};

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Detect { path } => command::detect::run(path)?,

        Commands::Metadata { path, json } => command::metadata::run(path, json)?,

        Commands::Analyze { path, json } => command::analyze::run(path, json)?,

        Commands::Recommend { path } => command::recommend::run(path)?,

        Commands::RemoveAlpha {
            path,
            background,
            overwrite,
            output,
            recursive,
            dry_run,
            filter_dimensions,
        } => {
            command::remove_alpha::run(
                path,
                background,
                overwrite,
                output,
                recursive,
                dry_run,
                filter_dimensions,
            )?
        }

        Commands::Resize {
            path,
            width,
            height,
            preset,
            output,
            recursive,
            quality,
            dry_run,
        } => {
            command::resize::run(
                path, width, height, preset, output, recursive, quality, dry_run,
            )?
        }
    }

    Ok(())
}
