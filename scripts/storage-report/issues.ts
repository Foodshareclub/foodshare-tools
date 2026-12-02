// Issue lifecycle: create/update/reopen/close the single alert issue.

import { ISSUE_TITLE } from "./config";
import { api } from "./api";
import { mergeIssueState, parseIssueState } from "./issue-state";
import { renderIssueBody, renderResolvedIssueBody } from "./render";
import type { Issue, IssueApi, IssueSyncResult, QuotaFailure, QuotaReport } from "./types";

/** Create, update, reopen, or close the single alert issue. */
export async function syncIssue(input: {
  failures: QuotaFailure[];
  quota?: QuotaReport;
  now: string;
  reportRunUrl?: string;
  api: IssueApi;
}): Promise<IssueSyncResult> {
  const existing = await input.api.find();
  if (input.failures.length === 0) {
    if (existing === undefined || existing.state === "closed") {
      return { action: "none", issue: existing };
    }
    const issue = await input.api.update(existing.number, {
      body: renderResolvedIssueBody({
        now: input.now,
        quota: input.quota,
        reportRunUrl: input.reportRunUrl,
      }),
      state: "closed",
    });
    return { action: "closed", issue };
  }

  const previous = existing?.body === null || existing?.body === undefined ? undefined : parseIssueState(existing.body);
  const state = mergeIssueState(previous, input.failures, input.now);
  const body = renderIssueBody({
    failures: input.failures,
    state,
    quota: input.quota,
    reportRunUrl: input.reportRunUrl,
    now: input.now,
  });
  if (existing === undefined) {
    const issue = await input.api.create({ title: ISSUE_TITLE, body });
    return { action: "created", issue };
  }
  const issue = await input.api.update(existing.number, { body, state: "open" });
  return { action: existing.state === "closed" ? "reopened" : "updated", issue };
}

export function createIssueApi(repo: string, token: string): IssueApi {
  return {
    async find() {
      const query = `repo:${repo} is:issue in:title "${ISSUE_TITLE}"`;
      const result = await api<{ items: Issue[] }>(
        "GET",
        `/search/issues?q=${encodeURIComponent(query)}&per_page=20`,
        token,
      );
      const matches = (result.items ?? []).filter((issue) => issue.title === ISSUE_TITLE);
      return matches.find((issue) => issue.state === "open") ?? matches[0];
    },
    async create(input) {
      return api<Issue>("POST", `/repos/${repo}/issues`, token, input);
    },
    async update(number, input) {
      return api<Issue>("PATCH", `/repos/${repo}/issues/${number}`, token, input);
    },
  };
}
