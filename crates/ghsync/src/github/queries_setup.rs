// ---------- setup GraphQL (snapshot-pinned) ----------

/// List the org's projects (paginated). GitHub's GraphQL has no
/// `projectV2ByName`; the org has few boards, so setup pages through and
/// matches the title itself.
pub const GHSYNC_LIST_PROJECTS_QUERY: &str = r#"query GhsyncListProjects($org: String!, $cursor: String) {
  organization(login: $org) {
    id
    projectsV2(first: 100, after: $cursor) {
      nodes {
        id
        title
        number
      }
      pageInfo {
        hasNextPage
        endCursor
      }
    }
  }
}"#;

/// Create the org project (org-wide content).
pub const GHSYNC_CREATE_PROJECT_MUTATION: &str = r#"mutation GhsyncCreateProject($input: CreateProjectV2Input!) {
  createProjectV2(input: $input) {
    projectV2 {
      id
      title
    }
  }
}"#;

/// List a project's fields with their single-select options.
///
/// Live-verified 2026-11-13: `fields.nodes` is the
/// `ProjectV2FieldConfiguration` union — selections are fragments only.
/// Text/number fields are the `ProjectV2Field` object; single-selects
/// are `ProjectV2SingleSelectField` (the old
/// `ProjectV2FieldSingleSelect` name does not exist).
pub const GHSYNC_FIELDS_QUERY: &str = r#"query GhsyncProjectFields($projectId: ID!) {
  node(id: $projectId) {
    ... on ProjectV2 {
      fields(first: 100) {
        nodes {
          ... on ProjectV2Field {
            id
            name
          }
          ... on ProjectV2SingleSelectField {
            id
            name
            options {
              id
              name
            }
          }
        }
      }
    }
  }
}"#;

/// Create a single-select field, with its options.
///
/// Live-verified 2026-11-13: there is no separate option-create
/// mutation — options ride on the field create, each as a
/// `ProjectV2SingleSelectFieldOptionInput` (name + color + description
/// all required). The payload field is `projectV2Field` (a union:
/// fragments only).
pub const GHSYNC_CREATE_SINGLE_SELECT_MUTATION: &str = r#"mutation GhsyncCreateSingleSelect($projectId: ID!, $name: String!, $options: [ProjectV2SingleSelectFieldOptionInput!]!) {
  createProjectV2Field(input: {projectId: $projectId, dataType: SINGLE_SELECT, name: $name, singleSelectOptions: $options}) {
    projectV2Field {
      ... on ProjectV2SingleSelectField {
        id
      }
    }
  }
}"#;

/// Create a text field.
pub const GHSYNC_CREATE_TEXT_FIELD_MUTATION: &str = r#"mutation GhsyncCreateTextField($projectId: ID!, $name: String!) {
  createProjectV2Field(input: {projectId: $projectId, dataType: TEXT, name: $name, singleSelectOptions: []}) {
    projectV2Field {
      ... on ProjectV2Field {
        id
      }
    }
  }
}"#;

/// Replace a single-select field's options with the given FULL list.
///
/// Live-verified 2026-11-13: options cannot be added individually — the
/// update carries the whole list; existing options keep their ids (items
/// in the project reference them), new ones are appended without.
pub const GHSYNC_SET_FIELD_OPTIONS_MUTATION: &str = r#"mutation GhsyncSetFieldOptions($fieldId: ID!, $options: [ProjectV2SingleSelectFieldOptionInput!]!) {
  updateProjectV2Field(input: {fieldId: $fieldId, singleSelectOptions: $options}) {
    projectV2Field {
      ... on ProjectV2SingleSelectField {
        id
      }
    }
  }
}"#;

/// List a project's views.
pub const GHSYNC_VIEWS_QUERY: &str = r#"query GhsyncProjectViews($projectId: ID!) {
  node(id: $projectId) {
    ... on ProjectV2 {
      views(first: 100) {
        nodes {
          id
          name
        }
      }
    }
  }
}"#;

/// Create the kanban "Board" view.
///
/// Live-verified 2026-11-13: the view input takes `name` (not
/// `viewName`) and a `layout` enum — the live schema has no KANBAN
/// view type; BOARD_LAYOUT is the board grid. The payload field is
/// `projectV2View`.
pub const GHSYNC_CREATE_KANBAN_VIEW_MUTATION: &str = r#"mutation GhsyncCreateKanbanView($projectId: ID!, $name: String!) {
  createProjectV2View(input: {projectId: $projectId, name: $name, layout: BOARD_LAYOUT, configuration: {visibleFieldIds: []}}) {
    projectV2View {
      id
    }
  }
}"#;

/// Create the "Phases" view over the Phase field.
///
/// Live-verified 2026-11-13: there is no PHASES layout in the live
/// schema, and "Roadmap views do not support visible fields" — so the
/// Phases view is a plain ROADMAP_LAYOUT with no configuration.
pub const GHSYNC_CREATE_PHASES_VIEW_MUTATION: &str = r#"mutation GhsyncCreatePhasesView($projectId: ID!, $name: String!) {
  createProjectV2View(input: {projectId: $projectId, name: $name, layout: ROADMAP_LAYOUT}) {
    projectV2View {
      id
    }
  }
}"#;
