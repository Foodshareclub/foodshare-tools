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
//
// Usage: bun scripts/check-actions-pinned.ts

const root = `${import.meta.dir}/..`;
const patterns = [".github/workflows/**/*.{yml,yaml}", ".github/actions/**/*.{yml,yaml}"];

const files: string[] = [];
for (const pattern of patterns) {
  const matches = [...new Bun.Glob(pattern).scanSync({ cwd: root, onlyFiles: true })];
  files.push(...matches);
}
files.sort();

const USES = /^(\s*(?:-\s+)?uses:\s*)(\S+)(.*)$/;
const RUN_KEY = /^(\s*)(?:-\s+)?run:\s*(.*)$/;
const FULL_SHA = /^[0-9a-f]{40}$/;
const DOCKER_DIGEST = /^docker:\/\/.+@sha256:[0-9a-f]{64}$/;
const UNTRUSTED = /github\.(?:event\b|head_ref\b|ref_name\b|actor\b)/;

const failures: string[] = [];
let checked = 0;
let workflowCount = 0;
const DANGEROUS = [/\bwrite-all\b/, /^\s*pull_request_target:/m];

function isPinned(ref: string): boolean {
  if (ref.startsWith("./")) return true;
  if (ref.startsWith("docker://")) return DOCKER_DIGEST.test(ref);
  const at = ref.lastIndexOf("@");
  if (at <= 0) return false;
  const repo = ref.slice(0, at);
  const revision = ref.slice(at + 1);
  return repo.includes("/") && FULL_SHA.test(revision);
}

for (const file of files) {
  const text = await Bun.file(`${root}/${file}`).text();
  const lines = text.split("\n");
  if (file.startsWith(".github/workflows/")) {
    workflowCount += 1;
    if (!/^permissions:/m.test(text)) {
      failures.push(`${file}: workflow has no top-level permissions: block`);
    }
    for (const pattern of DANGEROUS) {
      const hit = pattern.exec(text);
      if (hit) failures.push(`${file}: forbidden pattern ${JSON.stringify(hit[0].trim())}`);
    }
  }
  let runIndent = -1;
  for (let index = 0; index < lines.length; index++) {
    const line = lines[index];
    let scriptLine = "";
    if (runIndent >= 0) {
      const indent = (line.match(/^\s*/) ?? [""])[0].length;
      if (line.trim() !== "" && indent <= runIndent) runIndent = -1;
      else scriptLine = line;
    }
    if (runIndent < 0 && !line.trimStart().startsWith("#")) {
      const run = RUN_KEY.exec(line);
      if (run) {
        const inline = run[2].trim();
        if (inline === "" || /^[|>][+-]?$/.test(inline)) runIndent = run[1].length;
        else scriptLine = inline;
      }
    }
    if (scriptLine !== "" && !scriptLine.trimStart().startsWith("#")) {
      for (const expr of scriptLine.matchAll(/\$\{\{([^}]*)\}\}/g)) {
        const hit = UNTRUSTED.exec(expr[1]);
        if (hit) {
          failures.push(`${file}:${index + 1}: untrusted expression "${hit[0]}" in run script; pass it through env:`);
        }
      }
    }
    if (line.trimStart().startsWith("#")) continue;
    const match = USES.exec(line);
    if (!match) continue;
    checked += 1;
    const ref = match[2];
    if (!isPinned(ref)) {
      failures.push(`${file}:${index + 1}: ${ref} is not pinned to a full commit SHA`);
    }
  }
}

if (failures.length > 0) {
  for (const failure of failures) console.error(`❌ ${failure}`);
  console.error(`\n${failures.length} workflow hardening failure(s).`);
  process.exit(1);
}

console.log(
  `✅ ${checked} action reference(s) across ${files.length} file(s) are pinned, ${workflowCount} workflow(s) declare token permissions`,
);
