// ---------- Project v2 GraphQL (snapshot-pinned) ----------
//
// Project v2 is GraphQL-only and the strings below are the contract with
// the live API: the pinned tests in `tests` fail on any drift.

/// List a project's items, paged.
pub const GHSYNC_ITEMS_QUERY: &str = r#"query GhsyncProjectItems($projectId: ID!, $cursor: String) {
  node(id: $projectId) {
    ... on ProjectV2 {
      items(first: 100, after: $cursor) {
        pageInfo {
          hasNextPage
          endCursor
        }
        nodes {
          id
          content {
            ... on Issue {
              number
              repository {
                name
              }
            }
          }
        }
      }
    }
  }
}"#;

/// Read the current value of one project item field.
///
/// Live-verified 2026-11-13: `ProjectV2Item` has no
/// `fieldValueByFieldId` — the value is read from the `fieldValues`
/// connection and matched on the field's node id, which each value
/// carries via the `field` selection (a `ProjectV2FieldConfiguration`
/// union: fragments only).
pub const GHSYNC_FIELD_VALUE_QUERY: &str = r#"query GhsyncFieldValue($itemId: ID!) {
  node(id: $itemId) {
    ... on ProjectV2Item {
      fieldValues(first: 100) {
        nodes {
          ... on ProjectV2ItemFieldSingleSelectValue {
            name
            field {
              ... on ProjectV2SingleSelectField {
                id
              }
            }
          }
          ... on ProjectV2ItemFieldTextValue {
            text
            field {
              ... on ProjectV2Field {
                id
              }
            }
          }
        }
      }
    }
  }
}"#;

/// Set a project item field value.
///
/// Live-verified 2026-11-13: the value is the `ProjectV2FieldValue`
/// input object (`{singleSelectOptionId | text | …}`) and the input
/// also requires `projectId`.
pub const GHSYNC_SET_FIELD_MUTATION: &str = r#"mutation GhsyncSetField($projectId: ID!, $itemId: ID!, $fieldId: ID!, $value: ProjectV2FieldValue!) {
  updateProjectV2ItemFieldValue(input: {projectId: $projectId, itemId: $itemId, fieldId: $fieldId, value: $value}) {
    projectV2Item {
      id
    }
  }
}"#;

/// Add an issue to a project by its node id.
pub const GHSYNC_ADD_ITEM_MUTATION: &str = r#"mutation GhsyncAddItem($projectId: ID!, $contentId: ID!) {
  addProjectV2ItemById(input: {projectId: $projectId, contentId: $contentId}) {
    item {
      id
    }
  }
}"#;
