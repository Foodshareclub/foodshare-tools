//
//  detect-affected-crates.ts
//  foodshare-tools — affected-crate classifier for the scoped cargo test leg
//  (decision t_cd312ef5 comment 4810; card t_4de2c8f0).
//
//  Binding rules (tools test leg, PR events only):
//  1. affected crates = crates whose files changed (crates/<name>/ prefix)
//     + transitive workspace dependents via `cargo metadata`.
//  2. Root-level change (Cargo.toml, Cargo.lock, rust-toolchain*, scripts/**,
//     .github/**, package.json, bun.lock) → FULL workspace.
//  3. Non-PR event, unresolvable base, ANY classifier error → FULL workspace.
//     The script must NEVER fail the build on its own error.
//
//  Output JSON: {mode: "scoped"|"full"|"skip", crates: [...], test-command}
//  Usage: bun scripts/detect-affected-crates.ts --base <ref> --head <ref>
//

const ROOT_FULL_PATTERNS = [
  /^Cargo\.toml$/,
  /^Cargo\.lock$/,
  /^rust-toolchain/,
  /^scripts\//,
  /^\.github\//,
  /^package\.json$/,
  /^bun\.lock$/,
];

export interface ClassifierOutput {
  mode: "scoped" | "full" | "skip";
  crates: string[];
  testCommand: string;
}

export interface WorkspaceEdges {
  /** workspace member package names */
  members: string[];
  /** member → member dependencies (A depends on B) */
  deps: Record<string, string[]>;
  /** crates/<dir> directory name → package name (they differ: dirs are bare,
   *  cargo package names carry the foodshare- prefix) */
  byDir: Record<string, string>;
}

function isCrateFile(file: string): string | null {
  const m = /^crates\/([^/]+)\//.exec(file);
  return m ? m[1] : null;
}

function isRootFull(file: string): boolean {
  if (isCrateFile(file) !== null) return false; // crate files are crate changes
  return ROOT_FULL_PATTERNS.some((re) => re.test(file));
}

/** Transitive reverse-dependency closure: changing X affects X + everything
 *  (transitively) depending on X. */
export function affectedClosure(changed: string[], edges: WorkspaceEdges): string[] {
  const members = new Set(edges.members);
  // reverse edges: dep → [dependents]
  const rev: Record<string, string[]> = {};
  for (const member of edges.members) rev[member] = [];
  for (const [name, deps] of Object.entries(edges.deps)) {
    if (!members.has(name)) continue;
    for (const d of deps) {
      if (members.has(d) && rev[d]) rev[d].push(name);
    }
  }
  const seen = new Set<string>();
  const queue: string[] = [];
  for (const c of changed) {
    if (members.has(c) && !seen.has(c)) {
      seen.add(c);
      queue.push(c);
    }
  }
  while (queue.length > 0) {
    const cur = queue.shift() as string;
    for (const dependent of rev[cur] ?? []) {
      if (!seen.has(dependent)) {
        seen.add(dependent);
        queue.push(dependent);
      }
    }
  }
  return [...seen].sort();
}

export function classify(files: string[], edges: WorkspaceEdges): ClassifierOutput {
  // Rule 2: any root-level change → full.
  for (const f of files) {
    if (isRootFull(f)) {
      return {
        mode: "full",
        crates: [],
        testCommand: "cargo test --workspace",
      };
    }
  }
  const changedDirs = new Set<string>();
  for (const f of files) {
    const c = isCrateFile(f);
    if (c !== null) changedDirs.add(c);
  }
  if (changedDirs.size === 0) {
    // No crate files and no root-level patterns (docs-only etc.) → skip.
    return { mode: "skip", crates: [], testCommand: "" };
  }
  // Map directory names → package names; an unmapped dir means the workspace
  // metadata does not know the crate → fail safe to FULL.
  const changedCrates: string[] = [];
  for (const d of changedDirs) {
    const name = edges.byDir[d];
    if (name === undefined) {
      return { mode: "full", crates: [], testCommand: "cargo test --workspace" };
    }
    changedCrates.push(name);
  }
  const crates = affectedClosure(changedCrates, edges);
  if (crates.length === 0) {
    return { mode: "full", crates: [], testCommand: "cargo test --workspace" };
  }
  return {
    mode: "scoped",
    crates,
    testCommand: `cargo test ${crates.map((c) => `-p ${c}`).join(" ")}`,
  };
}

/** Parse `cargo metadata --no-deps` output into workspace edges. */
export function parseMetadata(raw: string): WorkspaceEdges {
  const meta = JSON.parse(raw);
  const members: string[] = (meta.workspace_members ?? [])
    .map((p: string) => {
      const pkg = (meta.packages ?? []).find((x: { id: string }) => x.id === p);
      return pkg?.name ?? "";
    })
    .filter((n: string) => n !== "");
  const memberSet = new Set<string>(members);
  const deps: Record<string, string[]> = {};
  for (const m of members) deps[m] = [];
  const byDir: Record<string, string> = {};
  for (const p of meta.workspace_members ?? []) {
    const pkg = (meta.packages ?? []).find((x: { id: string }) => x.id === p);
    if (pkg?.name) {
      const m = /\/crates\/([^/]+)\/[^/]+$/.exec(pkg.manifest_path ?? "");
      if (m) byDir[m[1] as string] = pkg.name;
    }
  }
  for (const pkg of meta.packages ?? []) {
    if (!memberSet.has(pkg.name)) continue;
    for (const d of pkg.dependencies ?? []) {
      if (memberSet.has(d.name) && d.name !== pkg.name) {
        deps[pkg.name].push(d.name);
      }
    }
  }
  return { members, deps, byDir };
}

function fullOutput(): ClassifierOutput {
  return {
    mode: "full",
    crates: [],
    testCommand: "cargo test --workspace",
  };
}

async function main(): Promise<void> {
  const args = process.argv.slice(2);
  const get = (flag: string): string | null => {
    const i = args.indexOf(flag);
    return i >= 0 && i + 1 < args.length ? (args[i + 1] as string) : null;
  };
  const base = get("--base");
  const head = get("--head") ?? "HEAD";
  const event = get("--event") ?? "pull_request";
  // Rule 3: non-PR events fail safe to FULL workspace.
  if (event !== "pull_request" || base === null) {
    console.log(JSON.stringify(fullOutput()));
    return;
  }
  try {
    const proc = Bun.spawn(["git", "diff", "--name-only", `${base}..${head}`], { stdout: "pipe", stderr: "pipe" });
    const out = await new Response(proc.stdout).text();
    const code = await proc.exited;
    if (code !== 0) {
      console.log(JSON.stringify(fullOutput()));
      return;
    }
    const files = out
      .split("\n")
      .map((l) => l.trim())
      .filter((l) => l !== "");
    const metaProc = Bun.spawn(["cargo", "metadata", "--no-deps", "--format-version", "1"], {
      stdout: "pipe",
      stderr: "pipe",
    });
    const metaOut = await new Response(metaProc.stdout).text();
    const metaCode = await metaProc.exited;
    if (metaCode !== 0) {
      console.log(JSON.stringify(fullOutput()));
      return;
    }
    const edges = parseMetadata(metaOut);
    console.log(JSON.stringify(classify(files, edges)));
  } catch {
    // Rule 3: ANY classifier error → FULL; never fail the build.
    console.log(JSON.stringify(fullOutput()));
  }
}

if (import.meta.main) {
  main();
}
