// Report configuration: environment-driven constants.
// Prepared once at module load and shared by every concern.

export const API = (process.env.GITHUB_API_URL ?? "https://api.github.com").replace(/\/+$/, "");
export const TOKEN = process.env.GITHUB_TOKEN ?? process.env.GH_TOKEN ?? "";
export const DEFAULT_REPOS = [
  "Foodshareclub/foodshare-tools",
  "Foodshareclub/foodshare-web",
  "Foodshareclub/foodshare-app",
  "Foodshareclub/foodshare-backend",
];
export const REPOS = (process.env.STORAGE_REPOS ?? DEFAULT_REPOS.join(","))
  .split(",")
  .map((repo) => repo.trim())
  .filter((repo) => repo !== "");
export const REPORT_DAYS = Number.parseInt(process.env.STORAGE_REPORT_DAYS ?? "7", 10) || 7;
export const BILLING_TOKEN = process.env.BILLING_TOKEN ?? TOKEN;
export const ORG = process.env.STORAGE_ORG ?? REPOS[0]?.split("/")[0] ?? "";
/**
 * 500 MB of artifact storage for a 744-hour billing month. GitHub meters the
 * allowance in GB-hours (0.5 GB x 744 h), not as a 500 MB snapshot; the
 * summary endpoint discounts exactly this much once billable usage reaches it.
 */
export const DEFAULT_ALLOWANCE_GB_HOURS = 372;
export const ALLOWANCE_GB_HOURS =
  Number.parseFloat(process.env.STORAGE_ALLOWANCE_GB_HOURS ?? `${DEFAULT_ALLOWANCE_GB_HOURS}`) ||
  DEFAULT_ALLOWANCE_GB_HOURS;
export const FALLBACK_PRICE_PER_GB_HOUR = 0.25 / 744;

/** Cap the number of job logs fetched, so a bad day cannot stall the report. */
export const QUOTA_LOG_LIMIT = 40;

/** Issue management is opt-in so local runs do not write to GitHub. */
export const ISSUE_REPO = (process.env.STORAGE_ISSUE_REPO ?? "").trim();
export const ISSUE_TOKEN = process.env.STORAGE_ISSUE_TOKEN ?? TOKEN;
export const ISSUE_TITLE = "Storage report artifact quota failures";
