//! Entropy-based detection of high-entropy secret material.

use once_cell::sync::Lazy;
use regex::Regex;

/// Calculate Shannon entropy of a string.
#[inline]
pub(crate) fn shannon_entropy(s: &str) -> f64 {
    if s.is_empty() {
        return 0.0;
    }

    let mut freq = [0u32; 256];
    let len = s.len() as f64;

    for byte in s.bytes() {
        freq[byte as usize] += 1;
    }

    freq.iter()
        .filter(|&&count| count > 0)
        .map(|&count| {
            let p = count as f64 / len;
            -p * p.log2()
        })
        .sum()
}

/// Check if a string looks like a high-entropy secret.
pub(crate) fn is_high_entropy_secret(s: &str, threshold: f64, min_length: usize) -> bool {
    if s.len() < min_length {
        return false;
    }

    // Skip common false positives
    if s.chars().all(|c| c.is_ascii_lowercase())
        || s.chars().all(|c| c.is_ascii_uppercase())
        || s.chars().all(|c| c.is_ascii_digit())
    {
        return false;
    }

    // Must have mixed character types
    let has_upper = s.chars().any(|c| c.is_ascii_uppercase());
    let has_lower = s.chars().any(|c| c.is_ascii_lowercase());
    let has_digit = s.chars().any(|c| c.is_ascii_digit());

    if !((has_upper && has_lower) || (has_upper && has_digit) || (has_lower && has_digit)) {
        return false;
    }

    shannon_entropy(s) >= threshold
}

/// Regex for extracting potential secret values.
pub(crate) static ASSIGNMENT_PATTERN: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"[=:]\s*["']?([A-Za-z0-9_+/=-]{20,})["']?"#).unwrap());
