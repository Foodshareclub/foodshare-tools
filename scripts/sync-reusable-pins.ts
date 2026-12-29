#!/usr/bin/env bun
/**
 * Reports (and with --open-prs, opens PRs for) Foodshareclub caller repos whose
 * Foodshareclub/foodshare-tools/.github/workflows/* SHA pins trail origin/main.
 * Uses `gh` CLI (GH_TOKEN must be able to read/write target repos).
 */
const TARGET_REPOS = ["foodshare-backend", "foodshare-app", "supamigrate", "foodshare-analytics", "foodshare-web"];
const ORG = "Foodshareclub";
const PIN_RE = /Foodshareclub\/foodshare-tools\/\.github\/(workflows|actions)\/([^@\s]+)@([0-9a-f]{40})/g;

function run(cmd: string[]): { ok: boolean; out: string; err: string } {
  const res = Bun.spawnSync(cmd, { stdout: "pipe", stderr: "pipe" });
  return {
    ok: res.exitCode === 0,
    out: new TextDecoder().decode(res.stdout).trim(),
    err: new TextDecoder().decode(res.stderr).trim(),
  };
}

const openPrs = process.argv.includes("--open-prs");
const shaRes = run(["gh", "api", `repos/${ORG}/foodshare-tools/commits/main`, "--jq", ".sha"]);
if (!shaRes.ok || !/^[0-9a-f]{40}$/.test(shaRes.out)) {
  console.error(`Failed to resolve foodshare-tools main SHA: ${shaRes.err}`);
  process.exit(1);
}
const targetSha = shaRes.out;
const shortSha = targetSha.slice(0, 7);
console.log(`Target foodshare-tools SHA: ${targetSha}`);

let driftedRepos = 0;
let failures = 0;
for (const repo of TARGET_REPOS) {
  const listRes = run([
    "gh",
    "api",
    `repos/${ORG}/${repo}/contents/.github/workflows`,
    "--jq",
    '.[].name | select(endswith(".yml") or endswith(".yaml"))',
  ]);
  if (!listRes.ok) {
    console.error(`::warning::Could not list workflows in ${ORG}/${repo}: ${listRes.err}`);
    continue;
  }
  const driftedFiles: string[] = [];
  for (const name of listRes.out.split("\n").filter(Boolean)) {
    const fileRes = run(["gh", "api", `repos/${ORG}/${repo}/contents/.github/workflows/${name}`, "--jq", ".content"]);
    if (!fileRes.ok) continue;
    const content = Buffer.from(fileRes.out.replace(/\s+/g, ""), "base64").toString("utf8");
    const matches = [...content.matchAll(PIN_RE)];
    if (matches.some((m) => m[3] !== targetSha)) {
      driftedFiles.push(name);
    }
  }
  if (driftedFiles.length === 0) {
    console.log(`  ✅ ${ORG}/${repo}: all pins at ${shortSha}`);
    continue;
  }
  driftedRepos += 1;
  console.log(`  ⚠️  ${ORG}/${repo}: ${driftedFiles.length} drifted file(s): ${driftedFiles.join(", ")}`);
  if (!openPrs) continue;

  const tmp = `/tmp/pin-sync-${repo}`;
  run(["rm", "-rf", tmp]);
  if (!run(["gh", "repo", "clone", `${ORG}/${repo}`, tmp, "--", "--depth", "1", "--branch", "main"]).ok) {
    console.error(`::warning::Clone failed for ${ORG}/${repo}`);
    continue;
  }
  const branch = `chore/ci-sync-tools-pin-${shortSha}`;
  run(["git", "-C", tmp, "checkout", "-B", branch]);
  for (const name of driftedFiles) {
    const p = `${tmp}/.github/workflows/${name}`;
    const src = await Bun.file(p).text();
    const updated = src.replace(PIN_RE, `${ORG}/foodshare-tools/.github/$1/$2@${targetSha}`);
    await Bun.write(p, updated);
  }
  run(["git", "-C", tmp, "config", "user.name", "foodshare-agent"]);
  run(["git", "-C", tmp, "config", "user.email", "agent@foodshare.club"]);
  run(["git", "-C", tmp, "add", ".github/workflows/"]);
  const commit = run([
    "git",
    "-C",
    tmp,
    "commit",
    "-m",
    `chore(ci): sync foodshare-tools workflow pins to ${shortSha}\n\nCo-Authored-By: foodshare-agent <agent@foodshare.club>`,
  ]);
  if (!commit.ok) {
    console.error(`::error::Commit failed for ${ORG}/${repo}: ${commit.err || commit.out}`);
    failures += 1;
    run(["rm", "-rf", tmp]);
    continue;
  }
  // Use gh as git credential helper so fresh runners with GH_TOKEN can push
  // (actions/checkout sets persist-credentials: false).
  // Fetch the existing remote branch ref (if any) so --force-with-lease works
  // accurately on a shallow --depth 1 --branch main clone.
  run(["git", "-C", tmp, "-c", "credential.helper=!gh auth git-credential", "fetch", "--depth", "1", "origin", branch]);
  const push = run([
    "git",
    "-C",
    tmp,
    "-c",
    "credential.helper=!gh auth git-credential",
    "push",
    "-u",
    "origin",
    branch,
    "--force-with-lease",
  ]);
  if (!push.ok) {
    console.error(`::error::Push failed for ${ORG}/${repo} (${branch}): ${push.err || push.out}`);
    failures += 1;
    run(["rm", "-rf", tmp]);
    continue;
  }
  const pr = run([
    "gh",
    "pr",
    "create",
    "--repo",
    `${ORG}/${repo}`,
    "--head",
    branch,
    "--base",
    "main",
    "--title",
    `chore(ci): sync foodshare-tools workflow pins to ${shortSha}`,
    "--body",
    `Automated pin sync from \`foodshare-tools/scripts/sync-reusable-pins.ts\` to \`${targetSha}\`.`,
  ]);
  console.log(pr.ok ? `  PR opened: ${pr.out}` : `  PR skipped/exists: ${pr.err}`);
  run(["rm", "-rf", tmp]);
}

console.log(`Drifted repos: ${driftedRepos}`);
if (failures > 0) process.exit(1);
