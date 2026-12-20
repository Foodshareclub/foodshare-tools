//
//  detect-affected-crates.test.ts
//  Fixture tests for the affected-crate classifier (t_4de2c8f0).
//  Run in the toolchain job's unconditional `bun run test`.
//

import { describe, expect, test } from "bun:test";
import { affectedClosure, classify, parseMetadata, type WorkspaceEdges } from "../detect-affected-crates";

// Fixture graph: core ← crypto ← api-client; core ← geo; wasm ← core.
// byDir is identity here (dirs == package names); the real workspace maps
// bare dirs to foodshare-* package names (covered by its own fixture).
const EDGES: WorkspaceEdges = {
  members: ["core", "crypto", "api-client", "geo", "wasm"],
  deps: {
    core: [],
    crypto: ["core"],
    "api-client": ["crypto", "geo"],
    geo: ["core"],
    wasm: ["core"],
  },
  byDir: {
    core: "core",
    crypto: "crypto",
    "api-client": "api-client",
    geo: "geo",
    wasm: "wasm",
  },
};

describe("affected-crate classifier", () => {
  test("single leaf crate change pulls transitive dependents", () => {
    const out = classify(["crates/core/src/lib.rs"], EDGES);
    expect(out.mode).toBe("scoped");
    // core changed → everything transitively depending on core.
    expect(out.crates).toEqual(["api-client", "core", "crypto", "geo", "wasm"]);
    expect(out.testCommand).toContain("-p core");
    expect(out.testCommand).toContain("-p api-client");
  });

  test("dependent-crate change does not pull the other direction", () => {
    const out = classify(["crates/crypto/src/lib.rs"], EDGES);
    expect(out.mode).toBe("scoped");
    // crypto changed → crypto + api-client only; core is NOT affected.
    expect(out.crates).toEqual(["api-client", "crypto"]);
  });

  test("Cargo.lock change → FULL workspace", () => {
    const out = classify(["Cargo.lock"], EDGES);
    expect(out.mode).toBe("full");
    expect(out.testCommand).toBe("cargo test --workspace");
  });

  test("root manifest + scripts + .github changes → FULL workspace", () => {
    for (const f of [
      "Cargo.toml",
      "rust-toolchain.toml",
      "scripts/x.ts",
      ".github/workflows/ci.yml",
      "package.json",
      "bun.lock",
    ]) {
      const out = classify([f], EDGES);
      expect(out.mode).toBe("full");
      expect(out.testCommand).toBe("cargo test --workspace");
    }
  });

  test("crate Cargo.toml is a crate change, not a root change", () => {
    const out = classify(["crates/geo/Cargo.toml"], EDGES);
    expect(out.mode).toBe("scoped");
    expect(out.crates).toContain("geo");
    expect(out.crates).toContain("api-client");
  });

  test("non-crate change (docs-only) → skip", () => {
    const out = classify(["README.md", "docs/guide.md"], EDGES);
    expect(out.mode).toBe("skip");
    expect(out.testCommand).toBe("");
  });

  test("mixed crate + root change → FULL wins", () => {
    const out = classify(["crates/core/src/lib.rs", "Cargo.lock"], EDGES);
    expect(out.mode).toBe("full");
  });

  test("affectedClosure honours reverse edges only", () => {
    const set = affectedClosure(["geo"], EDGES);
    expect(set).toEqual(["api-client", "geo"]);
  });

  test("parseMetadata extracts member deps from cargo metadata JSON", () => {
    const raw = JSON.stringify({
      workspace_members: ["pkg://a", "pkg://b"],
      packages: [
        { id: "pkg://a", name: "a", manifest_path: "/repo/crates/a/Cargo.toml", dependencies: [] },
        {
          id: "pkg://b",
          name: "b",
          manifest_path: "/repo/crates/b/Cargo.toml",
          dependencies: [{ name: "a" }, { name: "serde" }],
        },
        { id: "pkg://c", name: "c", manifest_path: "/repo/crates/c/Cargo.toml", dependencies: [{ name: "a" }] }, // not a member
      ],
    });
    const edges = parseMetadata(raw);
    expect(edges.members).toEqual(["a", "b"]);
    expect(edges.deps["b"]).toEqual(["a"]);
    expect(edges.byDir).toEqual({ a: "a", b: "b" });
  });

  test("dir→package name mapping (real workspace: bare dir, foodshare-* package)", () => {
    const raw = JSON.stringify({
      workspace_members: ["pkg://fc"],
      packages: [
        { id: "pkg://fc", name: "foodshare-core", manifest_path: "/repo/crates/core/Cargo.toml", dependencies: [] },
      ],
    });
    const edges = parseMetadata(raw);
    expect(edges.byDir["core"]).toBe("foodshare-core");
    const out = classify(["crates/core/src/lib.rs"], edges);
    expect(out.mode).toBe("scoped");
    expect(out.crates).toEqual(["foodshare-core"]);
    expect(out.testCommand).toBe("cargo test -p foodshare-core");
  });

  test("unmapped crate dir fails safe to FULL", () => {
    const out = classify(["crates/brand-new/src/lib.rs"], EDGES);
    expect(out.mode).toBe("full");
    expect(out.testCommand).toBe("cargo test --workspace");
  });
});
