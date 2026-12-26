//! The GitHub seam: what ghsync can do to the org.
//!
//! [`GitHub`] is the interface for both the REST endpoints (issues,
//! milestones, comments) and the GraphQL endpoint (Project v2,
//! discussions). [`RealGitHub`] implements it over `reqwest`;
//! [`crate::fakes::FakeGitHub`] is the in-memory stand-in used by the
//! tests.
//!
//! The request surface is built from pure path builders, which are
//! snapshot-tested here; the live wire format is exercised in the E2E.

mod client;
mod github_trait;
mod impl_discussions;
mod impl_github;
mod impl_graphql;
mod impl_issues;
mod impl_rest_repo;
mod paths;
mod queries_discussions;
mod queries_project;
mod queries_setup;
mod types;

pub use client::RealGitHub;
pub use github_trait::GitHub;
pub use paths::{
    path_check_runs, path_graphql, path_issue, path_issue_comments, path_issues,
    path_issues_labeled, path_labels, path_milestones, path_pull, path_repo,
};
pub use queries_discussions::{
    GHSYNC_CREATE_DISCUSSION_MUTATION, GHSYNC_DISCUSSION_COMMENT_MUTATION,
    GHSYNC_DISCUSSION_LIST_QUERY, GHSYNC_DISCUSSIONS_QUERY,
    GHSYNC_REMOVE_DISCUSSION_LABEL_MUTATION,
};
pub use queries_project::{
    GHSYNC_ADD_ITEM_MUTATION, GHSYNC_FIELD_VALUE_QUERY, GHSYNC_ITEMS_QUERY,
    GHSYNC_SET_FIELD_MUTATION,
};
pub use queries_setup::{
    GHSYNC_CREATE_KANBAN_VIEW_MUTATION, GHSYNC_CREATE_PHASES_VIEW_MUTATION,
    GHSYNC_CREATE_PROJECT_MUTATION, GHSYNC_CREATE_SINGLE_SELECT_MUTATION,
    GHSYNC_CREATE_TEXT_FIELD_MUTATION, GHSYNC_FIELDS_QUERY, GHSYNC_LIST_PROJECTS_QUERY,
    GHSYNC_SET_FIELD_OPTIONS_MUTATION, GHSYNC_VIEWS_QUERY,
};
pub use types::{
    CheckRun, Comment, Discussion, DiscussionLabel, GitHubError, Issue, Milestone, Pull,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::too_many_lines)]
    /// The Project v2 strings are the contract with the live API; pin the
    /// load-bearing parts so any drift fails CI, not the live run.
    #[test]
    fn project_graphql_strings_are_pinned() {
        assert!(
            GHSYNC_ITEMS_QUERY
                .contains("query GhsyncProjectItems($projectId: ID!, $cursor: String)")
        );
        assert!(GHSYNC_ITEMS_QUERY.contains("items(first: 100, after: $cursor)"));
        assert!(GHSYNC_ITEMS_QUERY.contains("... on ProjectV2 {"));
        assert!(GHSYNC_ITEMS_QUERY.contains("... on Issue {"));
        assert!(GHSYNC_ITEMS_QUERY.contains("number"));
        assert!(GHSYNC_ITEMS_QUERY.contains("repository {"));
        // `Issue.nodeId` does not exist in the live schema (live-verified
        // 2026-11-13) and the item→issue match uses number + repo name,
        // so the node id is not selected.
        assert!(!GHSYNC_ITEMS_QUERY.contains("nodeId"));

        // `ProjectV2Item` has no `fieldValueByFieldId` in the live schema
        // (live-verified 2026-11-13): the value is read from the
        // `fieldValues` connection and matched on the field's node id,
        // which each value carries via the `field` selection.
        assert!(GHSYNC_FIELD_VALUE_QUERY.contains("query GhsyncFieldValue($itemId: ID!)"));
        assert!(GHSYNC_FIELD_VALUE_QUERY.contains("... on ProjectV2Item {"));
        assert!(GHSYNC_FIELD_VALUE_QUERY.contains("fieldValues(first: 100)"));
        assert!(GHSYNC_FIELD_VALUE_QUERY.contains("ProjectV2ItemFieldSingleSelectValue"));
        assert!(GHSYNC_FIELD_VALUE_QUERY.contains("ProjectV2ItemFieldTextValue"));
        assert!(GHSYNC_FIELD_VALUE_QUERY.contains("... on ProjectV2SingleSelectField {"));
        assert!(GHSYNC_FIELD_VALUE_QUERY.contains("... on ProjectV2Field {"));
        assert!(!GHSYNC_FIELD_VALUE_QUERY.contains("fieldValueByFieldId"));

        // Live-verified 2026-11-13: the value is the `ProjectV2FieldValue`
        // input object ({singleSelectOptionId | text | …}) and the input
        // also requires projectId. `ProjectV2ItemFieldItemValueUpdate` is
        // not a defined input type.
        assert!(GHSYNC_SET_FIELD_MUTATION.contains(
            "mutation GhsyncSetField($projectId: ID!, $itemId: ID!, $fieldId: ID!, $value: ProjectV2FieldValue!)"
        ));
        assert!(GHSYNC_SET_FIELD_MUTATION.contains(
            "updateProjectV2ItemFieldValue(input: {projectId: $projectId, itemId: $itemId, fieldId: $fieldId, value: $value})"
        ));
        assert!(!GHSYNC_SET_FIELD_MUTATION.contains("ProjectV2ItemFieldItemValueUpdate"));

        assert!(
            GHSYNC_ADD_ITEM_MUTATION
                .contains("mutation GhsyncAddItem($projectId: ID!, $contentId: ID!)")
        );
        assert!(GHSYNC_ADD_ITEM_MUTATION.contains(
            "addProjectV2ItemById(input: {projectId: $projectId, contentId: $contentId})"
        ));

        assert!(
            GHSYNC_LIST_PROJECTS_QUERY
                .contains("query GhsyncListProjects($org: String!, $cursor: String)")
        );
        assert!(GHSYNC_LIST_PROJECTS_QUERY.contains("projectsV2(first: 100, after: $cursor)"));
        // The org node id is selected in the same call: CreateProjectV2Input
        // requires ownerId (live-verified 2026-11-12), and there is no
        // extra API call for it.
        assert!(GHSYNC_LIST_PROJECTS_QUERY.contains(
            "organization(login: $org) {\n    id\n    projectsV2(first: 100, after: $cursor)"
        ));

        assert!(
            GHSYNC_CREATE_PROJECT_MUTATION
                .contains("mutation GhsyncCreateProject($input: CreateProjectV2Input!)")
        );
        // The payload field is `projectV2` (live-verified 2026-11-12:
        // `Field 'project' doesn't exist on type 'CreateProjectV2Payload'`).
        assert!(GHSYNC_CREATE_PROJECT_MUTATION.contains(
            "createProjectV2(input: $input) {\n    projectV2 {\n      id\n      title\n    }"
        ));

        // `fields.nodes` is the `ProjectV2FieldConfiguration` union in the
        // live schema — id/name cannot be selected directly on it
        // (live-verified 2026-11-13). Text/number fields are the
        // `ProjectV2Field` object; single-selects are
        // `ProjectV2SingleSelectField` (the old
        // `ProjectV2FieldSingleSelect` name does not exist).
        assert!(GHSYNC_FIELDS_QUERY.contains("query GhsyncProjectFields($projectId: ID!)"));
        assert!(GHSYNC_FIELDS_QUERY.contains("fields(first: 100)"));
        assert!(GHSYNC_FIELDS_QUERY.contains("... on ProjectV2Field {"));
        assert!(GHSYNC_FIELDS_QUERY.contains("... on ProjectV2SingleSelectField {"));
        assert!(GHSYNC_FIELDS_QUERY.contains("options {"));
        assert!(!GHSYNC_FIELDS_QUERY.contains("... on ProjectV2FieldSingleSelect {"));

        // Live-verified 2026-11-13: options are created WITH the field —
        // there is no separate option-create mutation in the live schema
        // — and each option input requires name, color and description.
        // The payload field is `projectV2Field` (a union: fragments only).
        assert!(GHSYNC_CREATE_SINGLE_SELECT_MUTATION.contains(
            "mutation GhsyncCreateSingleSelect($projectId: ID!, $name: String!, $options: [ProjectV2SingleSelectFieldOptionInput!]!)"
        ));
        assert!(GHSYNC_CREATE_SINGLE_SELECT_MUTATION.contains(
            "createProjectV2Field(input: {projectId: $projectId, dataType: SINGLE_SELECT, name: $name, singleSelectOptions: $options})"
        ));
        assert!(GHSYNC_CREATE_SINGLE_SELECT_MUTATION.contains("projectV2Field {"));
        assert!(
            GHSYNC_CREATE_SINGLE_SELECT_MUTATION.contains("... on ProjectV2SingleSelectField {")
        );

        assert!(
            GHSYNC_CREATE_TEXT_FIELD_MUTATION
                .contains("mutation GhsyncCreateTextField($projectId: ID!, $name: String!)")
        );
        assert!(GHSYNC_CREATE_TEXT_FIELD_MUTATION.contains(
            "createProjectV2Field(input: {projectId: $projectId, dataType: TEXT, name: $name, singleSelectOptions: []})"
        ));
        assert!(GHSYNC_CREATE_TEXT_FIELD_MUTATION.contains("projectV2Field {"));
        assert!(GHSYNC_CREATE_TEXT_FIELD_MUTATION.contains("... on ProjectV2Field {"));

        // Adding missing options to an existing field is a
        // `updateProjectV2Field` with the FULL option list (existing
        // options keep their ids); live-verified 2026-11-13.
        assert!(GHSYNC_SET_FIELD_OPTIONS_MUTATION.contains(
            "mutation GhsyncSetFieldOptions($fieldId: ID!, $options: [ProjectV2SingleSelectFieldOptionInput!]!)"
        ));
        assert!(GHSYNC_SET_FIELD_OPTIONS_MUTATION.contains(
            "updateProjectV2Field(input: {fieldId: $fieldId, singleSelectOptions: $options})"
        ));
        assert!(GHSYNC_SET_FIELD_OPTIONS_MUTATION.contains("projectV2Field {"));

        assert!(GHSYNC_VIEWS_QUERY.contains("query GhsyncProjectViews($projectId: ID!)"));
        assert!(GHSYNC_VIEWS_QUERY.contains("views(first: 100)"));

        // Live-verified 2026-11-13: the view input takes `name` (not
        // `viewName`) and a `layout` enum — the live schema has no
        // KANBAN/PHASES view types; BOARD_LAYOUT is the board grid and
        // ROADMAP_LAYOUT the closest to the old PHASES view (grouped by
        // the Phase field via visibleFieldIds, a list). The payload field
        // is `projectV2View`.
        assert!(
            GHSYNC_CREATE_KANBAN_VIEW_MUTATION
                .contains("mutation GhsyncCreateKanbanView($projectId: ID!, $name: String!)")
        );
        assert!(GHSYNC_CREATE_KANBAN_VIEW_MUTATION.contains(
            "createProjectV2View(input: {projectId: $projectId, name: $name, layout: BOARD_LAYOUT, configuration: {visibleFieldIds: []}})"
        ));
        assert!(GHSYNC_CREATE_KANBAN_VIEW_MUTATION.contains("projectV2View {"));
        assert!(
            GHSYNC_CREATE_PHASES_VIEW_MUTATION
                .contains("mutation GhsyncCreatePhasesView($projectId: ID!, $name: String!)")
        );
        assert!(GHSYNC_CREATE_PHASES_VIEW_MUTATION.contains(
            "createProjectV2View(input: {projectId: $projectId, name: $name, layout: ROADMAP_LAYOUT})"
        ));
        assert!(GHSYNC_CREATE_PHASES_VIEW_MUTATION.contains("projectV2View {"));
        assert!(!GHSYNC_CREATE_KANBAN_VIEW_MUTATION.contains("viewType"));
        assert!(!GHSYNC_CREATE_PHASES_VIEW_MUTATION.contains("viewType"));
        // Live-verified 2026-11-13: "Roadmap views do not support visible
        // fields" — the Phases view is a plain ROADMAP_LAYOUT with no
        // configuration (the grouped board grid is the Board view).
        assert!(!GHSYNC_CREATE_PHASES_VIEW_MUTATION.contains("visibleFieldIds"));

        assert!(
            GHSYNC_DISCUSSIONS_QUERY
                .contains("query GhsyncDiscussions($owner: String!, $name: String!)")
        );
        // `hasDiscussions` does not exist on Repository (live-verified);
        // the enabled flag comes from REST `GET /repos/{org}/{repo}`.
        assert!(!GHSYNC_DISCUSSIONS_QUERY.contains("hasDiscussions"));
        // The connection requires `first` (a bare selection returns a
        // null repository, live-verified).
        assert!(GHSYNC_DISCUSSIONS_QUERY.contains("discussionCategories(first: 100) {"));

        // `addDiscussionCategory` does not exist (live-verified);
        // categories are pre-existing and setup only verifies the feed
        // category among them.
        assert!(!GHSYNC_DISCUSSIONS_QUERY.contains("addDiscussionCategory"));

        assert!(
            GHSYNC_DISCUSSION_LIST_QUERY
                .contains("query GhsyncDiscussionList($owner: String!, $name: String!)")
        );
        // The `category`/`label` arguments do not exist (live-verified);
        // filtering happens client-side on the selected category/labels.
        assert!(!GHSYNC_DISCUSSION_LIST_QUERY.contains("$category"));
        assert!(!GHSYNC_DISCUSSION_LIST_QUERY.contains("$label"));
        assert!(GHSYNC_DISCUSSION_LIST_QUERY.contains("discussions(first: 100) {"));
        assert!(GHSYNC_DISCUSSION_LIST_QUERY.contains("category {"));
        assert!(GHSYNC_DISCUSSION_LIST_QUERY.contains("labels(first: 20) {"));
        assert!(GHSYNC_DISCUSSION_LIST_QUERY.contains("comments(first: 100) {"));

        assert!(GHSYNC_CREATE_DISCUSSION_MUTATION.contains(
            "mutation GhsyncCreateDiscussion($repositoryId: ID!, $categoryId: ID!, $title: String!, $body: String!)"
        ));
        // The mutation is `createDiscussion` (`addDiscussion` does not
        // exist, live-verified).
        assert!(GHSYNC_CREATE_DISCUSSION_MUTATION.contains(
            "createDiscussion(input: {repositoryId: $repositoryId, categoryId: $categoryId, title: $title, body: $body})"
        ));
        assert!(!GHSYNC_CREATE_DISCUSSION_MUTATION.contains("addDiscussion("));

        assert!(
            GHSYNC_DISCUSSION_COMMENT_MUTATION
                .contains("mutation GhsyncDiscussionComment($discussionId: ID!, $body: String!)")
        );
        assert!(
            GHSYNC_DISCUSSION_COMMENT_MUTATION.contains(
                "addDiscussionComment(input: {discussionId: $discussionId, body: $body})"
            )
        );

        // `removeDiscussionLabel` does not exist (live-verified); label
        // removal on a discussion goes through the shared
        // `removeLabelsFromLabelable` (verified live on foodshare-web).
        assert!(GHSYNC_REMOVE_DISCUSSION_LABEL_MUTATION.contains(
            "mutation GhsyncRemoveDiscussionLabel($labelableId: ID!, $labelIds: [ID!]!)"
        ));
        assert!(GHSYNC_REMOVE_DISCUSSION_LABEL_MUTATION.contains(
            "removeLabelsFromLabelable(input: {labelableId: $labelableId, labelIds: $labelIds})"
        ));
        assert!(!GHSYNC_REMOVE_DISCUSSION_LABEL_MUTATION.contains("removeDiscussionLabel"));
    }
}
