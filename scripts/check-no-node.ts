#!/usr/bin/env bun
// Guard this project's toolchain against Node.js creeping back in.
//
// The project runs on Bun end to end: Bun is the package manager, the script
// runner, the TypeScript executor, the test runner and the type checker.
// Three things silently reintroduce Node:
//
//   1. `bun run <binary>` — without `[run] bun = true` in `bunfig.toml`, Bun
//      executes `node_modules/.bin/<binary>` by honouring the
//      `#!/usr/bin/env node` shebang that every JavaScript CLI in the
//      ecosystem ships. The process is then Node — which is not installed, so
//      the command dies with "command not found" (or, worse, silently runs on
//      a different runtime than the rest of the toolchain assumes).
//
//   2. `bunx <tool>` — unlike `bun run <script>` and `bun <bin>`, `bunx` does
//      NOT honour bunfig.toml's `[run] bun = true`. It reads the shebang of
//      the installed package instead, so `bunx eslint` executes ESLint on
//      Node. `bunx --bun <tool>` forces Bun's runtime.
//
//   3. An explicit `node`/`npm`/`npx` invocation.
//
//   4. A `node:`-prefixed import, or a bare Node builtin import, in code that
//      only ever runs on Bun. See BUN_ONLY_DIRS.
//
// Deliberately NOT flagged:
//
//   - `deno`. The Supabase Edge Functions run on Deno's runtime — that is a
//     platform constraint, not a Node dependency.
//
//   - `NODE_ENV` and other environment variable names.
//
//   - `bunx` invocations of packages that ship platform-native binaries and
//     therefore never execute on Node. These are listed in NATIVE_BUNX.
//
// Usage: bun scripts/check-no-node.ts

// Module layout:
//
//   scripts/check-no-node.ts          entry point — the wiring (this file)
//   scripts/check-no-node/config.ts   the tables: directories, spellings, tools
//   scripts/check-no-node/analyzer.ts line/file analysis → findings
//   scripts/check-no-node/check.ts    per-line check + bunfig checks
//   scripts/check-no-node/report.ts   the final report and the exit code
//
// The facade does no analysis of its own: it collects the files, walks
// each line through the analyzer, and lets the checks and the report do
// the rest. See scripts/check-no-node/README.md for the full map.

import { collectFiles, checkLine, checkBunfig, checkPackageBunfigs } from "./check-no-node/check.ts";
import { findTemplateLiteralSpans, isInsideTemplateLiteral } from "./check-no-node/analyzer.ts";
import { reportViolations } from "./check-no-node/report.ts";
import type { Violation } from "./check-no-node/config.ts";

const violations: Violation[] = [];
const files = (await collectFiles()).filter(
  // The guard necessarily contains the very patterns it looks for, so its
  // own files — the facade and the modules under scripts/check-no-node/ —
  // are excluded from the scan rather than reported and skipped.
  (file) => file !== "scripts/check-no-node.ts" && !file.startsWith("scripts/check-no-node/"),
);

for (const file of files) {
  const text = await Bun.file(file).text();
  const templateSpans = findTemplateLiteralSpans(text);
  let offset = 0;
  for (const [index, line] of text.split("\n").entries()) {
    // The template scan works on whole-file offsets. Shift the spans into
    // this line's coordinate space, and keep the ones that opened on an
    // earlier line as "already inside" so a multi-line template is not
    // mistaken for code.
    const lineSpans: number[] = [];
    let carriedInside = false;
    for (const span of templateSpans) {
      if (span < offset) {
        // A span that closed before this line: it opened and closed here.
        continue;
      }
      if (span >= offset + line.length) break;
      lineSpans.push(span - offset);
    }
    if (isInsideTemplateLiteral(templateSpans, offset)) carriedInside = true;

    checkLine(file, index + 1, line, violations, lineSpans, carriedInside);
    offset += line.length + 1;
  }
}

violations.push(...(await checkBunfig()));
violations.push(...(await checkPackageBunfigs()));

reportViolations(violations, files.length);
