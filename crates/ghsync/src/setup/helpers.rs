//! The private helpers `run_setup` leans on.

use std::collections::BTreeMap;

use crate::github::{
    GHSYNC_CREATE_SINGLE_SELECT_MUTATION, GHSYNC_SET_FIELD_OPTIONS_MUTATION, GitHub, GitHubError,
};

use super::types::SetupError;

/// One field from a fields read: (field id, option id -> option name).
pub(crate) type FieldEntry = (String, Vec<(String, String)>);
/// Fields indexed by id or by name (the config's field entry is a name
/// pre-setup and an id after a run's write-back).
pub(crate) type FieldIndex = BTreeMap<String, FieldEntry>;

/// The live id shapes of the two custom project field kinds
/// (text / single-select), live-verified 2026-11-13.
fn is_field_id(value: &str) -> bool {
    value.starts_with("PVTF_") || value.starts_with("PVTSSF_")
}
/// Resolve one configured field entry against a fields read.
///
/// Pre-setup the entry holds the field's NAME (the provisioning
/// default); after a run's write-back it holds the field's ID. An
/// id-shaped value resolves by id only — if the id is gone (the board
/// changed out from under the config) the run fails loudly instead of
/// creating a field named after the id. That silent create is how the
/// ghost chain on the Foodshare Board started: each re-run adopted — or
/// created — the field named after the previous revision's id.
pub(crate) fn resolve_field(
    wanted: &str,
    by_id: &FieldIndex,
    by_name: &FieldIndex,
) -> Result<Option<FieldEntry>, SetupError> {
    if is_field_id(wanted) {
        return by_id
            .get(wanted)
            .cloned()
            .map(Some)
            .ok_or_else(|| {
                SetupError::Config(format!(
                    "configured field id {wanted} does not exist in the project — the board changed out from under the config; inspect the board, then re-run setup (do not re-create the field by name)"
                ))
            });
    }
    Ok(by_name.get(wanted).cloned())
}
/// Ensure a single-select field exists with all the wanted options;
/// returns the field id.
///
/// Live-verified 2026-11-13: there is no per-option mutation — options
/// ride on the field create, and a field missing options is updated once
/// with the FULL merged list (existing options keep their ids, which
/// items in the project reference). Option ids are collected by the
/// caller from a final fields read.
pub(crate) async fn ensure_single_select(
    gh: &mut impl GitHub,
    project_id: &str,
    name: &str,
    option_names: &[String],
    existing: Option<(String, Vec<(String, String)>)>,
) -> Result<String, GitHubError> {
    match existing {
        Some((field_id, existing_options)) => {
            let missing: Vec<&String> = option_names
                .iter()
                .filter(|want| !existing_options.iter().any(|(_, n)| n == *want))
                .collect();
            if missing.is_empty() {
                return Ok(field_id);
            }
            // Merged list: existing options first (ids preserved), then
            // the new ones.
            let options: Vec<serde_json::Value> = existing_options
                .iter()
                .map(|(id, n)| option_input(Some(id), n))
                .chain(missing.iter().map(|n| option_input(None, n)))
                .collect();
            gh.graphql(
                GHSYNC_SET_FIELD_OPTIONS_MUTATION,
                serde_json::json!({ "fieldId": field_id, "options": options }),
            )
            .await?;
            Ok(field_id)
        }
        None => {
            let options: Vec<serde_json::Value> =
                option_names.iter().map(|n| option_input(None, n)).collect();
            let data = gh
                .graphql(
                    GHSYNC_CREATE_SINGLE_SELECT_MUTATION,
                    serde_json::json!({
                        "projectId": project_id,
                        "name": name,
                        "options": options
                    }),
                )
                .await?;
            data.pointer("/createProjectV2Field/projectV2Field/id")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .ok_or_else(|| GitHubError::Io(format!("createProjectV2Field({name}): missing id")))
        }
    }
}

/// One option input. The live `ProjectV2SingleSelectFieldOptionInput`
/// requires name, color and description (live-verified 2026-11-13); an
/// existing option keeps its id.
fn option_input(id: Option<&str>, name: &str) -> serde_json::Value {
    let mut v = serde_json::json!({
        "name": name,
        "color": option_color(name),
        "description": ""
    });
    if let Some(id) = id {
        v["id"] = serde_json::json!(id);
    }
    v
}

/// Cosmetic board column colors; the enum values are live-verified
/// (GRAY/BLUE/RED/GREEN).
fn option_color(name: &str) -> &'static str {
    match name {
        "In progress" => "BLUE",
        "Blocked" => "RED",
        "Done" => "GREEN",
        _ => "GRAY",
    }
}

/// Option label -> option id for one field, from a fields-read
/// response. Matched by the field's ID: a ghost field is NAMED after a
/// field id, so a name match would collect the ghost's options.
pub(crate) fn option_ids_from(
    data: &serde_json::Value,
    field_id: &str,
) -> BTreeMap<String, String> {
    data.pointer("/node/fields/nodes")
        .and_then(|n| n.as_array())
        .map(|nodes| {
            nodes
                .iter()
                .find(|n| n.get("id").and_then(|v| v.as_str()) == Some(field_id))
                .and_then(|n| n.get("options").and_then(|o| o.as_array()))
                .map(|arr| {
                    arr.iter()
                        .filter_map(|o| {
                            Some((
                                o.get("name")?.as_str()?.to_string(),
                                o.get("id")?.as_str()?.to_string(),
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default()
}
