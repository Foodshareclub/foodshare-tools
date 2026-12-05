/**
 * Line and file analysis for the Node.js guard.
 *
 * Everything here turns text and paths into small, testable findings:
 * what is prose versus code, what is inside a template literal, which
 * tokens sit in command position, and which imports name a Node builtin.
 * No file is ever read here — callers supply the text.
 */

import {
  NATIVE_BUNX,
  NODE_TOOLS,
  SCAN_EXTENSIONS,
  ROOT_EXACT_NAMES,
  NODE_SUBCOMMANDS,
  BUN_ONLY_DIRS,
  BARE_NODE_BUILTINS,
  DENO_ALLOWED_DIRS,
} from "./config.ts";

/** True when the file is one of the edge functions, where Deno is the runtime. */
export function isDenoAllowed(file: string): boolean {
  return DENO_ALLOWED_DIRS.some((dir) => file.startsWith(dir));
}

/**
 * The code on a line, with any trailing comment removed.
 *
 * A comment that mentions `Deno.serve` is describing the edge functions, not
 * depending on the Deno runtime, so the Deno rule reads the code and not the
 * prose around it.
 */
export function codeOnLine(line: string): string {
  const trimmed = line.trim();
  if (trimmed.startsWith("//") || trimmed.startsWith("*") || trimmed.startsWith("/*")) return "";
  const comment = line.indexOf("//");
  return comment === -1 ? line : line.slice(0, comment);
}

/**
 * True when a root file's name marks it as a candidate for the scan.
 *
 * A function rather than a constant because `SCAN_EXTENSIONS` is declared
 * further down the file, and a module-level constant would read it too early.
 */
export function isRootCandidate(path: string): boolean {
  if (path.endsWith(".container")) return true;
  return SCAN_EXTENSIONS.some((extension) => path.endsWith(extension));
}

/**
 * True when a root file with no extension is a script.
 *
 * `gradlew` and its neighbours carry no extension, but they are shell
 * scripts and can call anything. A `#!` on the first line is what makes a
 * file executable, so that is what is looked for.
 */
export async function isExecutableRootFile(path: string): Promise<boolean> {
  const head = await Bun.file(path).slice(0, 2).text();
  return head === "#!";
}

/** Every file in the repo root that could name a runtime. */
export async function collectRootFiles(): Promise<string[]> {
  const files: string[] = [];

  for await (const path of new Bun.Glob("*").scan({ cwd: "." })) {
    if (path.includes("/")) continue;
    if (ROOT_EXACT_NAMES.has(path)) {
      files.push(path);
      continue;
    }
    if (isRootCandidate(path)) {
      files.push(path);
      continue;
    }
    if (await isExecutableRootFile(path)) files.push(path);
  }

  return files;
}

/** Strip a whole-line comment so prose about Node is not mistaken for a command. */
export function isCommentLine(line: string): boolean {
  const trimmed = line.trimStart();
  return trimmed.startsWith("#") || trimmed.startsWith("//") || trimmed.startsWith("*");
}

/**
 * True when the text after a Node tool name is a command target.
 *
 * A path, a script file or a known subcommand all name something to run. An
 * ordinary word names nothing, so "node runtime" stays prose.
 */
export function isCommandTarget(text: string): boolean {
  const token = text.trim().split(/\s+/)[0] ?? "";
  if (!token) return false;
  if (NODE_SUBCOMMANDS.has(token)) return true;
  if (token.includes("/")) return true;
  return /\.(?:m?js|cjs|ts|tsx|sh|bash|zsh)$/.test(token);
}

/**
 * Node tools named in a comment with a command target after them.
 *
 * A comment can still be an instruction. "Run with: node scripts/x.ts" is
 * what the next developer copy-pastes, so it is a violation like any other.
 */
