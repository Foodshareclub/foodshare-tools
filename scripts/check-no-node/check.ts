/**
 * The checks for the Node.js guard.
 *
 * Everything that resolves to violations lives here: the per-line check
 * that walks each scanned file, the file collection, the `bunfig.toml`
 * checks and the per-package bunfig sweep. The analyzer turns text into
 * findings; this module decides which findings are violations.
 */

import { readdir } from "bun:fs/promises";

import type { Violation } from "./config.ts";
import { BUN_MODULE_FOR, SCANNED_DIRS, SCAN_EXTENSIONS, SCRIPT_EXTENSIONS, SKIPPED_DIRS } from "./config.ts";
import {
  isDenoAllowed,
  codeOnLine,
  isCommentLine,
  commentCommandCandidates,
  commandCandidates,
  parseBunx,
  isNativeBunx,
  isBunOnlyFile,
  nodeBuiltinImports,
  collectRootFiles,
} from "./analyzer.ts";

export function checkLine(
  file: string,
  lineNumber: number,
  line: string,
  violations: Violation[],
  templateSpans: number[],
  startsInsideTemplate: boolean,
): void {
  // A shebang pins the file to a runtime. It is a comment by syntax, but
  // it is an instruction about which runtime to use, so it is checked before
  // the comment rules below.
  if (/^#!\s*\/usr\/bin\/env\s+node\b/.test(line.trim())) {
    violations.push({
      file,
      line: lineNumber,
      text: line.trim(),
      reason: "node shebang — use `#!/usr/bin/env bun`",
    });
  }

  // A comment can still be an instruction.
  if (isCommentLine(line)) {
    for (const candidate of commentCommandCandidates(line)) {
      violations.push({
        file,
        line: lineNumber,
        text: line.trim(),
        reason: `\`${candidate.tool} ${candidate.target}\` is a Node.js command — this project runs on Bun`,
      });
    }
    return;
  }

  const isScript = SCRIPT_EXTENSIONS.some((extension) => file.endsWith(extension));
  const isYaml = /\.(ya?ml)$/.test(file);
  const seen = new Set<string>();

  for (const candidate of commandCandidates(line, isScript, isYaml)) {
    if (candidate.tool !== "bunx") {
      const key = `${candidate.tool}:${candidate.rest.slice(0, 40)}`;
      if (seen.has(key)) continue;
      seen.add(key);
      violations.push({
        file,
        line: lineNumber,
        text: line.trim(),
        reason: `\`${candidate.tool}\` invokes the Node.js toolchain — use Bun (\`bun\`, \`bunx --bun\`, \`bun run\`)`,
      });
      continue;
    }

    let { forcedBun, pkg } = parseBunx(candidate.rest);
    if (!pkg && !forcedBun && candidate.lineRest) {
      const fromLine = parseBunx(candidate.lineRest);
      pkg = fromLine.pkg;
      forcedBun = fromLine.forcedBun;
    }
    if (forcedBun) continue;
    if (pkg && isNativeBunx(pkg)) continue;

    const key = `bunx:${pkg}`;
    if (seen.has(key)) continue;
    seen.add(key);
    violations.push({
      file,
      line: lineNumber,
      text: line.trim(),
      reason: pkg
        ? `\`bunx ${pkg}\` runs on Node — use \`bunx --bun ${pkg}\`, or \`bun node_modules/<pkg>/bin/…\` for a local dependency`
        : "`bunx` without `--bun` runs on Node — use `bunx --bun <tool>`",
    });
  }

  // A workflow that installs Node is a Node toolchain, however it is spelled.
  if (/actions\/setup-node\b/.test(line)) {
    violations.push({
      file,
      line: lineNumber,
      text: line.trim(),
      reason: "`actions/setup-node` installs a Node.js toolchain — this project runs on Bun",
    });
  }

  // Deno is a second runtime, and one that is not installed on the runner
  // that builds this project's own code. It is allowed in exactly one place:
  // the Supabase Edge Functions, which run on the Edge Runtime.
  //
  // Only source is checked. A workflow that *runs* `deno` is running the edge
  // functions — the jobs that do it set `working-directory: supabase/functions`
  // — and a report that prints the name of an API is not a dependency on it.
  if (!isDenoAllowed(file) && !isYaml && !isScript && /\bDeno\.[a-zA-Z]/.test(codeOnLine(line))) {
    violations.push({
      file,
      line: lineNumber,
      text: line.trim(),
      reason:
        "`Deno.*` is the Deno runtime — it belongs only in `supabase/functions/`, which runs on the Supabase Edge Runtime",
    });
  }

  // `engines.node` in package.json is a promise that the project runs on Node.
  if (file.endsWith("package.json") && /"node"\s*:/.test(line)) {
    violations.push({
      file,
      line: lineNumber,
      text: line.trim(),
      reason: "`engines.node` declares a Node.js requirement — this project runs on Bun",
    });
  }

  // A direct `@types/node` dependency contradicts the Bun-only type surface.
  //
  // `bun-types` depends on `@types/node` — Bun's own definitions are built
  // on Node's — so it is in the tree whether or not a manifest declares it.
  // Declaring it says the project needs Node's type definitions in its own
  // right, which is exactly what `"types": ["bun"]` in tsconfig.json denies.
  if (file.endsWith("package.json") && /"@types\/node"\s*:/.test(line)) {
    violations.push({
      file,
      line: lineNumber,
      text: line.trim(),
      reason: `\`@types/node\` is a direct dependency — the type surface is Bun's (\`"types": ["bun"]\`); \`bun-types\` already brings Node's definitions in transitively`,
    });
  }

  // Bun-only code names Bun's modules, not Node's.
  if (isBunOnlyFile(file)) {
    for (const specifier of nodeBuiltinImports(line, templateSpans, startsInsideTemplate)) {
      const key = `builtin:${specifier}`;
      if (seen.has(key)) continue;
      seen.add(key);
      const replacement = specifier.startsWith("node:")
        ? (BUN_MODULE_FOR[specifier] ?? specifier.replace(/^node:/, "bun:"))
        : `bun:${specifier}`;
      violations.push({
        file,
        line: lineNumber,
        text: line.trim(),
        reason: `\`${specifier}\` is a Node builtin — this file only runs on Bun, so use \`${replacement}\``,
      });
    }
  }
}

