//! Command-line surface of fs-image.

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "fs-image")]
#[command(about = "Image processing and optimization CLI")]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Detect image format from file
    Detect {
        /// Path to image file
        path: PathBuf,
    },
    /// Extract metadata from image
    Metadata {
        /// Path to image file
        path: PathBuf,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Analyze images in a directory
    Analyze {
        /// Directory to analyze
        path: PathBuf,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Calculate recommended resize for image
    Recommend {
        /// Path to image file
        path: PathBuf,
    },
    /// Remove alpha channel from images
    RemoveAlpha {
        /// Path to image file or directory
        path: PathBuf,
        /// Background color in hex format (e.g., ffffff for white)
        #[arg(long, default_value = "ffffff")]
        background: String,
        /// Overwrite original files
        #[arg(long)]
        overwrite: bool,
        /// Output directory (if not overwriting)
        #[arg(long, short = 'o')]
        output: Option<PathBuf>,
        /// Process directory recursively
        #[arg(long, short = 'r')]
        recursive: bool,
        /// Dry run - show what would be processed without making changes
        #[arg(long)]
        dry_run: bool,
        /// Only process images with specific dimensions (e.g., "1284x2778" for iPhone 6.9")
        #[arg(long)]
        filter_dimensions: Option<String>,
    },
    /// Resize images to specific dimensions
    Resize {
        /// Path to image file or directory
        path: PathBuf,
        /// Target width in pixels
        #[arg(long, short = 'w')]
        width: Option<u32>,
        /// Target height in pixels
        // `-h` is clap's auto-generated `--help`; `-H` keeps height short
        // and avoids the duplicate-short-flag assertion in debug builds.
        #[arg(long, short = 'H')]
        height: Option<u32>,
        /// Preset dimensions (e.g., "iphone-6.5-portrait" for 1242x2688)
        #[arg(long, short = 'p')]
        preset: Option<String>,
        /// Output directory (required)
        #[arg(long, short = 'o')]
        output: PathBuf,
        /// Process directory recursively
        #[arg(long, short = 'r')]
        recursive: bool,
        /// JPEG quality (1-100)
        #[arg(long, default_value = "90")]
        quality: u8,
        /// Dry run - show what would be processed without making changes
        #[arg(long)]
        dry_run: bool,
    },
}
