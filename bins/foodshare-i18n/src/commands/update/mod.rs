//! Update translations commands
//!
//! Replaces the shell scripts:
//! - `fill_missing_translations.sh`
//! - `update_translations.sh`
//! - `update_ios_translations.sh`
//!
//! Split out of the original 521-line `update.rs` into a `update/`
//! directory (no behavior change):
//!
//! - `preset.rs` — hardcoded preset translations for common locales.
//! - `api.rs` — the update-translations endpoint client.
//! - `util.rs` — small shared helpers.

mod api;
mod preset;
mod util;

use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use std::path::Path;

use api::update_locale;
use preset::get_preset_translations;
use util::count_keys;

/// Run the update command for a specific locale from a JSON file
pub async fn run_from_file(locale: &str, file_path: &str, format: &str) -> Result<()> {
    if format == "json" {
        return run_from_file_json(locale, file_path).await;
    }

    println!("{}", "Updating Translations from File".bold().cyan());
    println!("{}", "=".repeat(40).dimmed());
    println!();

    // Load translations from file
    let path = Path::new(file_path);
    if !path.exists() {
        anyhow::bail!("Translation file not found: {file_path}");
    }

    println!("Locale: {}", locale.cyan());
    println!("File:   {}", file_path.cyan());
    println!();

    let content =
        std::fs::read_to_string(path).with_context(|| format!("Failed to read {file_path}"))?;

    let translations: serde_json::Value = serde_json::from_str(&content)
        .with_context(|| format!("Failed to parse JSON from {file_path}"))?;

    // Count keys
    let key_count = count_keys(&translations);
    println!("Keys to update: {key_count}");
    println!();

    // Send to API
    let result = update_locale(locale, &translations).await?;

    if result.success {
        println!(
            "{} {} updated successfully",
            "✓".green(),
            locale.green().bold()
        );
        if let Some(added) = result.added {
            println!("   Added: {added} keys");
        }
        if let Some(total) = result.total {
            println!("   Total: {total} keys");
        }
    } else {
        println!("{} {} failed:", "✗".red(), locale.red().bold());
        if let Some(err) = result.error {
            println!("   {err}");
        }
    }

    Ok(())
}

/// Run from file in JSON mode
async fn run_from_file_json(locale: &str, file_path: &str) -> Result<()> {
    let path = Path::new(file_path);
    if !path.exists() {
        let output = serde_json::json!({
            "success": false,
            "error": format!("File not found: {}", file_path)
        });
        println!("{}", serde_json::to_string_pretty(&output)?);
        return Ok(());
    }

    let content = std::fs::read_to_string(path)?;
    let translations: serde_json::Value = serde_json::from_str(&content)?;

    let result = update_locale(locale, &translations).await?;

    let output = serde_json::json!({
        "success": result.success,
        "locale": locale,
        "file": file_path,
        "added": result.added,
        "total": result.total,
        "error": result.error
    });

    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}

/// Run the update command for a specific locale using preset translations
pub async fn run_preset(locale: &str, format: &str) -> Result<()> {
    if format == "json" {
        return run_preset_json(locale).await;
    }

    println!("{}", "Updating Locale from Preset".bold().cyan());
    println!("{}", "=".repeat(40).dimmed());
    println!();

    println!("Locale: {}", locale.cyan());
    println!();

    let translations = get_preset_translations(locale).context(format!(
        "No preset translations available for locale: {locale}"
    ))?;

    // Count keys
    let key_count = count_keys(&translations);
    println!("Keys to update: {key_count}");
    println!();

    // Send to API
    let result = update_locale(locale, &translations).await?;

    if result.success {
        println!(
            "{} {} updated successfully from preset",
            "✓".green(),
            locale.green().bold()
        );
        if let Some(added) = result.added {
            println!("   Added: {added} keys");
        }
    } else {
        println!("{} {} failed:", "✗".red(), locale.red().bold());
        if let Some(err) = result.error {
            println!("   {err}");
        }
    }

    Ok(())
}

/// Run preset in JSON mode
async fn run_preset_json(locale: &str) -> Result<()> {
    let result = if let Some(translations) = get_preset_translations(locale) {
        match update_locale(locale, &translations).await {
            Ok(resp) => serde_json::json!({
                "locale": locale,
                "success": resp.success,
                "added": resp.added,
                "total": resp.total,
                "error": resp.error
            }),
            Err(e) => serde_json::json!({
                "locale": locale,
                "success": false,
                "error": e.to_string()
            }),
        }
    } else {
        serde_json::json!({
            "locale": locale,
            "success": false,
            "error": "No preset translations available"
        })
    };

    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

/// Run the update command for multiple locales from inline data
pub async fn _run_batch(locales: &[String], format: &str) -> Result<()> {
    if format == "json" {
        #[allow(clippy::used_underscore_items)]
        return _run_batch_json(locales).await;
    }

    println!("{}", "Batch Update Translations".bold().cyan());
    println!("{}", "=".repeat(40).dimmed());
    println!();

    let mut success_count = 0;
    let mut fail_count = 0;

    for locale in locales {
        let translations = get_preset_translations(locale);

        if translations.is_none() {
            println!(
                "  {} {} - no preset translations available",
                "⚠".yellow(),
                locale
            );
            continue;
        }

        let translations = translations.unwrap();
        print!("  Updating {}...", locale.cyan());

        let result = update_locale(locale, &translations).await;

        match result {
            Ok(resp) if resp.success => {
                println!(" {} (added: {})", "✓".green(), resp.added.unwrap_or(0));
                success_count += 1;
            }
            Ok(resp) => {
                println!(" {} {}", "✗".red(), resp.error.unwrap_or_default());
                fail_count += 1;
            }
            Err(e) => {
                println!(" {} {}", "✗".red(), e);
                fail_count += 1;
            }
        }
    }

    println!();
    println!(
        "Summary: {} succeeded, {} failed",
        success_count.to_string().green(),
        fail_count.to_string().red()
    );

    Ok(())
}

/// Run batch in JSON mode
async fn _run_batch_json(locales: &[String]) -> Result<()> {
    let mut results = Vec::new();

    for locale in locales {
        let translations = get_preset_translations(locale);

        let result = if let Some(translations) = translations {
            match update_locale(locale, &translations).await {
                Ok(resp) => serde_json::json!({
                    "locale": locale,
                    "success": resp.success,
                    "added": resp.added,
                    "total": resp.total,
                    "error": resp.error
                }),
                Err(e) => serde_json::json!({
                    "locale": locale,
                    "success": false,
                    "error": e.to_string()
                }),
            }
        } else {
            serde_json::json!({
                "locale": locale,
                "success": false,
                "error": "No preset translations available"
            })
        };

        results.push(result);
    }

    let output = serde_json::json!({
        "results": results,
        "total": locales.len(),
        "succeeded": results.iter().filter(|r| r["success"].as_bool().unwrap_or(false)).count()
    });

    println!("{}", serde_json::to_string_pretty(&output)?);
    Ok(())
}
