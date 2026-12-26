//! Writing the discovered ids back into the config.

use crate::config::Config;

use super::types::SetupReport;

/// Copy the discovered ids into the config so the next `Config::load`
/// sees them (the caller saves the config afterwards).
pub fn apply_report_to_config(cfg: &mut Config, report: &SetupReport) {
    if let Some(p) = cfg.project.as_mut() {
        p.project_id.clone_from(&report.project_id);
        p.status_field.clone_from(&report.status_field);
        p.assignee_field.clone_from(&report.assignee_field);
        p.phase_field.clone_from(&report.phase_field);
        p.status_option_ids.clone_from(&report.status_option_ids);
        p.phase_option_ids.clone_from(&report.phase_option_ids);
    }
    for (repo, enabled, labels) in &report.discussion_flags {
        if let Some(r) = cfg.repos.iter_mut().find(|r| &r.name == repo) {
            r.discussions_enabled = *enabled;
            r.discussion_labels_enabled = *labels;
        }
    }
}
