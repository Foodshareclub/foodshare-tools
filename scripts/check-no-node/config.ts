/**
 * Shared tables, constants and types for the Node.js guard.
 *
 * This file holds the guard's data: the directories it scans, the
 * spellings it rewrites, the tools it looks for. Every value here is
 * referenced from the analyzer and the checkers, so the whole guard
 * shares one source of truth for the same list — no drift, no copies.
 */

/**
 * Packages whose `bunx` invocation is allowed without `--bun`.
 *
 * Empty, and deliberately so.
 *
 * This list used to exempt Biome and oxlint on the grounds that they "ship a
 * Rust binary per platform; the npm package is only a launcher, so `bunx`
 * never touches Node". The conclusion was wrong, and it was wrong in the
 * direction that matters: the launcher *is* the thing that runs, and it is
 * JavaScript.
 *
 *   @biomejs/biome/bin/biome   #!/usr/bin/env node
 *     const { platform, arch, env, version, release } = process;
 *     const { execSync } = require("child_process");
 *
 *   oxlint/bin/oxlint           #!/usr/bin/env node
 *     import "../dist/cli.js";
 *
 * Both spawn a native binary, but only after a Node script has already run.
 * `bunx` honours the shebang of the package it resolves — `[run] bun = true`
 * in `bunfig.toml` does not reach it — so `bunx @biomejs/biome` executes that
 * launcher on Node.js.
 *
 * There is no package that earns this exemption: a native binary that is
 * invoked directly (`bun node_modules/<pkg>/bin/<native>`) is not launched by
 * a script at all, and a package with a Node launcher needs `--bun`.
 */
export const NATIVE_BUNX: string[] = [];

export const NODE_TOOLS = ["node", "npm", "npx", "pnpm", "yarn"];

/**
 * Code that only ever executes on Bun, and therefore names Bun's own modules.
 *
 * `bun:fs`, `bun:path`, `bun:os` and `bun:crypto` are Bun's spellings of the
 * standard library modules — the same API, resolved by Bun rather than Node.
 * In code that only ever runs on Bun, naming Bun's modules states that
 * dependency instead of implying a Node one.
 */
export const BUN_ONLY_DIRS = ["scripts", "tools", "types", "supabase/oracle", "packages"];

/**
 * The one place Deno is allowed.
 *
 * The Supabase Edge Functions run on the Supabase Edge Runtime, which *is*
 * Deno: `Deno.serve`, `Deno.env` and `Deno.test` are load-bearing there and
 * cannot be ported. `packages/functions` is the wrapper that tests them, and
 * `volumes/functions` is a symlink to the same tree.
 *
 * Everywhere else, Deno is a second runtime where there should be one — and
 * one that is not installed on the runner that builds this project's own
 * code. The oracle, the scripts and the packages all run on Bun.
 */
export const DENO_ALLOWED_DIRS: string[] = [];

/** The `bun:` module that replaces each `node:` builtin. */
export const BUN_MODULE_FOR: Record<string, string> = {
  "node:path": "bun:path",
  "node:fs": "bun:fs",
  "node:fs/promises": "bun:fs/promises",
  "node:os": "bun:os",
  "node:crypto": "bun:crypto",
  "node:util": "bun:util",
  "node:dns/promises": "bun:dns/promises",
};

/**
 * Node builtins that may be imported without a prefix.
 *
 * A bare `import ... from "fs"` resolves to the Node builtin under `tsc` and
 * to the same module under Bun, but it reads as a Node dependency and is the
 * form the `node:`-prefixed rule exists to catch.
 */
export const BARE_NODE_BUILTINS = new Set([
  "assert",
  "buffer",
  "child_process",
  "cluster",
  "crypto",
  "dns",
  "dgram",
  "events",
  "fs",
  "http",
  "https",
  "inspector",
  "module",
  "net",
  "os",
  "path",
  "perf_hooks",
  "process",
  "punycode",
  "querystring",
  "readline",
  "repl",
  "stream",
  "string_decoder",
  "timers",
  "tty",
  "url",
  "util",
  "v8",
  "vm",
  "wasi",
  "worker_threads",
  "zlib",
]);

/**
 * Root-level files that carry the toolchain, found rather than listed.
 *
 * A hard-coded list goes stale the moment someone adds a Dockerfile or a
 * compose file, and the gap is invisible in review — the new file looks
 * covered because a sibling file is. Every file in the repo root that could
 * name a runtime is scanned instead.
 */
export const ROOT_EXACT_NAMES = new Set([
  "Caddyfile",
  "Containerfile",
  "Dockerfile",
  "Makefile",
  "Procfile",
  "justfile",
]);

export const SCANNED_DIRS = [
  "scripts",
  "tools",
  "types",
  "supabase/oracle",
  "packages",
  // A standalone Next.js app with its own lockfile and its own toolchain.
  "crates/web",
  ".github/workflows",
];

export const SCAN_EXTENSIONS = [".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".sh", ".yml", ".yaml", ".json", ".toml"];

export const SCRIPT_EXTENSIONS = [".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs"];

export type Violation = { file: string; line: number; text: string; reason: string };

/**
 * Node subcommands that name an invocation rather than a concept.
 *
 * "the node runtime" is prose. "npm install" is an instruction, and an
 * instruction written in a comment is still an instruction — it is what the
 * next developer copy-pastes. The two are told apart by what follows the
 * tool name.
 */
export const NODE_SUBCOMMANDS = new Set([
  "add",
  "audit",
  "build",
  "cache",
  "ci",
  "create",
  "dedupe",
  "dev",
  "dlx",
  "doctor",
  "exec",
  "fund",
  "help",
  "init",
  "install",
  "link",
  "ls",
  "outdated",
  "pack",
  "ping",
  "pr",
  "publish",
  "remove",
  "run",
  "start",
  "test",
  "unlink",
  "update",
  "upgrade",
  "why",
  "x",
]);

/**
 * Directories that never hold a JavaScript package this project runs.
 *
 * Skipped when looking for `package.json` files, so the check does not walk
 * `node_modules` or a build output tree.
 */
export const SKIPPED_DIRS = new Set([
  ".build",
  ".git",
  ".next",
  ".output",
  ".turbo",
  "DerivedData",
  "artifacts",
  "coverage",
  "dist",
  "node_modules",
  "out",
  "target",
  "vendor",
]);