export function commentCommandCandidates(line: string): { tool: string; target: string }[] {
  const found: { tool: string; target: string }[] = [];
  for (const tool of NODE_TOOLS) {
    const pattern = new RegExp(`(^|[^-\\w])(${tool})(?=\\s|$|["'])`, "g");
    for (const match of line.matchAll(pattern)) {
      const index = match.index + match[1].length;
      const target =
        line
          .slice(index + tool.length)
          .trim()
          .split(/\s+/)[0] ?? "";
      if (!isCommandTarget(target)) continue;
      found.push({ tool, target });
    }
  }
  return found;
}

/** True when the token at `index` sits where a shell would start a command. */
export function isCommandPosition(line: string, index: number, isYaml = false): boolean {
  const before = line.slice(0, index).trimEnd();
  if (before === "") return true;
  // In YAML the command can sit directly behind a key — `run: npx foo` — so a
  // trailing colon is the only thing between the key and the command. Without
  // this, every inline `run:` step in a workflow slips past the guard.
  if (isYaml && before.endsWith(":")) return true;
  return (
    before.endsWith("&&") ||
    before.endsWith("||") ||
    before.endsWith(";") ||
    before.endsWith("|") ||
    before.endsWith("$(") ||
    before.endsWith("`") ||
    before.endsWith("[") ||
    before.endsWith('["') ||
    before.endsWith("['") ||
    before.endsWith('-c "') ||
    before.endsWith("-c '")
  );
}

/**
 * True when the token is part of an expression rather than a command.
 *
 * `node = value`, `node.foo`, `arr[node]` and `node: Type` are all ordinary
 * TypeScript — the identifier happens to be called "node" because these files
 * walk AST nodes. Only a token followed by an argument is a command.
 */
export function isExpressionToken(line: string, index: number, length: number): boolean {
  const rest = line.slice(index + length);
  const next = rest.trimStart()[0];
  if (next === undefined) return true; // end of line
  return "=.,:;)]}>?".includes(next);
}

/** The package a `bunx` invocation refers to, without its version specifier. */
export function stripVersion(pkg: string): string {
  const at = pkg.lastIndexOf("@");
  if (at > 0) return pkg.slice(0, at);
  return pkg;
}

/**
 * Parse the text following a `bunx` token into its package and whether Bun's
 * runtime is forced.
 *
 * Two shapes occur in this repo: the shell form (`bunx --bun <pkg> …`) and
 * the spawn form (`Bun.spawn(["bunx", "--bun", <pkg>, …])`).
 */
