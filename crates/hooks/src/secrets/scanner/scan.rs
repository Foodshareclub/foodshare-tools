//! Scan implementations: contents, files, parallel files, paths.

use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::super::constants::PATTERN_VERSION;
use super::super::entropy::{ASSIGNMENT_PATTERN, is_high_entropy_secret};
use super::super::error::ScanError;
use super::super::patterns::COMPILED_PATTERNS;
use super::super::types::{Finding, PatternCategory, ScanOutput, Severity};
use super::super::util::{mask_secret, truncate_line};
use super::SecretScanner;

impl SecretScanner {
    /// Scan content string and return findings.
    #[must_use]
    pub fn scan_str(&self, content: &str, file_name: &str) -> ScanOutput {
        let start = Instant::now();
        let mut output = ScanOutput::new();
        let mut seen_fingerprints = HashSet::new();

        let lines: Vec<&str> = content.lines().collect();
        output.stats.lines_scanned = lines.len();
        output.stats.files_scanned = 1;
        output.stats.pattern_version = PATTERN_VERSION.to_string();

        for (line_num, line) in lines.iter().enumerate() {
            // Skip excluded lines
            if self
                .config
                .exclude_patterns
                .iter()
                .any(|p| line.contains(p))
            {
                continue;
            }

            // Skip fixture-marked lines (opt-in; the marker scope of the
            // hook's fixture exclusions). A line that declares itself
            // fake/dummy/example/placeholder/redacted is a fixture by
            // the estate's convention, not a leak.
            if self.skip_fixture_lines && super::super::fixtures::is_fixture_line(line) {
                continue;
            }

            // Check built-in patterns
            for cp in COMPILED_PATTERNS.iter() {
                if self.config.disabled_patterns.contains(&cp.def.id) || !cp.def.enabled {
                    continue;
                }

                if let Some(min_sev) = self.config.min_severity {
                    if cp.def.severity > min_sev {
                        continue;
                    }
                }

                if let Some(m) = cp.regex.find(line) {
                    let matched = m.as_str();

                    // Check allowlist
                    if self.config.allowlist.iter().any(|a| matched.contains(a)) {
                        continue;
                    }

                    let fingerprint =
                        Finding::generate_fingerprint(&cp.def.id, file_name, line_num + 1, matched);

                    // Check fingerprint allowlist
                    if self.config.allowlist_fingerprints.contains(&fingerprint) {
                        continue;
                    }

                    // Deduplicate
                    if seen_fingerprints.contains(&fingerprint) {
                        continue;
                    }
                    seen_fingerprints.insert(fingerprint.clone());

                    let finding = Finding {
                        id: Finding::generate_id(&fingerprint),
                        pattern_id: cp.def.id.clone(),
                        pattern_name: cp.def.name.clone(),
                        file: file_name.to_string(),
                        line: line_num + 1,
                        column: m.start() + 1,
                        masked_value: mask_secret(matched),
                        severity: cp.def.severity,
                        category: cp.def.category,
                        line_content: if self.config.include_line_content {
                            Some(truncate_line(line, self.config.max_line_length))
                        } else {
                            None
                        },
                        fingerprint,
                    };

                    if let Some(ref callback) = self.on_finding {
                        callback(&finding);
                    }

                    output.findings.push(finding);
                }
            }

            // Check custom patterns
            for cp in &self.custom_compiled {
                if !cp.def.enabled {
                    continue;
                }

                if let Some(min_sev) = self.config.min_severity {
                    if cp.def.severity > min_sev {
                        continue;
                    }
                }

                if let Some(m) = cp.regex.find(line) {
                    let matched = m.as_str();

                    if self.config.allowlist.iter().any(|a| matched.contains(a)) {
                        continue;
                    }

                    let fingerprint =
                        Finding::generate_fingerprint(&cp.def.id, file_name, line_num + 1, matched);

                    if self.config.allowlist_fingerprints.contains(&fingerprint) {
                        continue;
                    }

                    if seen_fingerprints.contains(&fingerprint) {
                        continue;
                    }
                    seen_fingerprints.insert(fingerprint.clone());

                    let finding = Finding {
                        id: Finding::generate_id(&fingerprint),
                        pattern_id: cp.def.id.clone(),
                        pattern_name: cp.def.name.clone(),
                        file: file_name.to_string(),
                        line: line_num + 1,
                        column: m.start() + 1,
                        masked_value: mask_secret(matched),
                        severity: cp.def.severity,
                        category: cp.def.category,
                        line_content: if self.config.include_line_content {
                            Some(truncate_line(line, self.config.max_line_length))
                        } else {
                            None
                        },
                        fingerprint,
                    };

                    if let Some(ref callback) = self.on_finding {
                        callback(&finding);
                    }

                    output.findings.push(finding);
                }
            }

            // Entropy detection
            if self.config.enable_entropy {
                if let Some(cap) = ASSIGNMENT_PATTERN.captures(line) {
                    if let Some(value) = cap.get(1) {
                        let val_str = value.as_str();

                        // Skip if already matched
                        let already_matched = output
                            .findings
                            .iter()
                            .any(|f| f.line == line_num + 1 && f.file == file_name);

                        if !already_matched
                            && is_high_entropy_secret(
                                val_str,
                                self.config.entropy_threshold,
                                self.config.entropy_min_length,
                            )
                        {
                            let fingerprint = Finding::generate_fingerprint(
                                "entropy-detection",
                                file_name,
                                line_num + 1,
                                val_str,
                            );

                            if !self.config.allowlist_fingerprints.contains(&fingerprint)
                                && !seen_fingerprints.contains(&fingerprint)
                            {
                                seen_fingerprints.insert(fingerprint.clone());

                                let finding = Finding {
                                    id: Finding::generate_id(&fingerprint),
                                    pattern_id: "entropy-detection".into(),
                                    pattern_name: "High-Entropy String".into(),
                                    file: file_name.to_string(),
                                    line: line_num + 1,
                                    column: value.start() + 1,
                                    masked_value: mask_secret(val_str),
                                    severity: Severity::Low,
                                    category: PatternCategory::Custom,
                                    line_content: if self.config.include_line_content {
                                        Some(truncate_line(line, self.config.max_line_length))
                                    } else {
                                        None
                                    },
                                    fingerprint,
                                };

                                if let Some(ref callback) = self.on_finding {
                                    callback(&finding);
                                }

                                output.findings.push(finding);
                            }
                        }
                    }
                }
            }
        }

        // Update stats
        output.stats.findings_count = output.findings.len();
        output.stats.duration_ms = start.elapsed().as_millis() as u64;

        for finding in &output.findings {
            *output
                .stats
                .by_severity
                .entry(finding.severity.to_string())
                .or_insert(0) += 1;
            *output
                .stats
                .by_category
                .entry(format!("{:?}", finding.category))
                .or_insert(0) += 1;
        }

        output
    }

