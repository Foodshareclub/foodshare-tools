//! Display utilities: secret masking and line truncation.

/// Mask a secret for safe display.
///
/// Shows first/last 4 characters for secrets longer than 8 characters.
/// UTF-8 safe implementation using character-based indexing.
#[inline]
pub(crate) fn mask_secret(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    let len = chars.len();

    if len <= 8 {
        "*".repeat(len)
    } else {
        let prefix: String = chars[..4].iter().collect();
        let suffix: String = chars[len - 4..].iter().collect();
        format!("{}...{}", prefix, suffix)
    }
}

/// Truncate a line for display.
#[inline]
pub(crate) fn truncate_line(line: &str, max_len: usize) -> String {
    let trimmed = line.trim();
    if trimmed.len() <= max_len {
        trimmed.to_string()
    } else {
        let chars: Vec<char> = trimmed.chars().collect();
        if chars.len() <= max_len {
            trimmed.to_string()
        } else {
            let truncated: String = chars[..max_len].iter().collect();
            format!("{}...", truncated)
        }
    }
}
