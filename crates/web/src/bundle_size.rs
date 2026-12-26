//! Bundle size analysis
//!
//! Analyzes Next.js build output for bundle sizes.
// Display and statistic code converts small counts and byte sizes to
// floating point for human-readable output; the precision limits of f64
// do not matter at these sizes.
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use anyhow::Result;
use owo_colors::OwoColorize;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Information about a single JavaScript bundle
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleInfo {
    /// Name of the bundle file
    pub name: String,
    /// Size of the bundle in bytes
    pub size: u64,
    /// Optional gzipped size in bytes
    pub gzip_size: Option<u64>,
}

/// Results of a bundle size analysis run
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleAnalysis {
    /// Total combined size of all bundles in bytes
    pub total_size: u64,
    /// Total combined gzipped size in bytes
    pub total_gzip: u64,
    /// List of individual bundle information
    pub bundles: Vec<BundleInfo>,
    /// Name of the largest bundle found
    pub largest_bundle: Option<String>,
}

/// Analyze Next.js build output
///
/// # Errors
///
/// Returns an error when the file cannot be read or parsed.
pub fn analyze_nextjs_build(build_dir: &Path) -> Result<BundleAnalysis> {
    let mut bundles = Vec::new();
    let mut total_size = 0u64;
    let total_gzip = 0u64;

    // Look for .next/static/chunks
    let chunks_dir = build_dir.join(".next/static/chunks");
    if chunks_dir.exists() {
        for entry in std::fs::read_dir(&chunks_dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.extension().is_some_and(|e| e == "js") {
                let size = std::fs::metadata(&path)?.len();
                total_size += size;

                bundles.push(BundleInfo {
                    name: path
                        .file_name()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
                    size,
                    gzip_size: None, // Would need to actually gzip to get this
                });
            }
        }
    }

    // Sort by size descending
    bundles.sort_by_key(|b| std::cmp::Reverse(b.size));

    let largest_bundle = bundles.first().map(|b| b.name.clone());

    Ok(BundleAnalysis {
        total_size,
        total_gzip,
        bundles,
        largest_bundle,
    })
}

/// Format size for display
fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;

    if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} B")
    }
}

/// Print bundle analysis
pub fn print_analysis(analysis: &BundleAnalysis, threshold_kb: Option<u64>) {
    println!("{}", "Bundle Size Analysis".bold());
    println!();
    println!("Total size: {}", format_size(analysis.total_size).cyan());
    println!();

    if !analysis.bundles.is_empty() {
        println!("{}", "Top bundles:".bold());
        for (i, bundle) in analysis.bundles.iter().take(10).enumerate() {
            let size_str = format_size(bundle.size);
            let warning = threshold_kb.is_some_and(|t| bundle.size > t * 1024);

            if warning {
                println!(
                    "  {}. {} - {} {}",
                    i + 1,
                    bundle.name,
                    size_str.red(),
                    "⚠".yellow()
                );
            } else {
                println!("  {}. {} - {}", i + 1, bundle.name, size_str);
            }
        }
    }

    if let Some(threshold) = threshold_kb {
        let over_threshold: Vec<_> = analysis
            .bundles
            .iter()
            .filter(|b| b.size > threshold * 1024)
            .collect();

        if !over_threshold.is_empty() {
            println!();
            eprintln!(
                "{} {} bundle(s) exceed {} KB threshold",
                "⚠".yellow(),
                over_threshold.len(),
                threshold
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_size_bytes() {
        assert_eq!(format_size(500), "500 B");
    }

    #[test]
    fn test_format_size_kb() {
        assert_eq!(format_size(2048), "2.00 KB");
    }

    #[test]
    fn test_format_size_mb() {
        assert_eq!(format_size(2 * 1024 * 1024), "2.00 MB");
    }

    #[test]
    fn test_bundle_info_struct() {
        let bundle = BundleInfo {
            name: "main.js".to_string(),
            size: 1024,
            gzip_size: Some(512),
        };
        assert_eq!(bundle.name, "main.js");
    }
}
