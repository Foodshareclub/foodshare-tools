#!/usr/bin/env bun
// Workflow hardening gate for GitHub Actions.
//
// 1. A mutable tag such as `@v4` can be moved to new code after review. A full
//    40-character commit SHA cannot. Every remote `uses:` must carry one; local
//    actions (`./...`) and digest-pinned Docker references are allowed as written.
// 2. A workflow without an explicit `permissions:` block gets the repository's
//    default token permissions, which may include write access. Every workflow
//    must declare a top-level `permissions:` block (use `{}` to deny all).
// 3. `write-all` grants broad write access, and `pull_request_target` runs
//    untrusted PR code with a write token. Neither is allowed.
// 4. Interpolating an expression from an untrusted context (for example
//    `github.event.*` or `github.head_ref`) directly into a `run:` script lets
//    an attacker inject shell commands. Pass the value through `env:` instead.
// 5. `actions/checkout` persists its auth token in `.git/config` by default,
//    leaving `GITHUB_TOKEN` or `CROSS_REPO_TOKEN` readable to later steps.
//    Every `actions/checkout` step must set `with.persist-credentials: false`.
//
// Structure comes from the parsed YAML, so a rule 3 pattern inside a comment
// or a prose string does not fail the gate. Rule 4 scans the raw text of `run:`
// scripts, because an expression is a shell token and only the script body
// shows whether it reaches the shell.
//
// Usage: bun scripts/check-actions-pinned.ts [repository-root]

const root = Bun.argv[2] ?? `${import.meta.dir}/..`;
const patterns = [".github/workflows/**/*.{yml,yaml}", ".github/actions/**/*.{yml,yaml}"];

const files: string[] = [];
for (const pattern of patterns) {
  const matches = [...new Bun.Glob(pattern).scanSync({ cwd: root, onlyFiles: true })];
  files.push(...matches);
}
files.sort();

type Mapping = Record<string, unknown>;

const isMapping = (value: unknown): value is Mapping =>
  typeof value === "object" && value !== null && !Array.isArray(value);

const asText = (value: unknown): string | undefined => (typeof value === "string" ? value : undefined);

const USES = /^(\s*(?:-\s+)?uses:\s*)(\S+)(.*)$/;
const RUN_KEY = /^(\s*)(?:-\s+)?run:\s*(.*)$/;
const FULL_SHA = /^[0-9a-f]{40}$/;
const DOCKER_DIGEST = /^docker:\/\/.+@sha256:[0-9a-f]{64}$/;
const UNTRUSTED = /github\.(?:event\b|head_ref\b|ref_name\b|actor\b)/;

const failures: string[] = [];
let checked = 0;
let workflowCount = 0;

function isPinned(ref: string): boolean {
  if (ref.startsWith("./")) return true;
  if (ref.startsWith("docker://")) return DOCKER_DIGEST.test(ref);
  const at = ref.lastIndexOf("@");
  if (at <= 0) return false;
  const repo = ref.slice(0, at);
  const revision = ref.slice(at + 1);
  return repo.includes("/") && FULL_SHA.test(revision);
}

