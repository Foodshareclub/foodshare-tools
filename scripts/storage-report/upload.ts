// Upload-artifact quota watch: job-log decoding and failed-upload detection.

import { mkdtempSync, rmSync, writeFileSync } from "bun:fs";
import { tmpdir } from "bun:os";
import { join } from "bun:path";
import { API, QUOTA_LOG_LIMIT, TOKEN } from "./config";
import { headers, request } from "./api";
import type { QuotaFailure } from "./types";

const QUOTA_PATTERNS = [
  /artifact storage quota/i,
  /storage quota (?:has been|was) (?:hit|exceeded)/i,
  /quota has been hit/i,
  /no space left on device/i,
];

/** The first line of a job log that reports the storage quota, if any. */
export function quotaLine(log: string): string | undefined {
  for (const line of log.split(/\r?\n/)) {
    if (QUOTA_PATTERNS.some((pattern) => pattern.test(line))) {
      return line.trim().slice(0, 400);
    }
  }
  return undefined;
}

/**
 * Decode job logs. The API serves the log archive as plain text for this
 * endpoint today, but its documentation promises a zip; accept both rather
 * than silently reading zero quota messages from one of them.
 */
export function decodeJobLog(bytes: Uint8Array): string {
  const isZip = bytes.length >= 2 && bytes[0] === 0x50 && bytes[1] === 0x4b;
  if (!isZip) {
    return new TextDecoder().decode(bytes);
  }

  const directory = mkdtempSync(join(tmpdir(), "storage-report-"));
  try {
    const path = join(directory, "job-logs.zip");
    writeFileSync(path, bytes);
    const unzip = Bun.spawnSync(["unzip", "-p", path], { stdout: "pipe", stderr: "pipe" });
    return unzip.exitCode === 0 ? new TextDecoder().decode(unzip.stdout) : "";
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

async function jobLog(repo: string, jobId: number): Promise<string> {
  const response = await fetch(`${API}/repos/${repo}/actions/jobs/${jobId}/logs`, {
    headers: headers(TOKEN),
    redirect: "manual",
  });
  const location = response.headers.get("location");
  if (!location) {
    // Some API responses serve the log body directly instead of redirecting.
    return response.ok ? decodeJobLog(new Uint8Array(await response.arrayBuffer())) : "";
  }

  // The redirect target is signed blob storage. The token belongs to the API
  // request, not to that URL.
  const download = await fetch(location);
  if (!download.ok) {
    return "";
  }

  return decodeJobLog(new Uint8Array(await download.arrayBuffer()));
}

export async function quotaFailures(repo: string, since: string): Promise<QuotaFailure[]> {
  const runs = await request<{ workflow_runs: Array<{ id: number; html_url: string }> }>(
    `/repos/${repo}/actions/runs?status=failure&created=${encodeURIComponent(`>=${since}`)}&per_page=30`,
  );

  const failures: QuotaFailure[] = [];
  let downloads = 0;
  for (const run of runs.workflow_runs) {
    const jobs = await request<{
      jobs: Array<{ id: number; name: string; steps?: Array<{ name: string; conclusion: string | null }> }>;
    }>(`/repos/${repo}/actions/runs/${run.id}/jobs?per_page=100`);

    for (const job of jobs.jobs) {
      const failedUpload = job.steps?.find(
        (step) => step.conclusion === "failure" && /upload|artifact/i.test(step.name),
      );
      if (failedUpload === undefined) {
        continue;
      }
      if (downloads >= QUOTA_LOG_LIMIT) {
        return failures;
      }
      downloads += 1;
      const line = quotaLine(await jobLog(repo, job.id));
      if (line !== undefined) {
        failures.push({ repo, run: run.html_url, job: job.name, step: failedUpload.name, line });
      }
    }
  }
  return failures;
}
