//! Analyze images in a directory.

use foodshare_image::{calculate_target_width, extract_metadata};
use indicatif::{ProgressBar, ProgressStyle};
use std::path::PathBuf;
use walkdir::WalkDir;

#[allow(clippy::needless_pass_by_value)]
/// Run the analyze command.
pub fn run(path: PathBuf, json: bool) -> anyhow::Result<()> {
    let mut results = Vec::new();
    let entries: Vec<_> = WalkDir::new(&path)
        .into_iter()
        .filter_map(std::result::Result::ok)
        .filter(|e| e.file_type().is_file())
        .collect();

    let pb = ProgressBar::new(entries.len() as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template(
                "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})",
            )?
            .progress_chars("#>-"),
    );

    for entry in entries {
        pb.inc(1);
        if let Ok(data) = std::fs::read(entry.path())
            && let Some(meta) = extract_metadata(&data)
        {
            let target_width = calculate_target_width(meta.size_bytes, meta.width, meta.height);
            results.push(serde_json::json!({
                "path": entry.path().to_string_lossy(),
                "format": meta.format,
                "width": meta.width,
                "height": meta.height,
                "size_bytes": meta.size_bytes,
                "needs_resize": target_width > 0,
                "target_width": target_width,
            }));
        }
    }
    pb.finish_with_message("Done");

    if json {
        println!("{}", serde_json::to_string_pretty(&results)?);
    } else {
        println!("\nFound {} images", results.len());
        let needs_resize: Vec<_> = results
            .iter()
            .filter(|r| r["needs_resize"].as_bool().unwrap_or(false))
            .collect();
        println!("{} images need resizing", needs_resize.len());
    }

    Ok(())
}
