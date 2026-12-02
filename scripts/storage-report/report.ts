// Report aggregation: duplicate/closed-PR cache analysis and the per-repo report.

import { paginate, request } from "./api";
import type { ArtifactEntry, CacheEntry, DuplicateGroup, PullState, RepoReport } from "./types";

/** Group caches that share a key. One entry can be restored; the rest cannot. */
export function duplicateCacheGroups(caches: CacheEntry[]): DuplicateGroup[] {
  const byKey = new Map<string, CacheEntry[]>();
  for (const cache of caches) {
    const entries = byKey.get(cache.key);
    if (entries) {
      entries.push(cache);
    } else {
      byKey.set(cache.key, [cache]);
    }
  }

  return [...byKey.entries()]
    .filter(([, entries]) => entries.length > 1)
    .map(([key, entries]) => {
      const sorted = [...entries].sort((a, b) => b.size_in_bytes - a.size_in_bytes);
      const totalBytes = sorted.reduce((sum, entry) => sum + entry.size_in_bytes, 0);
      return { key, entries: sorted, totalBytes, wastedBytes: totalBytes - sorted[0].size_in_bytes };
    })
    .sort((a, b) => b.wastedBytes - a.wastedBytes);
}

/** Caches on `refs/pull/<n>/merge` whose pull request is no longer open. */
export function closedPrCaches(caches: CacheEntry[], states: Map<string, PullState>): CacheEntry[] {
  return caches.filter((cache) => {
    const match = /^refs\/pull\/(\d+)\/merge$/.exec(cache.ref);
    if (!match) {
      return false;
    }
    const state = states.get(match[1]);
    if (state === undefined) {
      return false;
    }
    return state.state !== "open" || state.merged;
  });
}

export async function pullStates(repo: string, caches: CacheEntry[]): Promise<Map<string, PullState>> {
  const numbers = [
    ...new Set(
      caches
        .map((cache) => /^refs\/pull\/(\d+)\/merge$/.exec(cache.ref)?.[1])
        .filter((number): number is string => number !== undefined),
    ),
  ];

  const states = new Map<string, PullState>();
  for (const number of numbers) {
    try {
      const pull = await request<{ state: string; merged_at: string | null }>(`/repos/${repo}/pulls/${number}`);
      states.set(number, { state: pull.state, merged: pull.merged_at !== null });
    } catch {
      // A deleted pull request is not open either; treat it as closed.
      states.set(number, { state: "missing", merged: false });
    }
  }
  return states;
}

export async function repoReport(repo: string): Promise<RepoReport> {
  const meta = await request<{ private: boolean }>(`/repos/${repo}`);
  const usage = await request<{ active_caches_size_in_bytes: number }>(`/repos/${repo}/actions/cache/usage`);
  const caches = await paginate<CacheEntry>(`/repos/${repo}/actions/caches`, "actions_caches");
  const artifacts = await paginate<ArtifactEntry>(`/repos/${repo}/actions/artifacts`, "artifacts");
  const activeArtifacts = artifacts.filter((artifact) => !artifact.expired);
  const states = await pullStates(repo, caches);

  return {
    repo,
    private: meta.private,
    artifactBytes: activeArtifacts.reduce((sum, artifact) => sum + artifact.size_in_bytes, 0),
    artifactCount: activeArtifacts.length,
    cacheBytes: usage.active_caches_size_in_bytes,
    cacheCount: caches.length,
    duplicates: duplicateCacheGroups(caches),
    closedPr: closedPrCaches(caches, states),
  };
}
