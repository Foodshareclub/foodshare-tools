# Storage report module layout

`scripts/storage-report.ts` (previously a single 1067-line god-file) is split into
per-concern modules under `scripts/storage-report/`. No behavior changed during the
split: every slice is byte-identical to the original, and the public API — every
name the report entry point or the tests import — is re-exported flat from
`scripts/storage-report/index.ts`.

## Entry point

`bun scripts/storage-report/index.ts` (or `bun run report:storage`) loads
`index.ts`, which re-exports the modules below and holds the `import.meta.main`
runner. `index.ts` executes no work at import time.

## Modules

| File | Concern | Contents |
|------|---------|----------|
| `config.ts` | configuration | `API`, `TOKEN`, `DEFAULT_REPOS`, `REPOS`, `REPORT_DAYS`, `BILLING_TOKEN`, `ORG`, `DEFAULT_ALLOWANCE_GB_HOURS`, `ALLOWANCE_GB_HOURS`, `FALLBACK_PRICE_PER_GB_HOUR`, `QUOTA_LOG_LIMIT`, `ISSUE_REPO`, `ISSUE_TOKEN`, `ISSUE_TITLE` |
| `types.ts` | types | `CacheEntry`, `ArtifactEntry`, `DuplicateGroup`, `PullState`, `QuotaFailure`, `IssueFailureSeen`, `IssueState`, `Issue`, `IssueApi`, `IssueSyncResult`, `RepoReport`, `BillingUsageItem`, `BillingSummaryItem`, `BillingUsageResponse`, `BillingSummaryResponse`, `QuotaMetrics`, `QuotaReport` |
| `api.ts` | HTTP | `headers`, `api`, `request`, `paginate` |
| `report.ts` | report | `duplicateCacheGroups`, `closedPrCaches`, `pullStates`, `repoReport` |
| `upload.ts` | upload | `quotaLine`, `decodeJobLog`, `jobLog`, `quotaFailures` (plus `QUOTA_PATTERNS` internally) |
| `digest.ts` | digest | `normalizeSku` (internal), `isActionsStorageSku`, `isPackagesStorageSku`, `isGbHours` (internal), `sumGbHours`, `isPrivateRepo` (internal), `firstDayOver` (internal), `quotaReport`, `privateRepoNameSet` (internal), `buildQuotaReport` |
| `render.ts` | render | `markdownCell`, `formatBytes`, `formatGbHours`, `formatPercent`, `formatUsd`, `renderQuotaSection`, `renderReport`, `issueQuotaLines` (internal), `renderIssueBody`, `renderResolvedIssueBody` |
| `issue-state.ts` | state | `isRecord` (internal), `failureKey`, `base64Encode`/`base64Decode` (internal), `encodeIssueState`, `parseIssueState`, `mergeIssueState` |
| `issues.ts` | issue lifecycle | `syncIssue`, `createIssueApi` |
| `index.ts` | entry point | flat re-export of the modules above + the `import.meta.main` runner |

## Dependency rules

- `config.ts` and `types.ts` have no project imports.
- `api.ts` imports `config.ts` only.
- `report.ts`, `upload.ts`, `digest.ts`, `issues.ts` import `api.ts` (and, where
  needed, `config.ts`, `issue-state.ts`, `render.ts`, `types.ts`). They never
  import each other except through already-decoupled modules.
- `render.ts` imports `issue-state.ts` only (never `issues.ts`), so the
  issue-state → render → issue-lifecycle chain has no cycles.
- `index.ts` imports every module and holds the runner.

## Checks

```bash
bun test scripts/__tests__/storage-report.test.ts   # 27 tests
bun run type-check                                   # tsrs --noEmit
bun run format:check                                 # changed JS/TS/JSON/CSS files
```

Tests import the public API from `../storage-report`, which resolves to
`scripts/storage-report/index.ts` — the flat re-export — not to any single
module.
