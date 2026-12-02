/// A repo's discussion categories. The enabled flag is NOT part of this
/// query: `hasDiscussions` does not exist on Repository (live-verified)
/// and comes from REST `GET /repos/{org}/{repo}` instead. The connection
/// requires `first` (a bare selection returns a null repository,
/// live-verified).
pub const GHSYNC_DISCUSSIONS_QUERY: &str = r#"query GhsyncDiscussions($owner: String!, $name: String!) {
  repository(owner: $owner, name: $name) {
    id
    discussionCategories(first: 100) {
      nodes {
        id
        name
      }
    }
  }
}"#;

/// List a repo's discussions. The `category`/`label` arguments do not
/// exist on `Repository.discussions` (live-verified), so the query pulls
/// the first page and the caller filters on the selected category and
/// label names.
pub const GHSYNC_DISCUSSION_LIST_QUERY: &str = r#"query GhsyncDiscussionList($owner: String!, $name: String!) {
  repository(owner: $owner, name: $name) {
    discussions(first: 100) {
      nodes {
        id
        number
        title
        body
        author {
          login
        }
        category {
          id
          name
        }
        labels(first: 20) {
          nodes {
            id
            name
          }
        }
        comments(first: 100) {
          nodes {
            body
          }
        }
      }
    }
  }
}"#;

/// Create a discussion in an existing category. `addDiscussion` does not
/// exist (live-verified); categories themselves cannot be created via
/// API, so the category must pre-exist.
pub const GHSYNC_CREATE_DISCUSSION_MUTATION: &str = r#"mutation GhsyncCreateDiscussion($repositoryId: ID!, $categoryId: ID!, $title: String!, $body: String!) {
  createDiscussion(input: {repositoryId: $repositoryId, categoryId: $categoryId, title: $title, body: $body}) {
    discussion {
      id
      number
      title
    }
  }
}"#;

/// Add a comment to a discussion.
pub const GHSYNC_DISCUSSION_COMMENT_MUTATION: &str = r#"mutation GhsyncDiscussionComment($discussionId: ID!, $body: String!) {
  addDiscussionComment(input: {discussionId: $discussionId, body: $body}) {
    comment {
      id
    }
  }
}"#;

/// Remove a label from a discussion. `removeDiscussionLabel` does not
/// exist (live-verified); label operations on a discussion go through
/// the shared labelable mutations (verified live: the repo's issue
/// labels attach to discussions through this path).
pub const GHSYNC_REMOVE_DISCUSSION_LABEL_MUTATION: &str = r#"mutation GhsyncRemoveDiscussionLabel($labelableId: ID!, $labelIds: [ID!]!) {
  removeLabelsFromLabelable(input: {labelableId: $labelableId, labelIds: $labelIds}) {
    clientMutationId
  }
}"#;
