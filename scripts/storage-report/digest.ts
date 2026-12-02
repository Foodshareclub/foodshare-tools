// Billing digest: SKU normalization, GB-hour math and the quota projection.

import { ALLOWANCE_GB_HOURS, BILLING_TOKEN, FALLBACK_PRICE_PER_GB_HOUR, ORG } from "./config";
import { request } from "./api";
import type { BillingSummaryResponse, BillingUsageItem, BillingUsageResponse, QuotaReport, RepoReport } from "./types";

const normalizeSku = (sku: string): string =>
  sku
    .trim()
    .toLowerCase()
    .replace(/[\s-]+/g, "_");

/** Detailed usage uses `Actions storage`; the summary uses `actions_storage`. */
export function isActionsStorageSku(sku: string): boolean {
  return normalizeSku(sku) === "actions_storage";
}

export function isPackagesStorageSku(sku: string): boolean {
  const normalized = normalizeSku(sku);
  return normalized === "packages_storage" || normalized.startsWith("packages_");
}

const isGbHours = (item: { unitType: string }): boolean => /gigabyte.?hour/i.test(item.unitType);

export function sumGbHours(items: BillingUsageItem[]): number {
  return items.filter((item) => isGbHours(item)).reduce((sum, item) => sum + item.quantity, 0);
}

function isPrivateRepo(name: string | undefined, privateRepos: Set<string>): boolean {
  if (name === undefined) {
    return false;
  }
  return privateRepos.has(name) || privateRepos.has(name.split("/")[1] ?? "");
}

/** First day the cumulative billable meter crossed the monthly allowance. */
function firstDayOver(items: BillingUsageItem[], allowance: number): string | undefined {
  const byDay = new Map<string, number>();
  for (const item of items) {
    if (!isGbHours(item)) {
      continue;
    }
    const day = item.date.slice(0, 10);
    byDay.set(day, (byDay.get(day) ?? 0) + item.quantity);
  }
  let cumulative = 0;
  for (const day of [...byDay.keys()].sort()) {
    cumulative += byDay.get(day) ?? 0;
    if (cumulative > allowance) {
      return day;
    }
  }
  return undefined;
}

/**
 * Turn the billing meter into the quota facts that current bytes cannot show.
 *
 * `privateRepos` is the set of repositories whose artifact storage is billed;
 * public repositories are free and are subtracted so the usage is comparable
 * with the 500 MB allowance. Packages share the same allowance.
 */
