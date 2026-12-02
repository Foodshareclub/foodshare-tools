#!/usr/bin/env bun
// Report the storage that artifacts and Actions caches occupy, across the
// repositories that share this organisation's Actions allowance.
//
// The storage guard in this repository stops new leaks. It cannot say what the
// repositories are already holding, and it cannot see the two shapes that are
// only visible from the outside:
//
//   1. Duplicate caches. The same key saved more than once (typically on
//      `main` and on a pull request merge ref) is a second copy that only one
//      of the entries can ever be restored.
//   2. Caches whose pull request is closed or merged. A cache written under
//      `refs/pull/<n>/merge` is unreachable once that ref stops running, so
//      every byte left there is reclaimable.
//
// It also watches for the failure the quota itself produces: an
// `actions/upload-artifact` step that dies with the storage-quota message.
// That failure is a red step on one run and is easy to miss; here it fails
// the scheduled report, which is the alert.
//
// Usage: GITHUB_TOKEN=... bun scripts/storage-report/index.ts
//        (or `bun run report:storage`)
// Env:   STORAGE_REPOS       comma-separated owner/name list
//        STORAGE_REPORT_DAYS how far back to scan failed runs (default 7)
//        GITHUB_API_URL      API base (default https://api.github.com)
//        BILLING_TOKEN       org billing-read token (defaults to GITHUB_TOKEN);
//                            the cross-repo token may not carry billing read
//        STORAGE_ORG         organisation for billing (default first repo owner)
//        STORAGE_ALLOWANCE_GB_HOURS  monthly artifact allowance (default 372,
//                            which is 500 MB metered over a 744-hour month)
//        STORAGE_ISSUE_REPO  repository for the alert issue (empty disables
//                            issue management)
//        STORAGE_ISSUE_TOKEN token with issues write (defaults to GITHUB_TOKEN)
//
// ## Module layout
//
// The original god-file was split into per-concern modules under
// `scripts/storage-report/`. The public API is unchanged: everything below is
// re-exported flat from this module, so `import ... from
// "../storage-report"` keeps working.
//
// | File | Concern | Contents |
// |------|---------|----------|
// | `config.ts` | configuration | environment-driven constants (API, tokens, repos, allowance, issue management) |
// | `types.ts` | types | shared types (caches, artifacts, repo reports, billing, quota, issues) |
// | `api.ts` | HTTP | `headers`, `api`, `request`, `paginate` |
// | `report.ts` | report | `duplicateCacheGroups`, `closedPrCaches`, `pullStates`, `repoReport` |
// | `upload.ts` | upload | `quotaLine`, `decodeJobLog`, `jobLog`, `quotaFailures` |
// | `digest.ts` | digest | SKU normalization, `sumGbHours`, `firstDayOver`, `quotaReport`, `buildQuotaReport` |
// | `render.ts` | render | Markdown helpers, `renderQuotaSection`, `renderReport`, alert bodies (`renderIssueBody`, `renderResolvedIssueBody`) |
// | `issue-state.ts` | state | `failureKey`, `encodeIssueState`, `parseIssueState`, `mergeIssueState` |
// | `issues.ts` | issue lifecycle | `syncIssue`, `createIssueApi` |
// | `index.ts` | entry point | reused above; holds the `import.meta.main` runner |

import { ISSUE_REPO, ISSUE_TOKEN, REPOS, REPORT_DAYS, TOKEN } from "./config";
import type { QuotaFailure, RepoReport } from "./types";
import { repoReport } from "./report";
import { quotaFailures } from "./upload";
import { buildQuotaReport } from "./digest";
import { renderReport } from "./render";
import { createIssueApi, syncIssue } from "./issues";

export * from "./config";
export * from "./types";
export * from "./api";
export * from "./report";
export * from "./upload";
export * from "./digest";
export * from "./render";
export * from "./issue-state";
export * from "./issues";

if (import.meta.main) {
  if (TOKEN === "") {
    console.error("❌ GITHUB_TOKEN (or GH_TOKEN) is required to read Actions storage");
    process.exit(2);
  }

  const now = new Date();
  const generatedAt = now.toISOString();
  const since = new Date(now.getTime() - REPORT_DAYS * 86_400_000).toISOString();

  const reports: RepoReport[] = [];
  for (const repo of REPOS) {
    reports.push(await repoReport(repo));
  }

  const quota = await buildQuotaReport(reports, now);
  if (!quota.available) {
    console.log(`::warning title=Storage report::Billing usage unavailable: ${quota.error}`);
  } else if (quota.exhausted) {
    console.log(
      `::warning title=Artifact quota::${quota.combinedGbHours.toFixed(1)} of ${quota.allowanceGbHours.toFixed(
        1,
      )} GB-hours used${quota.exhaustedOn === undefined ? "" : `; exceeded on ${quota.exhaustedOn}`}`,
    );
  }

  const failures: QuotaFailure[] = [];
  for (const repo of REPOS) {
    failures.push(...(await quotaFailures(repo, since)));
  }

  const markdown = renderReport(reports, failures, generatedAt, quota);
  const summary = process.env.GITHUB_STEP_SUMMARY;
  if (summary) {
    await Bun.write(summary, `${markdown}\n`);
  } else {
    console.log(markdown);
  }

  for (const failure of failures) {
    const message = `${failure.repo} ${failure.job} › ${failure.step}: ${failure.line} (${failure.run})`;
    console.log(`::error title=Actions artifact quota::${message}`);
  }

  const server = (process.env.GITHUB_SERVER_URL ?? "https://github.com").replace(/\/+$/, "");
  const runId = process.env.GITHUB_RUN_ID;
  const reportRunUrl =
    runId === undefined ? undefined : `${server}/${ISSUE_REPO || REPOS[0] || ""}/actions/runs/${runId}`;

  if (ISSUE_REPO !== "") {
    if (ISSUE_TOKEN === "") {
      console.error("❌ STORAGE_ISSUE_REPO requires STORAGE_ISSUE_TOKEN (or GITHUB_TOKEN) with issues write");
      process.exit(2);
    }
    try {
      const result = await syncIssue({
        failures,
        quota,
        now: generatedAt,
        reportRunUrl,
        api: createIssueApi(ISSUE_REPO, ISSUE_TOKEN),
      });
      const issue = result.issue === undefined ? "" : ` #${result.issue.number} ${result.issue.html_url}`;
      console.log(`::notice title=Storage report issue::${result.action}${issue}`);
    } catch (error) {
      console.error(`::error title=Storage report issue::${error instanceof Error ? error.message : String(error)}`);
      if (failures.length === 0) {
        process.exit(2);
      }
    }
  }

  if (failures.length > 0) {
    process.exit(1);
  }
}
