// Issue alert state: the stable failure key and the hidden-marker round-trip.

import type { IssueFailureSeen, IssueState, QuotaFailure } from "./types";

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** Stable identity for one failed run step across daily reports. */
export function failureKey(failure: Pick<QuotaFailure, "repo" | "run" | "job" | "step">): string {
  return JSON.stringify([failure.repo, failure.run, failure.job, failure.step]);
}

function base64Encode(value: string): string {
  const bytes = new TextEncoder().encode(value);
  let binary = "";
  for (const byte of bytes) {
    binary += String.fromCharCode(byte);
  }
  return btoa(binary);
}

function base64Decode(value: string): string {
  const binary = atob(value);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return new TextDecoder().decode(bytes);
}

/** The marker is hidden in the issue body and survives ordinary edits. */
export function encodeIssueState(state: IssueState): string {
  return `<!-- storage-report-state: ${base64Encode(JSON.stringify(state))} -->`;
}

export function parseIssueState(body: string): IssueState | undefined {
  const match = /<!-- storage-report-state: ([A-Za-z0-9+/=]+) -->/.exec(body);
  if (match?.[1] === undefined) {
    return undefined;
  }
  try {
    const parsed: unknown = JSON.parse(base64Decode(match[1]));
    if (!isRecord(parsed) || typeof parsed.firstSeen !== "string" || !isRecord(parsed.failures)) {
      return undefined;
    }
    const failures: Record<string, IssueFailureSeen> = {};
    for (const [key, value] of Object.entries(parsed.failures)) {
      if (isRecord(value) && typeof value.firstSeen === "string" && typeof value.lastSeen === "string") {
        failures[key] = { firstSeen: value.firstSeen, lastSeen: value.lastSeen };
      }
    }
    return { firstSeen: parsed.firstSeen, failures };
  } catch {
    return undefined;
  }
}

/** Keep the first sighting of each failure and refresh only its last sighting. */
export function mergeIssueState(previous: IssueState | undefined, failures: QuotaFailure[], now: string): IssueState {
  const prior = previous?.failures ?? {};
  const next: Record<string, IssueFailureSeen> = {};
  for (const failure of failures) {
    const key = failureKey(failure);
    next[key] = { firstSeen: prior[key]?.firstSeen ?? now, lastSeen: now };
  }
  return { firstSeen: previous?.firstSeen ?? now, failures: next };
}
