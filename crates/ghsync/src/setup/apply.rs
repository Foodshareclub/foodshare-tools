//! Writing the discovered ids back into the config.

use crate::config::Config;

use super::types::SetupReport;

/// Copy the discovered ids into the config so the next `Config::load`
/// sees them (the caller saves the config afterwards).
pub fn apply_report_to_config(cfg: &mut Config, report: &SetupReport) {
    if let Some(p) = cfg.project.as_mut() {
        p.project_id = report.project_id.clone();
        p.status_field = report.status_field.clone();
        p.assignee_field = report.assignee_field.clone();
        p.phase_field = report.phase_field.clone();
        p.status_option_ids = report.status_option_ids.clone();
        p.phase_option_ids = report.phase_option_ids.clone();
    }
    for (repo, enabled, labels) in &report.discussion_flags {
        if let Some(r) = cfg.repos.iter_mut().find(|r| &r.name == repo) {
            r.discussions_enabled = *enabled;
            r.discussion_labels_enabled = *labels;
        }
    }
}
