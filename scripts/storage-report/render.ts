// Rendering: Markdown helpers, the report body, the issue alert bodies.

import { REPORT_DAYS } from "./config";
import { encodeIssueState, failureKey } from "./issue-state";
import type { IssueState, QuotaFailure, QuotaReport, RepoReport } from "./types";

/** Escape a value for a Markdown table cell, backslashes first. */
export function markdownCell(value: string): string {
  return value.replace(/\\/g, "\\\\").replace(/\|/g, "\\|");
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) {
    return `${bytes} B`;
  }
  const units = ["KiB", "MiB", "GiB", "TiB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(1)} ${units[unit]}`;
}

export function formatGbHours(value: number): string {
  return `${value.toFixed(1)} GB-hours`;
}

export function formatPercent(value: number): string {
  return `${value.toFixed(1)}%`;
}

export function formatUsd(value: number): string {
  return `$${value.toFixed(value > 0 && value < 1 ? 4 : 2)}`;
}

export function renderQuotaSection(quota: QuotaReport): string[] {
  const lines: string[] = ["## Artifact quota (accrued)", ""];
  if (!quota.available) {
    lines.push(
      `Billing usage unavailable: ${markdownCell(quota.error)}`,
      "",
      "Grant the report token organization billing read (for example, ORG_BILLING_TOKEN) to include month-to-date GB-hours.",
      "",
    );
    return lines;
  }

  let status = "**Within allowance**";
  if (quota.exhausted) {
    status = `**Exhausted${quota.exhaustedOn === undefined ? "" : ` on ${quota.exhaustedOn}`}**`;
  } else if (
    quota.projectedExhaustion !== undefined &&
    quota.projectedExhaustion !== "after month end" &&
    !quota.projectedExhaustion.startsWith("not projected")
  ) {
    status = `**Within allowance**; projected exhaustion ${quota.projectedExhaustion}`;
  }

  lines.push(
    "GitHub blocks uploads on accrued GB-hours, not on stored bytes. The 500 MB allowance is shared with Packages; caches are separate.",
    "",
    "| Metric | Value |",
    "|---|---:|",
    `| Billing period | ${quota.month}, day ${quota.day} of ${quota.daysInMonth} |`,
    `| Billable Actions storage | ${formatGbHours(quota.actionsGbHours)} |`,
    `| Public repository storage (free) | ${formatGbHours(quota.publicActionsGbHours)} |`,
    `| Packages storage | ${formatGbHours(quota.packagesGbHours)} |`,
    `| Combined billable | ${formatGbHours(quota.combinedGbHours)} |`,
    `| Monthly allowance (500 MB) | ${formatGbHours(quota.allowanceGbHours)} |`,
    `| Allowance used | ${formatPercent(quota.usedPercent)} |`,
    `| Billing net overage | ${formatGbHours(quota.netGbHours)} |`,
    `| Status | ${status} |`,
    `| Current billable artifacts | ${formatBytes(quota.currentArtifactBytes)} |`,
    `| Projected month-end | ${formatGbHours(quota.projectedGbHours)} |`,
    `| Projected overage | ${formatGbHours(quota.projectedOverGbHours)} |`,
    `| Accrued cost | ${formatUsd(quota.accruedCost)} |`,
    `| Projected cost | ${formatUsd(quota.projectedCost)} |`,
    "",
    "Projection holds current billable storage flat for the rest of the month. Costs use the billing API net amount and the shared-storage rate.",
    "",
  );
  return lines;
}

