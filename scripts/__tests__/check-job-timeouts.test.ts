import { expect, test } from "bun:test";
import { mkdir, mkdtemp, rm, writeFile } from "bun:fs/promises";
import { tmpdir } from "bun:os";
import { dirname, join } from "bun:path";

// The timeout gate is the only thing that stops a runner job shipping
// without a reviewed timeout bound. A regression here would be invisible:
// CI would stay green while the rule stopped firing. These tests drive the
// real entry point against a temporary repository root.
const checker = new URL("../check-job-timeouts.ts", import.meta.url).pathname;

async function runTree(files: Record<string, string>): Promise<{ code: number | null; out: string; err: string }> {
  const root = await mkdtemp(join(tmpdir(), "check-job-timeouts-"));
  try {
    for (const [path, content] of Object.entries(files)) {
      const full = join(root, path);
      await mkdir(dirname(full), { recursive: true });
      await writeFile(full, content);
    }
    const result = Bun.spawnSync([process.execPath, checker, root], {
      stdout: "pipe",
      stderr: "pipe",
    });
    return { code: result.exitCode, out: result.stdout.toString(), err: result.stderr.toString() };
  } finally {
    await rm(root, { recursive: true, force: true });
  }
}

async function runWorkflow(workflow: string): Promise<{ code: number | null; out: string; err: string }> {
  return runTree({ ".github/workflows/ci.yml": workflow });
}

// A runner job with the given raw `timeout-minutes:` line (or none, when
// `timeoutLine` is undefined).
const runnerJob = (timeoutLine?: string): string =>
  `name: sample
on: push
jobs:
  build:
    runs-on: ubuntu-latest
${timeoutLine === undefined ? "" : `    ${timeoutLine}\n`}    steps:
      - run: echo ok
`;

const callerJob = (timeoutLine?: string): string =>
  `name: sample
on: push
jobs:
  call:
    uses: example/org/.github/workflows/ci.yml@v1
${timeoutLine === undefined ? "" : `    ${timeoutLine}\n`}`;

const SUCCESS = "have caller-exempt timeout bounds";

test("runs-on jobs with integer timeouts 1, 30 and 360 pass", async () => {
  for (const value of [1, 30, 360]) {
    const { code, out, err } = await runWorkflow(runnerJob(`timeout-minutes: ${value}`));
    expect(err).toBe("");
    expect(out).toContain(SUCCESS);
    expect(code).toBe(0);
  }
});

test("a caller job without timeout-minutes passes", async () => {
  const { code, out, err } = await runWorkflow(callerJob());
  expect(err).toBe("");
  expect(out).toContain(SUCCESS);
  expect(code).toBe(0);
});

test("a mixed caller and runner file passes", async () => {
  const workflow = `name: sample
on: push
jobs:
  call:
    uses: example/org/.github/workflows/ci.yml@v1
  build:
    runs-on: ubuntu-latest
    timeout-minutes: 30
    steps:
      - run: echo ok
`;
  const { code, out, err } = await runWorkflow(workflow);
  expect(err).toBe("");
  expect(out).toContain(SUCCESS);
  expect(code).toBe(0);
});

test("a runs-on job with no timeout-minutes fails", async () => {
  const { code, err } = await runWorkflow(runnerJob());
  expect(code).toBe(1);
  expect(err).toContain(".github/workflows/ci.yml:build");
});

test("a runs-on job with a quoted or non-numeric timeout fails", async () => {
  for (const timeoutLine of [`timeout-minutes: "30"`, `timeout-minutes: '30'`, `timeout-minutes: "soon"`]) {
    const { code, err } = await runWorkflow(runnerJob(timeoutLine));
    expect(code).toBe(1);
    expect(err).toContain(".github/workflows/ci.yml:build");
  }
});

test("a runs-on job with null or boolean timeout fails", async () => {
  for (const timeoutLine of [`timeout-minutes: null`, `timeout-minutes: true`]) {
    const { code, err } = await runWorkflow(runnerJob(timeoutLine));
    expect(code).toBe(1);
    expect(err).toContain(".github/workflows/ci.yml:build");
  }
});

test("a runs-on job with 0, negative, float or >360 timeout fails", async () => {
  for (const timeoutLine of [
    `timeout-minutes: 0`,
    `timeout-minutes: -5`,
    `timeout-minutes: 1.5`,
    `timeout-minutes: 30.5`,
    `timeout-minutes: 361`,
  ]) {
    const { code, err } = await runWorkflow(runnerJob(timeoutLine));
    expect(code).toBe(1);
    expect(err).toContain(".github/workflows/ci.yml:build");
  }
});

test("a caller job with any timeout-minutes value fails", async () => {
  for (const timeoutLine of [
    `timeout-minutes: 30`,
    `timeout-minutes: "30"`,
    `timeout-minutes: null`,
    `timeout-minutes: 0`,
  ]) {
    const { code, err } = await runWorkflow(callerJob(timeoutLine));
    expect(code).toBe(1);
    expect(err).toContain(".github/workflows/ci.yml:call");
  }
});

test("a job with both uses: and runs-on: fails, with or without a timeout", async () => {
  const withTimeout = `name: sample
on: push
jobs:
  both:
    uses: example/org/.github/workflows/ci.yml@v1
    runs-on: ubuntu-latest
    timeout-minutes: 30
`;
  const withoutTimeout = `name: sample
on: push
jobs:
  both:
    uses: example/org/.github/workflows/ci.yml@v1
    runs-on: ubuntu-latest
`;
  for (const workflow of [withTimeout, withoutTimeout]) {
    const { code, err } = await runWorkflow(workflow);
    expect(code).toBe(1);
    expect(err).toContain(".github/workflows/ci.yml:both");
  }
});

test("a job with neither uses: nor runs-on: fails", async () => {
  const workflow = `name: sample
on: push
jobs:
  orphan:
    steps:
      - run: echo ok
`;
  const { code, err } = await runWorkflow(workflow);
  expect(code).toBe(1);
  expect(err).toContain(".github/workflows/ci.yml:orphan");
});

test("invalid YAML fails instead of being skipped", async () => {
  const { code, err } = await runTree({ ".github/workflows/ci.yml": "name: [unterminated\n" });
  expect(code).toBe(1);
  expect(err).toContain(".github/workflows/ci.yml");
  expect(err).toContain("not valid YAML");
});

test("a job that is not a YAML mapping fails", async () => {
  const { code, err } = await runTree({
    ".github/workflows/ci.yml": "name: sample\non: push\njobs:\n  build: scalar\n",
  });
  expect(code).toBe(1);
  expect(err).toContain(".github/workflows/ci.yml:build");
});