export function quotaReport(input: {
  summary: BillingSummaryResponse;
  detailed: BillingUsageItem[];
  privateRepos: Set<string>;
  currentArtifactBytes: number;
  now: Date;
  allowanceGbHours?: number;
}): QuotaReport {
  const summaryItems = input.summary.usageItems ?? [];
  const actionsSummary = summaryItems.find((item) => isActionsStorageSku(item.sku));
  const packagesSummary = summaryItems.find((item) => isPackagesStorageSku(item.sku));
  const detailedActions = input.detailed.filter((item) => isActionsStorageSku(item.sku));
  const detailedPackages = input.detailed.filter((item) => isPackagesStorageSku(item.sku));

  if (detailedActions.length === 0 && (actionsSummary?.grossQuantity ?? 0) > 0) {
    return { available: false, error: "Detailed billing usage is unavailable for Actions storage" };
  }

  const privateActions = detailedActions.filter((item) => isPrivateRepo(item.repositoryName, input.privateRepos));
  const publicActions = detailedActions.filter((item) => !isPrivateRepo(item.repositoryName, input.privateRepos));
  const actionsGbHours = sumGbHours(privateActions);
  const publicActionsGbHours = sumGbHours(publicActions);
  const packagesGbHours = packagesSummary?.grossQuantity ?? sumGbHours(detailedPackages);
  const combinedGbHours = actionsGbHours + packagesGbHours;
  const allowanceGbHours = input.allowanceGbHours ?? ALLOWANCE_GB_HOURS;
  const usedPercent = allowanceGbHours > 0 ? (combinedGbHours / allowanceGbHours) * 100 : 0;
  const summaryNetGbHours = (actionsSummary?.netQuantity ?? 0) + (packagesSummary?.netQuantity ?? 0);
  const netGbHours =
    actionsSummary === undefined && packagesSummary === undefined
      ? Math.max(0, combinedGbHours - allowanceGbHours)
      : summaryNetGbHours;
  const pricePerGbHour = actionsSummary?.pricePerUnit ?? FALLBACK_PRICE_PER_GB_HOUR;

  const year = input.now.getUTCFullYear();
  const monthIndex = input.now.getUTCMonth();
  const daysInMonth = new Date(Date.UTC(year, monthIndex + 1, 0)).getUTCDate();
  const monthStart = new Date(Date.UTC(year, monthIndex, 1));
  const nextMonth = new Date(Date.UTC(year, monthIndex + 1, 1));
  const hoursElapsed = Math.max(0, (input.now.getTime() - monthStart.getTime()) / 3_600_000);
  const hoursInMonth = (nextMonth.getTime() - monthStart.getTime()) / 3_600_000;
  const remainingHours = Math.max(0, hoursInMonth - hoursElapsed);

  const currentArtifactGb = input.currentArtifactBytes / 1024 ** 3;
  const packageDays = detailedPackages
    .filter((item) => isGbHours(item))
    .map((item) => item.date.slice(0, 10))
    .sort();
  const latestPackageDay = packageDays[packageDays.length - 1];
  const packagesCurrentGb =
    latestPackageDay === undefined
      ? 0
      : sumGbHours(detailedPackages.filter((item) => item.date.startsWith(latestPackageDay))) / 24;
  const currentGb = currentArtifactGb + packagesCurrentGb;

  const projectedGbHours = combinedGbHours + currentGb * remainingHours;
  const projectedOverGbHours = Math.max(0, projectedGbHours - allowanceGbHours);
  const exhausted = combinedGbHours > allowanceGbHours;
  const exhaustedOn = firstDayOver([...privateActions, ...detailedPackages], allowanceGbHours);

  let projectedExhaustion: string | undefined;
  if (!exhausted) {
    if (currentGb <= 0) {
      projectedExhaustion = "not projected (no billable storage)";
    } else {
      const hoursToExhaustion = (allowanceGbHours - combinedGbHours) / currentGb;
      projectedExhaustion =
        hoursToExhaustion > remainingHours
          ? "after month end"
          : new Date(input.now.getTime() + hoursToExhaustion * 3_600_000).toISOString().slice(0, 10);
    }
  }

  const summaryCost = (actionsSummary?.netAmount ?? 0) + (packagesSummary?.netAmount ?? 0);
  const accruedCost = summaryCost > 0 ? summaryCost : netGbHours * pricePerGbHour;

  return {
    available: true,
    month: `${year}-${String(monthIndex + 1).padStart(2, "0")}`,
    day: input.now.getUTCDate(),
    daysInMonth,
    actionsGbHours,
    publicActionsGbHours,
    packagesGbHours,
    combinedGbHours,
    allowanceGbHours,
    usedPercent,
    netGbHours,
    exhausted,
    exhaustedOn,
    currentArtifactBytes: input.currentArtifactBytes,
    currentGb,
    projectedGbHours,
    projectedOverGbHours,
    accruedCost,
    projectedCost: projectedOverGbHours * pricePerGbHour,
    projectedExhaustion,
  };
}

async function privateRepoNameSet(reports: RepoReport[]): Promise<Set<string>> {
  const names = new Set<string>();
  if (ORG !== "") {
    try {
      for (let page = 1; page <= 10; page += 1) {
        const batch = await request<Array<{ name: string; full_name: string }>>(
          `/orgs/${ORG}/repos?type=private&per_page=100&page=${page}`,
        );
        for (const repo of batch) {
          names.add(repo.name);
          const short = repo.full_name.split("/")[1];
          if (short !== undefined) {
            names.add(short);
          }
        }
        if (batch.length < 100) {
          break;
        }
      }
    } catch {
      // Fall back to the configured repositories below. An unlisted private
      // repository is still visible in the billing detail but is counted as
      // public until the token can list organisation repositories.
    }
  }
  for (const report of reports) {
    if (report.private) {
      const short = report.repo.split("/")[1];
      if (short !== undefined) {
        names.add(short);
      }
    }
  }
  return names;
}

export async function buildQuotaReport(reports: RepoReport[], now: Date): Promise<QuotaReport> {
  if (ORG === "") {
    return { available: false, error: "STORAGE_ORG is empty" };
  }
  try {
    const query = `year=${now.getUTCFullYear()}&month=${now.getUTCMonth() + 1}`;
    const [summary, detailed] = await Promise.all([
      request<BillingSummaryResponse>(`/orgs/${ORG}/settings/billing/usage/summary?${query}`, BILLING_TOKEN),
      request<BillingUsageResponse>(`/orgs/${ORG}/settings/billing/usage?${query}`, BILLING_TOKEN),
    ]);
    const privateRepos = await privateRepoNameSet(reports);
    const currentArtifactBytes = reports
      .filter((report) => report.private)
      .reduce((sum, report) => sum + report.artifactBytes, 0);
    return quotaReport({
      summary,
      detailed: detailed.usageItems ?? [],
      privateRepos,
      currentArtifactBytes,
      now,
    });
  } catch (error) {
    return { available: false, error: error instanceof Error ? error.message : String(error) };
  }
}