    /// Scan a single file.
    pub fn scan_file(&self, path: impl AsRef<Path>) -> ScanOutput {
        let path = path.as_ref();
        let file_str = path.to_string_lossy();

        // Check file exclusions
        if self
            .config
            .exclude_files
            .iter()
            .any(|e| file_str.contains(e))
        {
            let mut output = ScanOutput::new();
            output.stats.files_skipped = 1;
            return output;
        }

        match std::fs::read_to_string(path) {
            Ok(content) => self.scan_str(&content, &file_str),
            Err(e) => {
                let mut output = ScanOutput::new();
                output.stats.files_skipped = 1;
                output.errors.push(ScanError::FileRead {
                    path: path.to_path_buf(),
                    message: e.to_string(),
                });
                output
            }
        }
    }

    /// Scan multiple files in parallel.
    pub fn scan_files(&self, paths: &[PathBuf]) -> ScanOutput {
        let start = Instant::now();

        let results: Vec<ScanOutput> = paths
            .par_iter()
            .filter(|p| p.is_file())
            .map(|path| self.scan_file(path))
            .collect();

        let mut output = ScanOutput::new();
        for result in results {
            output.merge(result);
        }

        output.stats.duration_ms = start.elapsed().as_millis() as u64;
        output.stats.pattern_version = PATTERN_VERSION.to_string();

        output
    }

    /// Scan paths (files or directories).
    pub fn scan_paths(&self, paths: &[impl AsRef<Path>]) -> ScanOutput {
        let mut all_files = Vec::new();

        for path in paths {
            let path = path.as_ref();
            if path.is_file() {
                all_files.push(path.to_path_buf());
            } else if path.is_dir() {
                for entry in walkdir::WalkDir::new(path)
                    .follow_links(false)
                    .into_iter()
                    .filter_map(|e| e.ok())
                    .filter(|e| e.file_type().is_file())
                {
                    all_files.push(entry.path().to_path_buf());
                }
            }
        }

        self.scan_files(&all_files)
    }
}