export async function collectFiles(): Promise<string[]> {
  const files = await collectRootFiles();

  for (const dir of SCANNED_DIRS) {
    const glob = new Bun.Glob(`${dir}/**/*`);
    for await (const path of glob.scan({ cwd: "." })) {
      // Vendored and generated trees are not this project's code. Skipping
      // them keeps the scan fast and stops a dependency's own source from
      // being reported as a violation.
      if (path.includes("/node_modules/")) continue;
      if (path.includes("/.next/")) continue;
      if (!SCAN_EXTENSIONS.some((extension) => path.endsWith(extension))) continue;
      files.push(path);
    }
  }

  return files.sort();
}

/** Every directory in the tree that holds a `package.json` with scripts. */
export async function findRunnablePackages(root = "."): Promise<string[]> {
  const found: string[] = [];
  const queue: string[] = [root];

  while (queue.length > 0) {
    const dir = queue.pop() as string;
    const entries = await readdir(dir, { withFileTypes: true }).catch(() => []);
    for (const entry of entries) {
      if (!entry.isDirectory()) continue;
      if (SKIPPED_DIRS.has(entry.name)) continue;
      const child = dir === "." ? entry.name : `${dir}/${entry.name}`;
      const manifest = `${child}/package.json`;
      if (await Bun.file(manifest).exists()) {
        const pkg = JSON.parse(await Bun.file(manifest).text());
        // A package with no scripts is a published artifact, not something
        // this project runs. It needs no toolchain of its own.
        if (pkg.scripts && Object.keys(pkg.scripts).length > 0) found.push(child);
      }
      queue.push(child);
    }
  }

  return found.sort();
}

/**
 * True when a `bunfig.toml` turns Bun into the runtime for binaries.
 *
 * The setting is looked for inside the `[run]` table, because that is the
 * only table it is valid in.
 */
