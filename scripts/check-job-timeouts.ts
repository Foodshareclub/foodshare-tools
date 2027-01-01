#!/usr/bin/env bun
// Runner-job `timeout-minutes` gate for GitHub Actions workflows.
//
// 1. Every job that runs on a runner (`runs-on`) must carry a numeric
//    `timeout-minutes`, so a stuck step cannot hold a runner until the
//    platform default (360 minutes) instead of the bound the job was
//    reviewed with.
// 2. A reusable-workflow caller job (`uses:`) must NOT carry
//    `timeout-minutes`: GitHub rejects it there, and the bound belongs
//    on the called workflow's inner jobs. Callers are exempt from rule
//    1 and forbidden from rule 2's key.
//
// Job structure comes from the parsed YAML, so a `timeout-minutes` line
// in a comment or a step string does not satisfy or trip the gate.
//
// Usage: bun scripts/check-job-timeouts.ts [repository-root]

const root = Bun.argv[2] ?? `${import.meta.dir}/..`;

const files: string[] = [
  ...new Bun.Glob(".github/workflows/**/*.{yml,yaml}").scanSync({
    cwd: root,
    onlyFiles: true,
  }),
];
files.sort();

type Mapping = Record<string, unknown>;

const isMapping = (value: unknown): value is Mapping =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const failures: string[] = [];
let checked = 0;

for (const file of files) {
  const text = await Bun.file(`${root}/${file}`).text();

  let document: unknown;
  try {
    document = Bun.YAML.parse(text);
  } catch (error) {
    failures.push(`${file}: not valid YAML: ${error instanceof Error ? error.message : String(error)}`);
    continue;
  }
  if (!isMapping(document)) {
    failures.push(`${file}: top level is not a YAML mapping`);
    continue;
  }

  const jobs = isMapping(document.jobs) ? document.jobs : {};
  for (const [jobName, job] of Object.entries(jobs)) {
    checked += 1;
    if (!isMapping(job)) {
      failures.push(`${file}:${jobName}: job is not a YAML mapping`);
      continue;
    }
    const hasUses = Object.hasOwn(job, "uses");
    const hasRunsOn = Object.hasOwn(job, "runs-on");
    if (hasUses && hasRunsOn) {
      failures.push(`${file}:${jobName}: job must not set both uses: and runs-on:`);
      continue;
    }
    if (hasUses) {
      if (Object.hasOwn(job, "timeout-minutes")) {
        failures.push(
          `${file}:${jobName}: caller job (uses:) must not set timeout-minutes; bound the called workflow's inner jobs instead`,
        );
      }
      continue;
    }
    if (!hasRunsOn) {
      failures.push(`${file}:${jobName}: job must set runs-on or uses:`);
      continue;
    }
    const timeout = job["timeout-minutes"];
    if (typeof timeout !== "number" || !Number.isInteger(timeout) || timeout < 1 || timeout > 360) {
      failures.push(`${file}:${jobName}: runs-on job must set a numeric timeout-minutes`);
    }
  }
}

if (files.length === 0) {
  failures.push(`${root}: no workflow files found`);
}

if (failures.length > 0) {
  for (const failure of failures) console.error(`❌ ${failure}`);
  console.error(`\n${failures.length} job timeout failure(s).`);
  process.exit(1);
}

console.log(`✅ ${checked} job(s) across ${files.length} file(s) have caller-exempt timeout bounds`);
