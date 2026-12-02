# ghsync github module layout

The GitHub seam for ghsync (`crates/ghsync/src/github/`) replaced the
~1746-line `github.rs` monolith (t_24ffea99). No behavior change: the
public surface (`GitHub`, `RealGitHub`, types, path builders, GraphQL
strings) re-exports through `mod.rs` exactly as it did from the file.

## Why a directory

The single file mixed four concerns: pure request-surface construction
(paths / pinned GraphQL strings), the client scaffold (`RealGitHub`,
header construction, response plumbing), the trait definition, and the
27 concrete REST/GraphQL implementations. Splitting along those seams
keeps every file under 400 lines (max 251 today) and makes a concern
(e.g. "project v2 GraphQL") a one-file change.

## Files

| File | What it holds | Size |
| --- | --- | --- |
| `mod.rs` | Module docs + re-exports + the pinned GraphQL snapshot test | 251 |
| `types.rs` | `Issue`, `Pull`, `CheckRun`, `Milestone`, `Comment`, `DiscussionLabel`, `Discussion`, `GitHubError` | 98 |
| `github_trait.rs` | `pub trait GitHub` (the seam) | 155 |
| `paths.rs` | Pure path builders (snapshot-tested) | 51 |
| `queries_project.rs` | Project v2 query/mutation strings | 85 |
| `queries_setup.rs` | Setup query/mutation strings | 145 |
| `queries_discussions.rs` | Discussion query/mutation strings | 83 |
| `client.rs` | `RealGitHub` scaffold: `authed`, `rest`, `issue_from` + `authed_headers_carry_user_agent` | 159 |
| `impl_issues.rs` | `impl RealGitHub`: issue/milestone/label ops | 238 |
| `impl_graphql.rs` | `impl RealGitHub`: GraphQL plumbing + project v2 (items/field value) | 165 |
| `impl_rest_repo.rs` | `impl RealGitHub`: repo probes (user, labels, pull, check runs) | 123 |
| `impl_discussions.rs` | `impl RealGitHub`: discussion ops | 236 |
| `impl_github.rs` | `impl GitHub for RealGitHub` — thin delegates to the inherent methods | 119 |

## Rules

- The trait is implemented exactly once, in `impl_github.rs`. Every
  trait method is a one-line delegate to the per-concern inherent
  method (`Self::<concern>(self, …)`), so the behavior lives in exactly
  one file per concern.
- Inherent impls are `pub(crate)`; the trait is the public surface.
- Pure path builders and pinned GraphQL strings stay pure (no network);
  both are snapshot-tested by the `#[cfg(test)]` module in `mod.rs`.
- `types.rs` is the only file that owns data shapes; everything else
  imports from it via `super::types`.
- Tests live next to the code they pin: the header test in `client.rs`,
  the pinned-strings test in `mod.rs`.

## Re-exports

`mod.rs` re-exports `GitHub`, `RealGitHub`, the types, the `path_*`
builders and the `GHSYNC_*` constants, so `use crate::github::GitHub`
and friends keep working unchanged.