export async function hasBunRuntime(pkgDir: string): Promise<boolean> {
  const path = pkgDir === "." ? "bunfig.toml" : `${pkgDir}/bunfig.toml`;
  if (!(await Bun.file(path).exists())) return false;

  const text = await Bun.file(path).text();
  const runTable = /^\s*\[run\]\s*$/m.exec(text);
  if (!runTable) return false;

  const afterRunTable = text.slice(runTable.index);
  const nextTable = /^\s*\[/m.exec(afterRunTable.slice(runTable[0].length));
  const runSection = nextTable ? afterRunTable.slice(0, runTable[0].length + nextTable.index) : afterRunTable;

  return /^\s*bun\s*=\s*true\s*$/m.test(runSection);
}

/**
 * Every package that can be the working directory needs its own bunfig.
 *
 * Bun resolves `bunfig.toml` from the working directory only. A package
 * without one silently runs its binaries on Node.js whenever Node is
 * installed — the command succeeds, on the wrong runtime, and nothing in
 * the output says so.
 */
export async function checkPackageBunfigs(): Promise<Violation[]> {
  const violations: Violation[] = [];

  for (const dir of await findRunnablePackages()) {
    if (await hasBunRuntime(dir)) continue;
    violations.push({
      file: `${dir}/bunfig.toml`,
      line: 1,
      text: "(missing or missing `[run] bun = true`)",
      reason:
        "`bunfig.toml` is missing `[run] bun = true` — Bun resolves `bunfig.toml` from the working directory only, so without it this package's `node_modules/.bin/*` binaries run on Node.js",
    });
  }

  return violations;
}

/**
 * Verify `bunfig.toml` sets `[run] bun = true`.
 *
 * Without it, `bun run <binary>` executes `node_modules/.bin/<binary>` by
 * honouring the `#!/usr/bin/env node` shebang that every JavaScript CLI in
 * the ecosystem ships. The process is then Node — which is not installed, so
 * the command dies with "command not found", or, worse, silently runs on a
 * different runtime than the rest of the toolchain assumes.
 *
 * This is the single setting that decides whether the toolchain is Bun or
 * Node, and it is invisible in a diff: removing it leaves every file in the
 * repository looking correct.
 */
export async function checkBunfig(): Promise<Violation[]> {
  const violations: Violation[] = [];
  const path = "bunfig.toml";

  if (!(await Bun.file(path).exists())) {
    violations.push({
      file: path,
      line: 1,
      text: "(missing)",
      reason:
        "`bunfig.toml` is missing — without `[run] bun = true`, `bun run <binary>` executes the binary's `#!/usr/bin/env node` shebang and runs it on Node",
    });
    return violations;
  }

  const text = await Bun.file(path).text();

  // Parse the TOML minimally: find the `[run]` table and look for `bun = true`
  // inside it. A full TOML parser is not worth a dependency here, and the
  // setting has exactly one legal spelling.
  const runTable = /^\s*\[run\]\s*$/m.exec(text);
  if (!runTable) {
    violations.push({
      file: path,
      line: 1,
      text: text.trim().split("\n")[0] ?? "",
      reason: "`bunfig.toml` has no `[run]` table — add `[run]` with `bun = true` so `bun run <binary>` runs on Bun",
    });
    return violations;
  }

  const afterRunTable = text.slice(runTable.index);
  // The `[run]` table ends at the next table header. `afterRunTable` starts
  // with the `[run]` line itself, so search for the next header *after* it.
  const nextTable = /^\s*\[/m.exec(afterRunTable.slice(runTable[0].length));
  const runSection = nextTable ? afterRunTable.slice(0, runTable[0].length + nextTable.index) : afterRunTable;

  if (!/^\s*bun\s*=\s*true\s*$/m.test(runSection)) {
    violations.push({
      file: path,
      line: 1,
      text: runSection.trim().split("\n")[0] ?? "",
      reason:
        "`[run] bun = true` is not set — `bun run <binary>` would honour the binary's `#!/usr/bin/env node` shebang and run it on Node",
    });
  }

  return violations;
}