export function renderReport(
  reports: RepoReport[],
  failures: QuotaFailure[],
  generatedAt: string,
  quota?: QuotaReport,
): string {
  const lines: string[] = ["# Actions storage report", "", `Generated ${generatedAt}.`, ""];

  lines.push(
    "## Totals",
    "",
    "| Repository | Artifacts (active) | Artifact count | Caches | Cache count | Total |",
    "|---|---:|---:|---:|---:|---:|",
  );
  for (const report of reports) {
    lines.push(
      `| ${report.repo} | ${formatBytes(report.artifactBytes)} | ${report.artifactCount} | ${formatBytes(
        report.cacheBytes,
      )} | ${report.cacheCount} | ${formatBytes(report.artifactBytes + report.cacheBytes)} |`,
    );
  }
  const artifactBytes = reports.reduce((sum, report) => sum + report.artifactBytes, 0);
  const artifactCount = reports.reduce((sum, report) => sum + report.artifactCount, 0);
  const cacheBytes = reports.reduce((sum, report) => sum + report.cacheBytes, 0);
  const cacheCount = reports.reduce((sum, report) => sum + report.cacheCount, 0);
  lines.push(
    `| **All repositories** | ${formatBytes(artifactBytes)} | ${artifactCount} | ${formatBytes(
      cacheBytes,
    )} | ${cacheCount} | ${formatBytes(artifactBytes + cacheBytes)} |`,
    "",
  );

  if (quota !== undefined) {
    lines.push(...renderQuotaSection(quota));
  }

  lines.push("## Duplicate caches", "");
  const duplicates = reports.flatMap((report) => report.duplicates.map((group) => ({ report, group })));
  if (duplicates.length === 0) {
    lines.push("None.", "");
  } else {
    lines.push("| Repository | Key | Entries | Total | Wasted | Refs |", "|---|---|---:|---:|---:|---|");
    for (const { report, group } of duplicates) {
      const refs = group.entries.map((entry) => entry.ref).join("<br>");
      lines.push(
        `| ${report.repo} | \`${group.key}\` | ${group.entries.length} | ${formatBytes(
          group.totalBytes,
        )} | ${formatBytes(group.wastedBytes)} | ${refs} |`,
      );
    }
    lines.push("");
  }

  lines.push("## Caches whose pull request is closed", "");
  const closed = reports.flatMap((report) => report.closedPr.map((cache) => ({ report, cache })));
  if (closed.length === 0) {
    lines.push("None.", "");
  } else {
    lines.push("| Repository | Ref | Size | Pull request |", "|---|---|---:|---|");
    for (const { report, cache } of closed) {
      const number = /^refs\/pull\/(\d+)\/merge$/.exec(cache.ref)?.[1] ?? "";
      lines.push(
        `| ${report.repo} | ${cache.ref} | ${formatBytes(cache.size_in_bytes)} | [#${number}](https://github.com/${
          report.repo
        }/pull/${number}) |`,
      );
    }
    lines.push("");
  }

  lines.push("## Quota failures", "");
  if (failures.length === 0) {
    lines.push(`None in the last ${REPORT_DAYS} days.`, "");
  } else {
    lines.push("| Repository | Run | Job | Step | Line |", "|---|---|---|---|---|");
    for (const failure of failures) {
      lines.push(
        `| ${failure.repo} | [run](${failure.run}) | ${markdownCell(failure.job)} | ${markdownCell(
          failure.step,
        )} | \`${markdownCell(failure.line)}\` |`,
      );
    }
    lines.push("");
  }

  return lines.join("\n");
}

function issueQuotaLines(quota: QuotaReport | undefined): string[] {
  if (quota === undefined) {
    return [];
  }
  if (!quota.available) {
    return [`Billing usage unavailable: ${markdownCell(quota.error)}`];
  }
  const status = quota.exhausted
    ? `Exhausted${quota.exhaustedOn === undefined ? "" : ` on ${quota.exhaustedOn}`}`
    : "Within allowance";
  return [
    `Status: **${status}**`,
    `Billable usage: ${formatGbHours(quota.combinedGbHours)} of ${formatGbHours(quota.allowanceGbHours)} (${formatPercent(quota.usedPercent)})`,
  ];
}

export function renderIssueBody(input: {
  failures: QuotaFailure[];
  state: IssueState;
  quota?: QuotaReport;
  reportRunUrl?: string;
  now: string;
}): string {
  const lines: string[] = [
    "# Actions artifact quota failures",
    "",
    `First seen: <code>${input.state.firstSeen}</code>`,
    `Last seen: <code>${input.now}</code>`,
    "",
    `The scheduled storage report found ${input.failures.length} failed artifact upload(s) in the last ${REPORT_DAYS} days.`,
    "",
    "| Repository | Run | Job | Step | First seen | Last seen |",
    "|---|---|---|---|---|---|",
  ];
  for (const failure of input.failures) {
    const seen = input.state.failures[failureKey(failure)];
    lines.push(
      `| ${failure.repo} | [run](${failure.run}) | ${markdownCell(failure.job)} | ${markdownCell(failure.step)} | <code>${seen?.firstSeen ?? input.now}</code> | <code>${seen?.lastSeen ?? input.now}</code> |`,
    );
  }
  lines.push("", "## Quota status", "", ...issueQuotaLines(input.quota));
  if (input.reportRunUrl !== undefined) {
    lines.push("", `[Scheduled report run](${input.reportRunUrl})`);
  }
  lines.push("", encodeIssueState(input.state), "");
  return lines.join("\n");
}

export function renderResolvedIssueBody(input: { now: string; quota?: QuotaReport; reportRunUrl?: string }): string {
  const lines: string[] = [
    "# Actions artifact quota failures",
    "",
    `Resolved at <code>${input.now}</code>.`,
    "",
    `The scheduled storage report found no failed artifact uploads in the last ${REPORT_DAYS} days.`,
    "",
    "## Quota status",
    "",
    ...issueQuotaLines(input.quota),
  ];
  if (input.reportRunUrl !== undefined) {
    lines.push("", `[Scheduled report run](${input.reportRunUrl})`);
  }
  return lines.join("\n");
}
