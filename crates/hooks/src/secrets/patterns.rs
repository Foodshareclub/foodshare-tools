//! Built-in pattern definitions and their compiled cache.
//!
//! Fixture note (`t_e8d89df3)`: this module is pattern definitions, not
//! secrets. The hook's security scan skips this file by path (see
//! `fixtures.rs`).

use regex::Regex;

use super::types::{CompiledPattern, PatternCategory, PatternDef, Severity};

/// Built-in pattern definitions.
pub(crate) static BUILTIN_PATTERNS: std::sync::LazyLock<Vec<PatternDef>> =
    std::sync::LazyLock::new(|| {
        vec![
            // Cloud Providers
            PatternDef {
                id: "aws-access-key".into(),
                name: "AWS Access Key".into(),
                pattern: r"AKIA[0-9A-Z]{16}".into(),
                severity: Severity::Critical,
                category: PatternCategory::CloudProvider,
                description: "AWS Access Key ID".into(),
                enabled: true,
            },
            PatternDef {
                id: "aws-secret-key".into(),
                name: "AWS Secret Key".into(),
                pattern:
                    r#"(?i)aws[_\-]?secret[_\-]?access[_\-]?key\s*[=:]\s*["']?[A-Za-z0-9/+=]{40}"#
                        .into(),
                severity: Severity::Critical,
                category: PatternCategory::CloudProvider,
                description: "AWS Secret Access Key".into(),
                enabled: true,
            },
            PatternDef {
                id: "google-api-key".into(),
                name: "Google API Key".into(),
                pattern: r"AIza[0-9A-Za-z_-]{35}".into(),
                severity: Severity::High,
                category: PatternCategory::CloudProvider,
                description: "Google Cloud API Key".into(),
                enabled: true,
            },
            PatternDef {
                id: "firebase-url".into(),
                name: "Firebase URL".into(),
                pattern: r"https://[a-z0-9-]+\.firebaseio\.com".into(),
                severity: Severity::Medium,
                category: PatternCategory::CloudProvider,
                description: "Firebase Realtime Database URL".into(),
                enabled: true,
            },
            PatternDef {
                id: "heroku-api-key".into(),
                name: "Heroku API Key".into(),
                pattern: r"(?i)heroku[_-]?api[_-]?key\s*[=:]\s*[A-Fa-f0-9-]{36}".into(),
                severity: Severity::High,
                category: PatternCategory::CloudProvider,
                description: "Heroku API Key (UUID format)".into(),
                enabled: true,
            },
            // Source Control
            PatternDef {
                id: "github-token".into(),
                name: "GitHub Token".into(),
                pattern: r"gh[pousr]_[A-Za-z0-9_]{36,}".into(),
                severity: Severity::Critical,
                category: PatternCategory::SourceControl,
                description: "GitHub Personal Access Token or OAuth Token".into(),
                enabled: true,
            },
            PatternDef {
                id: "npm-token".into(),
                name: "NPM Token".into(),
                pattern: r"npm_[A-Za-z0-9]{36}".into(),
                severity: Severity::High,
                category: PatternCategory::PackageRegistry,
                description: "NPM Access Token".into(),
                enabled: true,
            },
            PatternDef {
                id: "pypi-token".into(),
                name: "PyPI Token".into(),
                pattern: r"pypi-[A-Za-z0-9_-]{50,}".into(),
                severity: Severity::High,
                category: PatternCategory::PackageRegistry,
                description: "PyPI API Token".into(),
                enabled: true,
            },
            // Database
            PatternDef {
                id: "database-url".into(),
                name: "Database URL".into(),
                pattern: r"(?i)(postgres|mysql|mongodb)://[^:]+:[^@]+@".into(),
                severity: Severity::Critical,
                category: PatternCategory::Database,
                description: "Database connection string with credentials".into(),
                enabled: true,
            },
            PatternDef {
                id: "supabase-key".into(),
                name: "Supabase Service Key".into(),
                pattern: r"eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+"
                    .into(),
                severity: Severity::Critical,
                category: PatternCategory::Database,
                description: "Supabase service role JWT (anon keys are also matched)".into(),
                enabled: true,
            },
            // Payment
            PatternDef {
                id: "stripe-secret-key".into(),
                name: "Stripe Secret Key".into(),
                pattern: r"sk_(live|test)_[A-Za-z0-9]{24,}".into(),
                severity: Severity::Critical,
                category: PatternCategory::Payment,
                description: "Stripe Secret API Key".into(),
                enabled: true,
            },
            // Communication
            PatternDef {
                id: "slack-webhook".into(),
                name: "Slack Webhook".into(),
                pattern: r"https://hooks\.slack\.com/services/T[A-Z0-9]+/B[A-Z0-9]+/[A-Za-z0-9]+"
                    .into(),
                severity: Severity::Medium,
                category: PatternCategory::Communication,
                description: "Slack Incoming Webhook URL".into(),
                enabled: true,
            },
            PatternDef {
                id: "discord-webhook".into(),
                name: "Discord Webhook".into(),
                pattern: r"https://discord(app)?\.com/api/webhooks/\d+/[A-Za-z0-9_-]+".into(),
                severity: Severity::Medium,
                category: PatternCategory::Communication,
                description: "Discord Webhook URL".into(),
                enabled: true,
            },
            PatternDef {
                id: "standardwebhooks-secret".into(),
                name: "Standard Webhooks Signing Secret".into(),
                // The secret format the Standard Webhooks specification issues:
                // the `whsec_` prefix and a long opaque body. A repository that
                // pastes one into a comment, a runbook or an env template is
                // pasting a live signing key.
                //
                // The length is the filter. The specification's body is 32
                // base62 characters, and the base64 form the estate uses is
                // longer, so a floor of 32 catches both. It also keeps the
                // placeholders out: `whsec_xxxxx` and `whsec_your_secret_here`
                // are documentation, and a guard that flags documentation is a
                // guard that gets switched off.
                pattern: r"whsec_[A-Za-z0-9+/=_\-]{32,}".into(),
                severity: Severity::Critical,
                category: PatternCategory::Communication,
                description: "Standard Webhooks signing secret (whsec_ prefix)".into(),
                enabled: true,
            },
            PatternDef {
                id: "twilio-auth-token".into(),
                name: "Twilio Auth Token".into(),
                pattern: r#"(?i)twilio[_\-]?(auth[_\-]?)?token\s*[=:]\s*["']?[a-f0-9]{32}"#.into(),
                severity: Severity::High,
                category: PatternCategory::Communication,
                description: "Twilio Auth Token".into(),
                enabled: true,
            },
            // Email
            PatternDef {
                id: "sendgrid-api-key".into(),
                name: "SendGrid API Key".into(),
                pattern: r"SG\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{43}".into(),
                severity: Severity::High,
                category: PatternCategory::Email,
                description: "SendGrid API Key".into(),
                enabled: true,
            },
            // Authentication
            PatternDef {
                id: "private-key".into(),
                name: "Private Key".into(),
                pattern: r"-----BEGIN (RSA |EC |DSA |OPENSSH )?PRIVATE KEY-----".into(),
                severity: Severity::Critical,
                category: PatternCategory::Cryptography,
                description: "PEM-encoded private key".into(),
                enabled: true,
            },
            PatternDef {
                id: "password-assignment".into(),
                name: "Password Assignment".into(),
                pattern: r#"(?i)(password|passwd|pwd)\s*[=:]\s*["'][^"']{8,}["']"#.into(),
                severity: Severity::High,
                category: PatternCategory::Authentication,
                description: "Hardcoded password in assignment".into(),
                enabled: true,
            },
            PatternDef {
                id: "generic-api-key".into(),
                name: "Generic API Key".into(),
                pattern: r#"(?i)(api[_\-]?key|apikey)\s*[=:]\s*["']?[A-Za-z0-9_\-]{20,}"#.into(),
                severity: Severity::Medium,
                category: PatternCategory::Authentication,
                description: "Generic API key pattern".into(),
                enabled: true,
            },
            // Debug (lower severity)
            PatternDef {
                id: "debug-print".into(),
                name: "Debug Print".into(),
                pattern: r#"(?i)(console\.log|print|NSLog|debugPrint)\s*\(\s*["'].*password.*["']"#
                    .into(),
                severity: Severity::Low,
                category: PatternCategory::Debug,
                description: "Debug statement containing password".into(),
                enabled: true,
            },
        ]
    });

/// Get all built-in pattern definitions.
#[must_use]
pub fn builtin_patterns() -> &'static [PatternDef] {
    &BUILTIN_PATTERNS
}

/// Compiled patterns cache for performance.
pub(super) static COMPILED_PATTERNS: std::sync::LazyLock<Vec<CompiledPattern>> =
    std::sync::LazyLock::new(|| {
        BUILTIN_PATTERNS
            .iter()
            .filter_map(|def| {
                Regex::new(&def.pattern).ok().map(|regex| CompiledPattern {
                    def: def.clone(),
                    regex,
                })
            })
            .collect()
    });
