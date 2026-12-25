import { expect, test } from "bun:test";
import { mkdir, mkdtemp, rm, writeFile } from "bun:fs/promises";
import { tmpdir } from "bun:os";
import { dirname, join } from "bun:path";

// The hardening gate is the only thing that stops a moving action tag or an
// over-broad token from coming back. A regression here would be invisible:
// CI would stay green while the rule stopped firing. These tests drive the
// real entry point against a temporary repository root.
const checker = new URL("../check-actions-pinned.ts", import.meta.url).pathname;

const SHA = "0123456789abcdef0123456789abcdef01234567";
const PINNED = `actions/checkout@${SHA}`;
const DIGEST = `docker://ghcr.io/example/tool@sha256:${"a".repeat(64)}`;
const SAFE_CHECKOUT = `      - uses: ${PINNED}\n        with:\n          persist-credentials: false\n`;

const WORKFLOW_HEADER = `name: sample
on: push
permissions:
  contents: read
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
`;

async function runTree(files: Record<string, string>): Promise<{ code: number | null; out: string; err: string }> {
  const root = await mkdtemp(join(tmpdir(), "actions-pinned-"));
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

const step = (uses: string): string =>
  uses.startsWith("actions/checkout@")
    ? `      - uses: ${uses}\n        with:\n          persist-credentials: false\n`
    : `      - uses: ${uses}\n`;

test("a pinned workflow with read permissions passes", async () => {
  const { code, out, err } = await runWorkflow(`${WORKFLOW_HEADER}${step(PINNED)}`);
  expect(err).toBe("");
  expect(out).toContain("1 action reference(s) across 1 file(s) are pinned");
  expect(code).toBe(0);
});

test("local actions and digest-pinned docker images pass", async () => {
  const { code, err } = await runWorkflow(
    `${WORKFLOW_HEADER}${step("./.github/actions/local")}${step(PINNED)}${step(DIGEST)}`,
  );
  expect(err).toBe("");
  expect(code).toBe(0);
});

test("a mutable tag fails", async () => {
  const { code, err } = await runWorkflow(`${WORKFLOW_HEADER}${step("actions/checkout@v4")}`);
  expect(code).toBe(1);
  expect(err).toContain("actions/checkout@v4 is not pinned to a full commit SHA");
});

test("a docker tag without a digest fails", async () => {
  const { code, err } = await runWorkflow(`${WORKFLOW_HEADER}${step("docker://ghcr.io/example/tool:latest")}`);
  expect(code).toBe(1);
  expect(err).toContain("not pinned to a full commit SHA");
});

test("a reusable-workflow call must be pinned too", async () => {
  const workflow = `name: sample
on: push
permissions: {}
jobs:
  call:
    uses: example/org/.github/workflows/ci.yml@v1
`;
  const { code, err } = await runWorkflow(workflow);
  expect(code).toBe(1);
  expect(err).toContain("example/org/.github/workflows/ci.yml@v1 is not pinned");
});

test("a workflow without a top-level permissions block fails", async () => {
  const workflow = `name: sample
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
${step(PINNED)}`;
  const { code, err } = await runWorkflow(workflow);
  expect(code).toBe(1);
  expect(err).toContain("no top-level permissions: block");
});

test("job-level permissions do not satisfy the top-level rule", async () => {
  const workflow = `name: sample
on: push
jobs:
  build:
    runs-on: ubuntu-latest
    permissions:
      contents: read
    steps:
${step(PINNED)}`;
  const { code, err } = await runWorkflow(workflow);
  expect(code).toBe(1);
  expect(err).toContain("no top-level permissions: block");
});

test("an empty permissions map denies everything and passes", async () => {
  const workflow = `name: sample
on: push
permissions: {}
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
${step(PINNED)}`;
  const { code, err } = await runWorkflow(workflow);
  expect(err).toBe("");
  expect(code).toBe(0);
});

test("write-all at the workflow or job level fails", async () => {
  const top = await runWorkflow(
    `name: sample\non: push\npermissions: write-all\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n${step(PINNED)}`,
  );
  expect(top.code).toBe(1);
  expect(top.err).toContain("forbidden permissions value write-all at permissions");

  const job = await runWorkflow(
    `name: sample\non: push\npermissions: read-all\njobs:\n  build:\n    runs-on: ubuntu-latest\n    permissions: write-all\n    steps:\n${step(PINNED)}`,
  );
  expect(job.code).toBe(1);
  expect(job.err).toContain("forbidden permissions value write-all at jobs.build.permissions");
});

test("write-all in a comment or prose string does not fail", async () => {
  const workflow = `name: sample
# Never use write-all here.
on: push
permissions:
  contents: read
env:
  NOTE: "write-all"
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
${step(PINNED)}`;
  const { code, err } = await runWorkflow(workflow);
  expect(err).toBe("");
  expect(code).toBe(0);
});

test("pull_request_target fails in mapping, list or scalar form", async () => {
  const mapping = await runWorkflow(
    `name: sample\non:\n  pull_request_target:\n    types: [opened]\npermissions: {}\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n${step(PINNED)}`,
  );
  expect(mapping.code).toBe(1);
  expect(mapping.err).toContain("forbidden trigger pull_request_target");

  const list = await runWorkflow(
    `name: sample\non: [push, pull_request_target]\npermissions: {}\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n${step(PINNED)}`,
  );
  expect(list.code).toBe(1);
  expect(list.err).toContain("forbidden trigger pull_request_target");

  const scalar = await runWorkflow(
    `name: sample\non: pull_request_target\npermissions: {}\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n${step(PINNED)}`,
  );
  expect(scalar.code).toBe(1);
  expect(scalar.err).toContain("forbidden trigger pull_request_target");
});

test("pull_request_target in a comment does not fail", async () => {
  const workflow = `name: sample
# pull_request_target runs with a write token; never add it.
on: pull_request
permissions:
  contents: read
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
${step(PINNED)}`;
  const { code, err } = await runWorkflow(workflow);
  expect(err).toBe("");
  expect(code).toBe(0);
});

test("an untrusted expression inside a block run script fails", async () => {
  const workflow = `${WORKFLOW_HEADER}${step(PINNED)}      - name: echo
        run: |
          echo "\${{ github.event.pull_request.title }}"
`;
  const { code, err } = await runWorkflow(workflow);
  expect(code).toBe(1);
  expect(err).toContain('untrusted expression "github.event" in run script');
});

test("an untrusted expression inside an inline run script fails", async () => {
  const workflow = `${WORKFLOW_HEADER}${step(PINNED)}      - run: echo "\${{ github.head_ref }}"
`;
  const { code, err } = await runWorkflow(workflow);
  expect(code).toBe(1);
  expect(err).toContain('untrusted expression "github.head_ref" in run script');
});

test("an expression passed through env and read as a variable in run passes", async () => {
  const workflow = `${WORKFLOW_HEADER}${step(PINNED)}      - name: safe
        env:
          TITLE: \${{ github.event.pull_request.title }}
        run: echo "\$TITLE"
`;
  const { code, err } = await runWorkflow(workflow);
  expect(err).toBe("");
  expect(code).toBe(0);
});

test("an untrusted expression in a run script comment does not fail", async () => {
  const workflow = `${WORKFLOW_HEADER}${step(PINNED)}      - run: |
          # \${{ github.event.pull_request.title }}
          echo ok
`;
  const { code, err } = await runWorkflow(workflow);
  expect(err).toBe("");
  expect(code).toBe(0);
});

test("a composite action is checked for pinned uses", async () => {
  const action = `name: sample
description: sample
runs:
  using: composite
  steps:
    - uses: actions/setup-bun@v2
      shell: bash
      run: echo ok
`;
  const { code, err } = await runTree({ ".github/actions/setup/action.yml": action });
  expect(code).toBe(1);
  expect(err).toContain("actions/setup-bun@v2 is not pinned");
});

test("a pinned composite action passes without declaring workflow permissions", async () => {
  const action = `name: sample
description: sample
runs:
  using: composite
  steps:
    - uses: ${PINNED}
      with:
        persist-credentials: false
      shell: bash
      run: echo ok
`;
  const { code, out, err } = await runTree({ ".github/actions/setup/action.yml": action });
  expect(err).toBe("");
  expect(out).toContain("0 workflow(s) declare token permissions");
  expect(code).toBe(0);
});

test("actions/checkout without persist-credentials: false fails", async () => {
  const { code, err } = await runWorkflow(`${WORKFLOW_HEADER}      - uses: ${PINNED}\n`);
  expect(code).toBe(1);
  expect(err).toContain("without with.persist-credentials: false");
});

test("actions/checkout with persist-credentials: true fails", async () => {
  const { code, err } = await runWorkflow(
    `${WORKFLOW_HEADER}      - uses: ${PINNED}\n        with:\n          persist-credentials: true\n`,
  );
  expect(code).toBe(1);
  expect(err).toContain("without with.persist-credentials: false");
});

test("actions/checkout in a composite action without persist-credentials: false fails", async () => {
  const action = `name: sample
description: sample
runs:
  using: composite
  steps:
    - uses: ${PINNED}
      shell: bash
      run: echo ok
`;
  const { code, err } = await runTree({ ".github/actions/setup/action.yml": action });
  expect(code).toBe(1);
  expect(err).toContain("runs.steps[0] uses actions/checkout without with.persist-credentials: false");
});

test("invalid YAML fails instead of being skipped", async () => {
  const { code, err } = await runTree({ ".github/workflows/ci.yml": "name: [unterminated\n" });
  expect(code).toBe(1);
  expect(err).toContain("not valid YAML");
});

test("a repository with no workflow files fails instead of passing vacuously", async () => {
  const { code, err } = await runTree({ "README.md": "nothing here\n" });
  expect(code).toBe(1);
  expect(err).toContain("no workflow or composite-action files found");
});
