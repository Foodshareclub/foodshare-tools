//! Shared utilities for the code protection system.

use foodshare_core::error::Result;
use foodshare_core::process::run_command;
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

/// Generate a unique snapshot ID
pub(crate) fn generate_snapshot_id() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    format!("snap-{:x}", timestamp)
}

/// Compute SHA256 hash of content
pub(crate) fn compute_hash(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Get HEAD commit hash
pub(crate) fn get_head_commit() -> Result<String> {
    let result = run_command("git", &["rev-parse", "HEAD"])?;
    Ok(result.stdout.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_hash() {
        let hash = compute_hash("hello world");
        assert_eq!(hash.len(), 64); // SHA256 produces 64 hex chars
    }

    #[test]
    fn test_generate_snapshot_id() {
        let id = generate_snapshot_id();
        assert!(id.starts_with("snap-"));
    }
}