export function parseBunx(rest: string): { forcedBun: boolean; pkg: string } {
  // Spawn form: ["bunx", "--bun", <pkg>, …]
  const array = rest.match(/^["']?\s*,?\s*((?:\s*["'][^"']*["']\s*,?)+)/);
  if (array?.[1]) {
    const items = [...array[1].matchAll(/["']([^"']*)["']/g)].map((match) => match[1] ?? "");
    for (const item of items) {
      if (item.startsWith("-")) {
        if (item === "--bun") return { forcedBun: true, pkg: "" };
        continue;
      }
      return { forcedBun: false, pkg: stripVersion(item) };
    }
    return { forcedBun: false, pkg: "" };
  }

  // Shell form: bunx [--flags…] <pkg> [args…]
  let forcedBun = false;
  for (const token of rest.trim().split(/\s+/)) {
    if (!token) continue;
    if (token.startsWith("-")) {
      if (token === "--bun") forcedBun = true;
      continue;
    }
    return { forcedBun, pkg: stripVersion(token.replace(/^["']|["']$/g, "")) };
  }
  return { forcedBun: false, pkg: "" };
}

export function isNativeBunx(pkg: string): boolean {
  return NATIVE_BUNX.some((allowed) => pkg === allowed || pkg.startsWith(`${allowed}-`));
}

/**
 * Every place on the line where a Node tool could be launched.
 *
 * Two sources: bare tokens in command position (shell scripts, YAML hook
 * commands, Dockerfile directives) and string literals that begin with a
 * Node tool (TypeScript that spawns a command).
 */
export function commandCandidates(
  line: string,
  isScript: boolean,
  isYaml = false,
): { tool: string; rest: string; lineRest: string }[] {
  const candidates: { tool: string; rest: string; lineRest: string }[] = [];

  for (const tool of [...NODE_TOOLS, "bunx"]) {
    const pattern = new RegExp(`(^|[^-\\w])(${tool})(?=\\s|$|["'])`, "g");
    for (const match of line.matchAll(pattern)) {
      const index = match.index + match[1].length;
      if (!isCommandPosition(line, index, isYaml)) continue;
      if (isExpressionToken(line, index, tool.length)) continue;
      candidates.push({
        tool,
        rest: line.slice(index + tool.length),
        lineRest: "",
      });
    }
  }

  if (isScript) {
    for (const match of line.matchAll(/(["'`])((?:\\.|(?!\1)[^\\])*)\1/g)) {
      const content = match[2] ?? "";
      // A command has arguments. A bare tool name in a string is a type
      // literal (`type: "node" | "way"`), not an invocation.
      const lead = content.match(/^\s*(node|npm|npx|pnpm|yarn|bunx)(?=\s+\S)/);
      if (!lead?.[1]) continue;
      const tool = lead[1];
      // `node:fs` and friends are module specifiers, not the Node runtime.
      if (tool === "node" && content.slice(lead[0].length).startsWith(":")) continue;
      candidates.push({
        tool,
        rest: content.slice(lead[0].length),
        // The package of a spawn form ("bunx" as its own array element) only
        // appears in the next literal, so keep the rest of the line too.
        lineRest: line.slice(match.index + match[0].length),
      });
    }
  }

  return candidates;
}

/** True when the file lives in a directory that only ever runs on Bun. */
export function isBunOnlyFile(file: string): boolean {
  return BUN_ONLY_DIRS.some((dir) => file.startsWith(`${dir}/`));
}

/**
 * The character offsets at which template literals open and close.
 *
 * A template literal holds *data*, not code that this file runs. The WASM
 * build engine, for example, emits a loader as a string; that loader is
 * source for a different project (the web app), and the web app has its own
 * policy about which builtin spellings its own source may use. Flagging the
 * generated text would be flagging another project's code.
 *
 * The template can span several lines, so the scan runs over the whole file
 * and records every backtick that opens or closes one. Escaped backticks
 * (`` \` ``) are skipped.
 */
export function findTemplateLiteralSpans(text: string): number[] {
  const spans: number[] = [];
  for (let i = 0; i < text.length; i++) {
    if (text[i] === "\\") {
      i++; // skip the escaped character
      continue;
    }
    if (text[i] === "`") spans.push(i);
  }
  return spans;
}

/** True when `index` falls between an opening and a closing backtick. */
export function isInsideTemplateLiteral(templateSpans: number[], index: number): boolean {
  // The spans alternate: open, close, open, close. An odd count of spans
  // before `index` means the position is inside a template.
  let count = 0;
  for (const span of templateSpans) {
    if (span >= index) break;
    count++;
  }
  return count % 2 === 1;
}

/**
 * Node builtins imported by a Bun-only file.
 *
 * Two shapes matter: the prefixed `node:fs` and the bare `fs`. Both name a
 * Node builtin module, and in code that only ever runs on Bun the `bun:`
 * spelling is the native one.
 */
export function nodeBuiltinImports(line: string, templateSpans: number[], startsInsideTemplate: boolean): string[] {
  const found: string[] = [];
  const pattern = /(?:from\s+|import\s+|require\(\s*)["']((?:node:)?[a-z_][a-z0-9_]*(?:\/[a-z_]+)*)["']/g;
  for (const match of line.matchAll(pattern)) {
    const specifier = match[1];
    if (!specifier) continue;
    // A specifier inside a template literal is generated source for another
    // project, not an import this file performs. The template may have opened
    // on an earlier line, in which case the whole line is template text.
    if (startsInsideTemplate || isInsideTemplateLiteral(templateSpans, match.index)) continue;
    if (specifier.startsWith("node:")) {
      found.push(specifier);
      continue;
    }
    const root = specifier.split("/")[0] ?? "";
    if (root && BARE_NODE_BUILTINS.has(root)) found.push(specifier);
  }
  return found;
}
