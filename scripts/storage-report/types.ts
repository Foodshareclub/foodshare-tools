// Shared types for the storage report.

export type CacheEntry = {
  id: number;
  ref: string;
  key: string;
  size_in_bytes: number;
  created_at: string;
  last_accessed_at: string;
};

export type ArtifactEntry = {
  id: number;
  name: string;
  size_in_bytes: number;
  expired: boolean;
};

export type DuplicateGroup = {
  key: string;
  entries: CacheEntry[];
  totalBytes: number;
  wastedBytes: number;
};

export type PullState = { state: string; merged: boolean };

export type QuotaFailure = {
  repo: string;
  run: string;
  job: string;
  step: string;
  line: string;
};

export type IssueFailureSeen = {
  firstSeen: string;
  lastSeen: string;
};

export type IssueState = {
  firstSeen: string;
  failures: Record<string, IssueFailureSeen>;
};

export type Issue = {
  number: number;
  title: string;
  state: "open" | "closed";
  body: string | null;
  html_url: string;
};

export type IssueApi = {
  find(): Promise<Issue | undefined>;
  create(input: { title: string; body: string }): Promise<Issue>;
  update(number: number, input: { body: string; state?: "open" | "closed" }): Promise<Issue>;
};

export type IssueSyncResult = {
  action: "created" | "updated" | "reopened" | "closed" | "none";
  issue?: Issue;
};

export type RepoReport = {
  repo: string;
  private: boolean;
  artifactBytes: number;
  artifactCount: number;
  cacheBytes: number;
  cacheCount: number;
  duplicates: DuplicateGroup[];
  closedPr: CacheEntry[];
};

export type BillingUsageItem = {
  date: string;
  product: string;
  sku: string;
  quantity: number;
  unitType: string;
  pricePerUnit?: number;
  grossAmount?: number;
  discountAmount?: number;
  netAmount?: number;
  repositoryName?: string;
};

export type BillingSummaryItem = {
  product: string;
  sku: string;
  grossQuantity: number;
  discountQuantity: number;
  netQuantity: number;
  grossAmount: number;
  discountAmount: number;
  netAmount: number;
  pricePerUnit: number;
  unitType: string;
};

export type BillingUsageResponse = { usageItems?: BillingUsageItem[] };
export type BillingSummaryResponse = {
  usageItems?: BillingSummaryItem[];
  timePeriod?: { year: number; month: number };
};

export type QuotaMetrics = {
  month: string;
  day: number;
  daysInMonth: number;
  actionsGbHours: number;
  publicActionsGbHours: number;
  packagesGbHours: number;
  combinedGbHours: number;
  allowanceGbHours: number;
  usedPercent: number;
  netGbHours: number;
  exhausted: boolean;
  exhaustedOn?: string;
  currentArtifactBytes: number;
  currentGb: number;
  projectedGbHours: number;
  projectedOverGbHours: number;
  accruedCost: number;
  projectedCost: number;
  projectedExhaustion?: string;
};

export type QuotaReport = ({ available: true } & QuotaMetrics) | { available: false; error: string };
