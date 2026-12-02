# fs-app-cli module layout

The `fs-app` CLI (`bins/fs-app/src/`) replaced the ~2919-line `main.rs`
monolith (t_18c6acde) with per-command handlers. No behavior change: the
public surface is the same `fs-app` binary, the same commands and flags.

## Why a directory

The single file mixed the CLI surface (parser, subcommand definitions),
the dispatch in `main()`, shared configuration helpers, and ~19 command
handlers. Splitting along those seams keeps every file under 400 lines
(max 348 today) and makes a command (e.g. `supabase`) a one-file change.

## Files

| File | What it holds | Size |
| --- | --- | --- |
| `main.rs` | Entry point: parse, load config, dispatch to the handlers | 112 |
| `cli.rs` | `Cli`, `Commands` (the top-level parser), `ProtectAction` | 329 |
| `command/mod.rs` | Module declarations + the module-layout documentation | 25 |
| `command/shared.rs` | Shared configuration helpers: `paths_or_default`, `scheme_of`, `destination_of`, `device_of`, `bundle_id_of` + the `DEFAULT_*` constants | 64 |
| `command/format.rs` | `format` command: safe formatting + legacy `--check` pass | 206 |
| `command/lint.rs` | `lint` command: swiftlint over files or directories | 109 |
| `command/analyze.rs` | `analyze` command: TODO/FIXME/force-unwrap counting | 71 |
| `command/commit_msg.rs` | `commit-msg` command: message validation | 29 |
| `command/secrets.rs` | `secrets` command: repo-wide secret scan | 31 |
| `command/migrations.rs` | `migrations` command: migration status check | 30 |
| `command/build.rs` | `build` and `test` commands | 139 |
| `command/run.rs` | `run` and `simulator` commands | 178 |
| `command/doctor.rs` | `doctor` command: environment diagnostics (text and JSON) | 107 |
| `command/verify.rs` | `verify` and `pre-push` commands | 85 |
| `command/deps.rs` | `deps` command: resolve and update Swift packages | 92 |
| `command/project.rs` | `project` command: Xcode project status and maintenance | 307 |
| `command/protect.rs` | `protect` command: snapshots, restore and guards | 348 |
| `command/supabase.rs` | `supabase` command: secrets, deploy, logs (+ `SupabaseAction`) | 224 |
| `command/supabase_auth.rs` | The auth-hook half of `supabase` (`auth-fix` check/fix) | 251 |
| `command/emulator.rs` | `emulator` command: Android emulator management | 52 |
| `command/swift.rs` | `swift-build`, `swift-java`, `swift-core` commands | 285 |

## Rules

- Each command's handlers and its action enum live in one module. The
  exception is `ProtectAction`, which lives in `cli.rs` because the
  `protect` handler plus enum would exceed 400 lines; the enum stays as
  small a type as possible there.
- The `supabase` command is deliberately split in two: `supabase.rs`
  holds the dispatch and the secrets/deploy/logs handlers, while
  `supabase_auth.rs` holds the auth-hook handlers (`auth-fix`, which
  also calls `auth-check`). `supabase.rs` dispatches to the auth half
  via `crate::command::supabase_auth::run_supabase_auth_fix`.
- `main.rs` is the crate root and keeps no command logic: it parses,
  loads config and dispatches. Everything else lives under `command/`.
- `shared.rs` owns the configuration helpers. Handlers import exactly
  the helpers they use — never a wildcard over `shared`.
- Command handlers are `pub(crate)`; CLI parsing types (`Cli`,
  `Commands`, action enums) are `pub`.
- The `git status` tree is expected to be clean; the split is a pure
  move — no behavior changes.

## Re-exports

None. `main.rs` calls command modules directly (`command::format::run_format`,
…), which keeps every call site a one-glance read of what it does.
