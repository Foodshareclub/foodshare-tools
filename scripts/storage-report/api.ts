// GitHub API plumbing: headers, the low-level request helper, pagination.

import { API, TOKEN } from "./config";

export function headers(token: string): Record<string, string> {
  return {
    authorization: `Bearer ${token}`,
    accept: "application/vnd.github+json",
    "user-agent": "foodshare-storage-report",
    "x-github-api-version": "2022-11-28",
  };
}

export async function api<T>(method: string, path: string, token = TOKEN, body?: unknown): Promise<T> {
  const response = await fetch(`${API}${path}`, {
    method,
    headers: {
      ...headers(token),
      ...(body === undefined ? {} : { "content-type": "application/json" }),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!response.ok) {
    const text = (await response.text()).slice(0, 300);
    throw new Error(`${method} ${path} -> ${response.status}: ${text}`);
  }
  return (await response.json()) as T;
}

export async function request<T>(path: string, token = TOKEN): Promise<T> {
  return api("GET", path, token);
}

export async function paginate<T>(path: string, field: string): Promise<T[]> {
  const all: T[] = [];
  for (let page = 1; page <= 50; page += 1) {
    const separator = path.includes("?") ? "&" : "?";
    const body = await request<Record<string, T[]>>(`${path}${separator}per_page=100&page=${page}`);
    const batch = body[field] ?? [];
    all.push(...batch);
    if (batch.length < 100) {
      return all;
    }
  }
  throw new Error(`${path}: more than 5000 entries; refusing to guess`);
}
