# FoodShare Org CI/CD Architecture

Single source of truth for reusable GitHub Actions workflows and model-agnostic AI automation across `Foodshareclub`.

## Reusable Workflows (`.github/workflows/reusable-*.yml`)

| Workflow | Purpose | Runner Policy |
| :--- | :--- | :--- |
| `reusable-pr-auto-review.yml` | Tier classification + model-agnostic AI review with 128-bit nonce-delimited `<untrusted_data>` fence & `VERDICT:` marker | `[self-hosted, macOS, ARM64, foodshare-studio-build]` |
| `reusable-pr-auto-merge.yml` | Squash-merges `CLEAN` Tier 1/2 PRs (honoring AI `REQUEST_CHANGES`), updates `BEHIND` branches (capped), and hands off `DIRTY`/`UNSTABLE` PRs to Hermes | `[self-hosted, foodshareclub]` + chained `handoff-stuck` on `foodshare-studio-build` |
| `reusable-pr-autofix-handoff.yml` | Creates deduplicated Hermes Kanban auto-fix tasks (`--idempotency-key`) on PR CI failures | `[self-hosted, macOS, ARM64, foodshare-studio-build]` |
| `reusable-kanban-closeout.yml` | Closes linked `(t_xxxxxxxx)` cards in PR title or body (caller-gated so non-card merges never queue) | `[self-hosted, macOS, ARM64, foodshare-studio-build]` |
| `reusable-red-main-triage.yml` | Diagnoses failed `main` runs from failed logs (`CODE_REGRESSION` vs `INFRA_FLAKE`) and opens P95 deduplicated Hermes tasks | `[self-hosted, macOS, ARM64, foodshare-studio-build]` |
| `reusable-issue-triage.yml` | Classifies newly opened issues (`category`/`severity`) and escalates actionable bugs to Hermes Kanban | `[self-hosted, macOS, ARM64, foodshare-studio-build]` |
| `reusable-repo-hygiene.yml` | Reports stale PRs & stale open issues (least-privilege `contents: read`) | `[self-hosted, foodshareclub]` |
| `storage-hygiene.yml` | Bounds artifact retention and cache keys across repos | `ubuntu-24.04` |

## Model-Agnostic AI Contract

Both `.github/actions/ai-review/review.sh` and the reusable workflows:
1. Auto-discover the active resident model via `GET ${base_url}/models` (`.data[0].id`) — works unchanged for Qwen 4, Muse, or any future OpenAI-compatible server on Mac Studio.
2. Read `context_length` / `max_model_len` and `reasoning.efforts` dynamically (passing `reasoning_effort: "low"` when supported, `120s` default timeout to absorb inference queue wait).
3. Wrap all untrusted diffs, logs, and issue bodies in a 128-bit CSPRNG nonce-delimited JSON-encoded `<untrusted_data>` boundary (`t_b5273e27`).
4. Fall back cleanly: `local /v1` → `GROQ_API_KEY` → `ZAI_API_KEY` (where configured) → tier-only / `inconclusive` (never crashes CI when offline).

## Runner Policy

- **Loopback AI + local `hermes` CLI:** `[self-hosted, macOS, ARM64, foodshare-studio-build]` (`mac-studio-ultra`, ARM64 / 30 cores / 96 GB). Always caller-gated so idle merges/drafts never consume slots.
- **General API, merge, hygiene:** `[self-hosted, foodshareclub]` — runs on whichever org runner is free first.
- **iOS release / isolated signing:** `[self-hosted, macOS, foodshare-isolated]`.
- **Out-of-band queue breakers & alerts** (`cancel-superseded.yml`, `red-main-alert.yml`, `watchdog-deploy.yml`) and **public zero-cost cron** (`storage-cleanup-central.yml`): stay on `ubuntu-latest` intentionally so they never deadlock behind a saturated self-hosted queue.
