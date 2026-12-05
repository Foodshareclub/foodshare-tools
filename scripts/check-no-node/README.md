# Module layout — the Node.js guard

The guard guards this project's toolchain against Node.js creeping back in.
It is a single entry point (`scripts/check-no-node.ts`) with the rest in
this directory.

| File | Concern | What it owns |
| --- | --- | --- |
| `scripts/check-no-node.ts` | entry point | the wiring: collect files, walk each line, call the checks, print the report |
| `config.ts` | data | the tables — directories scanned, `node:` → `bun:` rewrites, tools, subcommands, skipped dirs, the `Violation` type |
| `analyzer.ts` | line/file analysis | turning text and paths into findings — prose vs code, template literals, command position, builtin imports, root files. No file is ever read here |
| `check.ts` | the checks | the per-line check, file collection, `bunfig.toml` checks (root + every runnable package) |
| `report.ts` | output | the final report and the exit code — what a green run prints, what a failing run prints |

The guard's own files — the facade and everything under this directory —
are excluded from the scan, because the guard necessarily contains the
very patterns it looks for. The facade filters them out of the file list
before counting, so the report's file count is the number of files actually
analyzed.

## How the split is verified

- `bun run check:no-node` — the guard itself (green = no Node.js usage).
- `bun test scripts/__tests__/check-no-node.test.ts` — the guard's tables and scan shape, imported from `config.ts`.
- `bun run check:bun-modules` — the guard's advice vs `types/bun-modules.d.ts`, read from `config.ts`.
- `bun run type-check` — typecheck.

The drift check and the script test read the guard's tables through its
module, so a table that changes without the checks changing fails the gate.