const unquote = (value: string): string => value.replace(/^["']|["']$/g, "");

/** Every `uses:` reference in steps (workflow jobs and composite actions). */
function collectStepUses(document: Mapping): string[] {
  const refs: string[] = [];

  const scanSteps = (steps: unknown): void => {
    if (!Array.isArray(steps)) return;
    for (const step of steps) {
      if (!isMapping(step)) continue;
      const uses = asText(step.uses)?.trim();
      if (uses) refs.push(uses);
    }
  };

  const jobs = isMapping(document.jobs) ? document.jobs : {};
  for (const job of Object.values(jobs)) {
    if (!isMapping(job)) continue;
    // A reusable-workflow call is a `uses:` too, and a moving tag on it is
    // the same supply-chain hole as one on a step.
    const jobUses = asText(job.uses)?.trim();
    if (jobUses) refs.push(jobUses);
    scanSteps(job.steps);
  }

  const runs = isMapping(document.runs) ? document.runs : undefined;
  if (runs !== undefined && asText(runs.using) === "composite") scanSteps(runs.steps);

  return refs;
}

/** Paths under which a `permissions:` value is `write-all`. */
function findWriteAll(node: unknown, path: string[]): string[][] {
  const found: string[][] = [];
  if (Array.isArray(node)) {
    node.forEach((item, index) => found.push(...findWriteAll(item, [...path, String(index)])));
    return found;
  }
  if (!isMapping(node)) return found;
  for (const [key, value] of Object.entries(node)) {
    if (key === "permissions" && value === "write-all") {
      found.push([...path, key]);
      continue;
    }
    found.push(...findWriteAll(value, [...path, key]));
  }
  return found;
}

/** True when the workflow's `on:` trigger names `event` in any spelling. */
function triggers(document: Mapping, event: string): boolean {
  const on = document.on;
  if (typeof on === "string") return on === event;
  if (Array.isArray(on)) return on.includes(event);
  if (isMapping(on)) return Object.hasOwn(on, event);
  return false;
}

/** Every `actions/checkout` step missing `with.persist-credentials: false`. */
function findPersistedCheckouts(document: Mapping): string[] {
  const found: string[] = [];

  const scanSteps = (owner: string, steps: unknown): void => {
    if (!Array.isArray(steps)) return;
    steps.forEach((step, index) => {
      if (!isMapping(step)) return;
      const uses = asText(step.uses)?.trim() ?? "";
      if (!uses.startsWith("actions/checkout@")) return;
      const withBlock = isMapping(step.with) ? step.with : undefined;
      if (withBlock?.["persist-credentials"] !== false) {
        found.push(`${owner}.steps[${index}]`);
      }
    });
  };

  const jobs = isMapping(document.jobs) ? document.jobs : {};
  for (const [jobName, job] of Object.entries(jobs)) {
    if (!isMapping(job)) continue;
    scanSteps(`jobs.${jobName}`, job.steps);
  }

  const runs = isMapping(document.runs) ? document.runs : undefined;
  if (runs !== undefined && asText(runs.using) === "composite") scanSteps("runs", runs.steps);

  return found;
}

/** Line number of the first `uses:` line carrying `ref`, or 0 when absent. */
function lineOfUses(lines: string[], ref: string): number {
  const match = lines.findIndex((line) => {
    const found = USES.exec(line);
    return found !== null && unquote(found[2] ?? "") === ref;
  });
  return match === -1 ? 0 : match + 1;
}

/** Untrusted expressions interpolated directly into shell script bodies. */
function scanRunScripts(file: string, lines: string[]): void {
  let runIndent = -1;
  for (let index = 0; index < lines.length; index++) {
    const line = lines[index] ?? "";
    let scriptLine = "";
    if (runIndent >= 0) {
      const indent = (line.match(/^\s*/) ?? [""])[0].length;
      if (line.trim() !== "" && indent <= runIndent) runIndent = -1;
      else scriptLine = line;
    }
    if (runIndent < 0 && !line.trimStart().startsWith("#")) {
      const run = RUN_KEY.exec(line);
      if (run) {
        const inline = (run[2] ?? "").trim();
        if (inline === "" || /^[|>][+-]?$/.test(inline)) runIndent = (run[1] ?? "").length;
        else scriptLine = inline;
      }
    }
    if (scriptLine === "" || scriptLine.trimStart().startsWith("#")) continue;
    for (const expr of scriptLine.matchAll(/\$\{\{([^}]*)\}\}/g)) {
      const hit = UNTRUSTED.exec(expr[1] ?? "");
      if (hit) {
        failures.push(`${file}:${index + 1}: untrusted expression "${hit[0]}" in run script; pass it through env:`);
      }
    }
  }
}

for (const file of files) {
  const text = await Bun.file(`${root}/${file}`).text();
  const lines = text.split("\n");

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

  if (file.startsWith(".github/workflows/")) {
    workflowCount += 1;
    if (!Object.hasOwn(document, "permissions")) {
      failures.push(`${file}: workflow has no top-level permissions: block`);
    }
    if (triggers(document, "pull_request_target")) {
      failures.push(`${file}: forbidden trigger pull_request_target`);
    }
  }

  for (const path of findWriteAll(document, [])) {
    failures.push(`${file}: forbidden permissions value write-all at ${path.join(".")}`);
  }

  const refs = collectStepUses(document);
  for (const ref of refs) {
    checked += 1;
    if (isPinned(ref)) continue;
    const line = lineOfUses(lines, ref);
    failures.push(`${file}${line > 0 ? `:${line}` : ""}: ${ref} is not pinned to a full commit SHA`);
  }

  for (const location of findPersistedCheckouts(document)) {
    failures.push(`${file}: ${location} uses actions/checkout without with.persist-credentials: false`);
  }

  scanRunScripts(file, lines);
}

if (files.length === 0) {
  failures.push(`${root}: no workflow or composite-action files found`);
}

if (failures.length > 0) {
  for (const failure of failures) console.error(`❌ ${failure}`);
  console.error(`\n${failures.length} workflow hardening failure(s).`);
  process.exit(1);
}

console.log(
  `✅ ${checked} action reference(s) across ${files.length} file(s) are pinned, ${workflowCount} workflow(s) declare token permissions`,
);
