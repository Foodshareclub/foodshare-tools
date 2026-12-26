//! Resize images to specific dimensions.

use image::GenericImageView;
use indicatif::{ProgressBar, ProgressStyle};
use rayon::prelude::*;
use std::path::PathBuf;
use walkdir::WalkDir;

use crate::command::shared::is_image_file;

#[allow(clippy::too_many_lines)]
/// Run the resize command.
#[allow(clippy::too_many_arguments)]
pub fn run(
    #[allow(clippy::needless_pass_by_value)] path: PathBuf,
    width: Option<u32>,
    height: Option<u32>,
    preset: Option<String>,
    #[allow(clippy::needless_pass_by_value)] output: PathBuf,
    recursive: bool,
    quality: u8,
    dry_run: bool,
) -> anyhow::Result<()> {
    // Determine target dimensions
    let (target_width, target_height) = if let Some(preset_name) = preset {
        match preset_name.as_str() {
            "iphone-6.5-portrait" | "iphone65-portrait" => (1242, 2688),
            "iphone-6.5-landscape" | "iphone65-landscape" => (2688, 1242),
            "iphone-6.9-portrait" | "iphone69-portrait" => (1284, 2778),
            "iphone-6.9-landscape" | "iphone69-landscape" => (2778, 1284),
            "ipad-12.9-portrait" | "ipad129-portrait" => (2048, 2732),
            "ipad-12.9-landscape" | "ipad129-landscape" => (2732, 2048),
            _ => anyhow::bail!(
                "Unknown preset: {preset_name}. Available: iphone-6.5-portrait, iphone-6.5-landscape, iphone-6.9-portrait, iphone-6.9-landscape, ipad-12.9-portrait, ipad-12.9-landscape"
            ),
        }
    } else if let (Some(w), Some(h)) = (width, height) {
        (w, h)
    } else {
        anyhow::bail!("Must specify either --preset or both --width and --height");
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
    println!("Target dimensions: {target_width}x{target_height}");

    if dry_run {
        println!("\nDry run - files that would be processed:");
        for file in &files {
            if let Ok(img) = image::open(file) {
                let (w, h) = img.dimensions();
                println!(
                    "  {} ({}x{} -> {}x{})",
                    file.display(),
                    w,
                    h,
                    target_width,
                    target_height
                );
            }
        }
        return Ok(());
    }

    // Create output directory
    std::fs::create_dir_all(&output)?;

    // Process files
    let pb = ProgressBar::new(files.len() as u64);
    pb.set_style(ProgressStyle::default_bar()
        .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta}) {msg}")?
        .progress_chars("#>-"));

    let results: Vec<Result<PathBuf, (PathBuf, String)>> = files
        .par_iter()
        .map(|file_path: &PathBuf| {
            // Extract file name with fallback to full path for display
            let file_name = file_path
                .file_name()
                .unwrap_or_else(|| file_path.as_os_str());
            let output_path = output.join(file_name);

            let result = (|| -> anyhow::Result<()> {
                // The resize lives in the crate, so the binary and
                // anything else that resizes an image do it the
                // same way. The quality the caller asked for is
                // the quality the file gets.
                let data = std::fs::read(file_path)?;
                let resized = foodshare_image::fit_within(
                    &data,
                    &foodshare_image::FitOptions {
                        max_width: target_width,
                        max_height: target_height,
                        quality,
                        format: None,
                    },
                )?;
                std::fs::write(&output_path, resized)?;
                Ok(())
            })();

            pb.inc(1);

            let display_name = file_name.to_string_lossy();
            match result {
                Ok(()) => {
                    pb.set_message(format!("✓ {display_name}"));
                    Ok(file_path.clone())
                }
                Err(e) => {
                    pb.set_message(format!("✗ {display_name}"));
                    Err((file_path.clone(), e.to_string()))
                }
            }
        })
        .collect();

    pb.finish_with_message("Done");

    // Report results
    let successes: Vec<_> = results.iter().filter_map(|r| r.as_ref().ok()).collect();
    let failures: Vec<_> = results.iter().filter_map(|r| r.as_ref().err()).collect();

    println!("\n✓ Successfully processed {} file(s)", successes.len());
    println!("Output directory: {}", output.display());

    if !failures.is_empty() {
        println!("✗ Failed to process {} file(s):", failures.len());
        for (path, err) in failures {
            println!("  {}: {}", path.display(), err);
        }
    }

    Ok(())
}
