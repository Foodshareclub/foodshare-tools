//! Remove alpha channel from images.

use image::GenericImageView;
use indicatif::{ProgressBar, ProgressStyle};
use rayon::prelude::*;
use std::path::PathBuf;
use walkdir::WalkDir;

use crate::command::shared::{is_image_file, parse_hex_color};

#[allow(clippy::too_many_lines)]
/// Run the remove-alpha command.
pub fn run(
    #[allow(clippy::needless_pass_by_value)] path: PathBuf,
    #[allow(clippy::needless_pass_by_value)] background: String,
    overwrite: bool,
    #[allow(clippy::needless_pass_by_value)] output: Option<PathBuf>,
    recursive: bool,
    dry_run: bool,
    #[allow(clippy::needless_pass_by_value)] filter_dimensions: Option<String>,
) -> anyhow::Result<()> {
    use foodshare_image::{AlphaRemovalOptions, has_alpha_channel, process_image_file};

    // Parse background color
    let bg_color = parse_hex_color(&background)?;

    // Parse filter dimensions if provided
    let dimension_filter = if let Some(ref dims) = filter_dimensions {
        let parts: Vec<&str> = dims.split('x').collect();
        if parts.len() != 2 {
            anyhow::bail!("Invalid dimensions format. Use WIDTHxHEIGHT (e.g., 1284x2778)");
        }
        let w = parts[0].parse::<u32>()?;
        let h = parts[1].parse::<u32>()?;
        Some((w, h))
    } else {
        None
    };

    // Collect files to process
    let files: Vec<PathBuf> = if path.is_dir() {
        let walker = if recursive {
            WalkDir::new(&path)
        } else {
            WalkDir::new(&path).max_depth(1)
        };

        walker
            .into_iter()
            .filter_map(std::result::Result::ok)
            .filter(|e| e.file_type().is_file())
            .filter(|e| is_image_file(e.path()))
            .map(|e| e.path().to_path_buf())
            .collect()
    } else if path.is_file() {
        vec![path.clone()]
    } else {
        anyhow::bail!("Path does not exist: {}", path.display());
    };

    if files.is_empty() {
        println!("No image files found");
        return Ok(());
    }

    println!("Found {} image file(s)", files.len());

    // Filter files that have alpha channels
    let files_with_alpha: Vec<PathBuf> = files
        .par_iter()
        .filter_map(|file_path| {
            image::open(file_path).ok().and_then(|img| {
                // Check dimension filter first
                if let Some((filter_w, filter_h)) = dimension_filter {
                    let (w, h) = img.dimensions();
                    // Allow both portrait and landscape orientations
                    let matches =
                        (w == filter_w && h == filter_h) || (w == filter_h && h == filter_w);
                    if !matches {
                        return None;
                    }
                }

                if has_alpha_channel(&img) {
                    Some(file_path.clone())
                } else {
                    None
                }
            })
        })
        .collect();

    println!("{} file(s) have alpha channels", files_with_alpha.len());

    if dry_run {
        println!("\nDry run - files that would be processed:");
        for file in &files_with_alpha {
            println!("  {}", file.display());
        }
        return Ok(());
    }

    if files_with_alpha.is_empty() {
        println!("No files to process");
        return Ok(());
    }

    // Validate output configuration
    if !overwrite && output.is_none() {
        anyhow::bail!("Must specify either --overwrite or --output <directory>");
    }

    // Create output directory if needed
    if let Some(ref out_dir) = output {
        std::fs::create_dir_all(out_dir)?;
    }

    // Process files
    let pb = ProgressBar::new(files_with_alpha.len() as u64);
    pb.set_style(ProgressStyle::default_bar()
        .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta}) {msg}")?
        .progress_chars("#>-"));

    let options = AlphaRemovalOptions {
        background_color: bg_color,
        overwrite,
        output_format: None,
    };

    let results: Vec<Result<PathBuf, (PathBuf, foodshare_image::ImageError)>> = files_with_alpha
        .par_iter()
        .map(|file_path: &PathBuf| {
            // Extract file name with fallback to full path for display
            let file_name = file_path
                .file_name()
                .unwrap_or_else(|| file_path.as_os_str());

            let output_path = if overwrite {
                file_path.clone()
            } else if let Some(ref out_dir) = output {
                out_dir.join(file_name)
            } else {
                unreachable!()
            };

            let result = process_image_file(file_path, &output_path, &options);
            pb.inc(1);

            let display_name = file_name.to_string_lossy();
            match result {
                Ok(()) => {
                    pb.set_message(format!("✓ {display_name}"));
                    Ok(file_path.clone())
                }
                Err(e) => {
                    pb.set_message(format!("✗ {display_name}"));
                    Err((file_path.clone(), e))
                }
            }
        })
        .collect();

    pb.finish_with_message("Done");

    // Report results
    let successes: Vec<_> = results.iter().filter_map(|r| r.as_ref().ok()).collect();
    let failures: Vec<_> = results.iter().filter_map(|r| r.as_ref().err()).collect();

    println!("\n✓ Successfully processed {} file(s)", successes.len());

    if !failures.is_empty() {
        println!("✗ Failed to process {} file(s):", failures.len());
        for (path, err) in failures {
            println!("  {}: {}", path.display(), err);
        }
    }

    Ok(())
}
