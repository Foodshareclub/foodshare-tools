import { describe, expect, test } from "bun:test";
import { readdirSync, readFileSync } from "bun:fs";
import { join } from "bun:path";

const ROOT = join(import.meta.dir, "..", "..");
const WF_DIR = join(ROOT, ".github", "workflows");

const AI_ENGINES = [
  ".github/actions/ai-review/review.sh",
  ".github/workflows/reusable-pr-auto-review.yml",
  ".github/workflows/reusable-red-main-triage.yml",
  ".github/workflows/reusable-issue-triage.yml",
];

const HERMES_HANDOFFS = [
  ".github/workflows/reusable-pr-auto-merge.yml",
  ".github/workflows/reusable-pr-autofix-handoff.yml",
  ".github/workflows/reusable-red-main-triage.yml",
  ".github/workflows/reusable-issue-triage.yml",
];

describe("reusable AI & runner contracts", () => {
  test("no workflow or action hardcodes a local model id", () => {
    const files = [
      ...readdirSync(WF_DIR)
        .filter((f) => f.endsWith(".yml") || f.endsWith(".yaml"))
        .map((f) => `.github/workflows/${f}`),
      ".github/actions/ai-review/action.yml",
      ".github/actions/ai-review/review.sh",
    ];
    for (const rel of files) {
      const src = readFileSync(join(ROOT, rel), "utf8");
      const codeLines = src.split("\n").filter((l) => !l.trimStart().startsWith("#"));
      for (const line of codeLines) {
        expect(line, `${rel}: ${line}`).not.toMatch(/qwen4|muse-glimmer|local\/glimmer/i);
      }
    }
  });

  test("no workflow uses a bare runs-on: self-hosted selector", () => {
    for (const f of readdirSync(WF_DIR).filter((n) => n.endsWith(".yml") || n.endsWith(".yaml"))) {
      const src = readFileSync(join(WF_DIR, f), "utf8");
      expect(src, f).not.toMatch(/^ *runs-on: *self-hosted *$/m);
    }
  });

  test("every AI engine auto-discovers /v1/models, detects low effort, falls back Groq->Z.AI, and uses nonce fence", () => {
    for (const rel of AI_ENGINES) {
      const src = readFileSync(join(ROOT, rel), "utf8");
      expect(src, `${rel} /v1/models`).toContain("/models");
      expect(src, `${rel} reasoning.efforts`).toContain("reasoning.efforts");
      expect(src, `${rel} GROQ_API_KEY`).toContain("GROQ_API_KEY");
      expect(src, `${rel} ZAI_API_KEY`).toContain("ZAI_API_KEY");
      expect(src, `${rel} untrusted_data nonce`).toContain("untrusted_data");
      expect(src, `${rel} /dev/urandom nonce`).toContain("/dev/urandom");
    }
  });

  test("every Hermes handoff uses repo-aware --workspace (bash 3.2 safe), --idempotency-key, and --priority", () => {
    for (const rel of HERMES_HANDOFFS) {
      const src = readFileSync(join(ROOT, rel), "utf8");
      expect(src, `${rel} --workspace`).toContain("--workspace");
      expect(src, `${rel} bash 3.2 empty-array guard`).toContain('${ws_flag[@]+"${ws_flag[@]}"}');
      expect(src, `${rel} --idempotency-key`).toContain("--idempotency-key");
      expect(src, `${rel} --priority`).toContain("--priority");
    }
  });

  test("every reusable workflow declares permissions and concurrency", () => {
    for (const f of readdirSync(WF_DIR).filter((n) => n.startsWith("reusable-") && n.endsWith(".yml"))) {
      const src = readFileSync(join(WF_DIR, f), "utf8");
      expect(src, `${f} permissions`).toMatch(/^permissions:/m);
      expect(src, `${f} concurrency`).toMatch(/^concurrency:/m);
    }
  });

  test("sync-reusable-pins.ts tracks both workflows/ and actions/ and fails loudly on push errors", () => {
    const src = readFileSync(join(ROOT, "scripts/sync-reusable-pins.ts"), "utf8");
    const reMatch = src.match(/const PIN_RE = \/(.+)\/g;/);
    expect(reMatch).not.toBeNull();
    const pinRe = new RegExp(reMatch![1], "g");
    const sha = "a".repeat(40);
    expect([
      ...`uses: Foodshareclub/foodshare-tools/.github/workflows/reusable-pr-auto-merge.yml@${sha}`.matchAll(pinRe),
    ]).toHaveLength(1);
    expect([...`uses: Foodshareclub/foodshare-tools/.github/actions/ai-review@${sha}`.matchAll(pinRe)]).toHaveLength(1);
    expect(src).toContain("!gh auth git-credential");
    expect(src).toContain("--force-with-lease");
    expect(src).toContain("process.exit(1)");
  });
});
