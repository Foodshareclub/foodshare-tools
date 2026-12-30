# FoodShare Org CI/CD Architecture

Single source of truth for reusable GitHub Actions workflows, model-agnostic AI automation, and org runner isolation across `Foodshareclub`.

## Reusable Workflows (`.github/workflows/reusable-*.yml`)

| Workflow | Purpose | Private Repos | Public Repos |
| :--- | :--- | :--- | :--- |
| `reusable-pr-auto-review.yml` | Tier classification + model-agnostic AI review with 128-bit nonce `<untrusted_data>` fence, `VERDICT:` marker, and optional Groq/Z.AI fallback | `foodshare-studio-build` (`use_studio_runner: true`) | `ubuntu-latest` (`use_studio_runner: false`, optional Groq/Z.AI secrets) |
| `reusable-pr-auto-merge.yml` | Resolves lazy `UNKNOWN` `mergeStateStatus` via `gh pr view`, squash-merges `CLEAN` Tier 1/2 PRs (honoring AI `REQUEST_CHANGES`), updates `BEHIND` branches (capped), and chains `handoff-stuck` for `DIRTY`/`UNSTABLE` | `[self-hosted, foodshareclub]` + `handoff-stuck` on `foodshare-studio-build` | `ubuntu-latest` (`use_hosted: true`, `auto_handoff: false`) |
| `reusable-pr-autofix-handoff.yml` | Creates deduplicated Hermes Kanban auto-fix tasks (`--idempotency-key`) on PR CI failures | `foodshare-studio-build` | `ubuntu-latest` (skips cleanly if no `hermes` CLI) |
| `reusable-kanban-closeout.yml` | Closes linked `(t_xxxxxxxx)` cards in PR title or body (caller-gated so non-card merges never queue) | `foodshare-studio-build` | `ubuntu-latest` |
| `reusable-red-main-triage.yml` | Diagnoses failed `main` logs (`CODE_REGRESSION` vs `INFRA_FLAKE`) and opens P95 deduplicated Hermes tasks | `foodshare-studio-build` | `ubuntu-latest` |
| `reusable-issue-triage.yml` | Classifies newly opened issues (`category`/`severity`) and escalates actionable bugs to Hermes Kanban | `foodshare-studio-build` | `ubuntu-latest` |
| `reusable-repo-hygiene.yml` | Reports stale PRs & stale open issues (least-privilege `contents: read`) | `[self-hosted, foodshareclub]` | `ubuntu-latest` (`use_hosted: true`) |
| `storage-hygiene.yml` | Bounds artifact retention and cache keys across repos | `ubuntu-24.04` | `ubuntu-24.04` |
| `sync-reusable-pins.yml` | Audits (or opens PRs for) drifted caller pins via `scripts/sync-reusable-pins.ts` | `ubuntu-latest` | `ubuntu-latest` |

## Model-Agnostic AI Contract

Provider priority (identical in `actions/ai-review/review.sh` and `reusable-pr-auto-review.yml`):
1. **Local OpenAI-compatible `/v1`** — auto-discovers active model via `GET ${base_url}/models` (`.data[0].id`), proven live across both **`Qwen4-35B-A3B-Q8_0`** and **`Muse-Glimmer-1.5-30B-Q8_0`** (`local/glimmer`) with zero workflow edits. Reads `context_length` and `reasoning.efforts` (`reasoning_effort: "low"` when supported, `120s` timeout to absorb inference queue wait).
2. **Groq** (`GROQ_API_KEY`, optional fallback for public hosted repos or Mac Studio restarts).
3. **Z.AI** (`ZAI_API_KEY`, optional secondary fallback).
4. **Graceful tier-only / `inconclusive`** (never breaks CI when offline).

Security: all untrusted PR diffs, failed CI logs, and issue bodies ride inside a **128-bit CSPRNG nonce-delimited JSON-encoded `<untrusted_data>` boundary** (`t_b5273e27`).

## Runner Group Security Matrix

- **Group `13` (`foodshare-macos` → `foodshare-studio-1` 30-core/96 GB + `foodshare-macos-1`):** `visibility=selected`, **`allows_public_repositories: false`**. Grants access strictly to **private** repos: `foodshare-app`, `foodshare-backend`, `foodshare-analytics`. External public fork PRs can never execute on `mac-studio-ultra`.
- **Public repos (`foodshare-tools`, `supamigrate`):** Pass `use_studio_runner: false` / `use_hosted: true` to run on free, instant `ubuntu-latest` (zero 13h queue deadlocks, zero pwn-request risk).
- **Out-of-band guards & central cleanup** (`cancel-superseded.yml`, `red-main-alert.yml`, `watchdog-deploy.yml`, `storage-cleanup-central.yml`): stay on `ubuntu-latest` intentionally so they never deadlock behind a saturated self-hosted pool.

## Runner Capacity & Pin-Sync Policy (2026-12-29)
- **Beefiest private runner:** `foodshare-studio-1` (30 cores / 96 GB, group 13, `allows_public_repositories: false`) handles AI inference, Hermes CLI handoffs, and Apple/Android builds for private repos.
- **Prod VPS isolation:** `pool-backend` (Linux ARM64) is capped at `CPUQuota=75%` to protect the live API/PG17 host; never pin heavy cold Rust builds to `[self-hosted, Linux, ARM64]` — use `[self-hosted, Linux]` so `foodshare-omarchy-1` / X64 runners absorb them.
- **Single-SHA sync covers both workflows and composite actions:** `scripts/sync-reusable-pins.ts` audits `Foodshareclub/foodshare-tools/.github/(workflows|actions)/*@<40-char-sha>` across all 5 caller repos (including `foodshare-web`).
- **Centralized storage cleanup:** Per-repo `storage-cleanup.yml` in `foodshare-tools` is removed (redundant with hourly `storage-cleanup-central.yml`, which already sweeps all 6 repos at `:53` UTC).
- **Private-repo `fleet-pool` hosted-workflow guard:** On private repos (`foodshare-backend`, `foodshare-app`, `foodshare-analytics`), `fleet-pool`'s zero-dollar guard ledger tracks and automatically re-disables flagged workflows (verified between `2026-12-29T17:13:10-08:00` and `2026-12-29T17:13:21-08:00`: 14 callers across `analytics` (5), `app` (4), and `backend` (5) flipped back to `disabled_manually` ~90s after being enabled). Do not bypass the billing guard; reconcile the guard ledger / pure static self-hosted lane policy at the `fleet-pool` controller level.
- **Unified AI fallback across all 4 AI workflows:** `pr-auto-review`, `daily-compat`, `red-main-triage`, and `issue-triage` all follow **local `/v1/models` auto-discovery → Groq → Z.AI** with a 128-bit nonce-delimited `<untrusted_data>` fence.
