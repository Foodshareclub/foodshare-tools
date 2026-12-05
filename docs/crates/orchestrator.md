# foodshare-orchestrator

Workspace build, test and verification orchestration.

The orchestrator runs the workspace's five verification domains and keeps
the state of the run as it goes. It is a **library**, not a service, so
the same implementation can be driven from the command line, from a TUI,
or from HTTP.

## Module layout

`crates/orchestrator/src/lib.rs` is the facade; the concerns live beside it:

- `plan/` — the plan: the `Phase` shape (`phase.rs`), the `Plan` builders
  (`builder.rs`), and the options and configuration file that shape them
  (`config.rs`), behind the `plan.rs` facade.
- `dispatch.rs` — running a plan: phases in order, each group's steps in
  parallel, one task per step with its own retry policy and disk healing,
  and the metric counters.
- `tracking.rs` — what a run did: the shared state, the per-domain
  counters, logs and errors, and the record written to the history.
- `domain.rs` — the domains and steps, the shared currency of the plan and
  the dispatch.
- `runner/` — running a single step: the outcome types (`outcomes.rs`),
  the step timeout (`timeout.rs`) and the spawn, stream and cancel
  machinery (`exec.rs`), behind the `runner.rs` facade.
- `state.rs` — the snapshot shape (status, counters, logs) the TUI and the
  daemon render.
- `history.rs` — the record of finished runs.
- `verify/` — the full cross-repository verification: the stage and
  report types (`types.rs`) and the `Verifier` with its stage helpers
  (`verifier.rs`), behind the `verify.rs` facade.
- `bin.rs`, `status.rs` — the binaries and the status response.
- `lib.rs` — the facade: `Orchestrator` and its constructors and
  accessors, the outcome types, and the re-exports that keep the public
  paths stable.

Two splits shaped this layout, neither with a behavior change. The
facade came first, out of the original 677-line `lib.rs`: the three
concerns are `plan` (existing), `dispatch` (new) and `tracking` (new).
The three oversized concerns were split next, each into per-concern
modules under the same module path behind a thin facade that re-exports
the original surface: `plan.rs` (591 lines), `runner.rs` (506) and
`verify.rs` (583). Every file in the crate is now at or below 400 lines;
the largest is `dispatch.rs` at 344.

## Domains

| Domain   | What it checks                                            |
| -------- | --------------------------------------------------------- |
| `rust`   | `cargo test --workspace`                                   |
| `wasm`   | The five WASM bindings built with wasm-pack                |
| `web`    | The Next.js type check and build                           |
| `backend`| The Supabase edge function tests                           |
| `mobile` | The Maestro flow syntax check and the Gradle unit tests    |

## Usage

```rust,no_run
use foodshare_orchestrator::{DomainKind, Orchestrator, Workspace};

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let workspace = Workspace::discover()?;
let orchestrator = Orchestrator::new(workspace);

// One domain.
let outcome = orchestrator.run_domain(DomainKind::Rust).await?;
println!("rust took {}ms", outcome.duration_ms);

// Or the whole plan, stopping at the first failure.
let outcome = orchestrator.run_plan().await?;
println!("all green: {}", outcome.success);
# Ok(())
# }
```

## State

The orchestrator keeps the state of every domain, and hands out snapshots
of it. A snapshot is what the TUI renders and what the status endpoint
serves.

```rust,no_run
use foodshare_orchestrator::{DomainKind, Orchestrator, Workspace};

# fn run(orchestrator: Orchestrator) {
let snapshot = orchestrator.snapshot();
if let Some(domain) = snapshot.domain(DomainKind::Web) {
    println!("{} — {:?}", domain.status, domain.logs);
}
# }
```

## The status

The daemon's `/status` serves one type, `StatusResponse`, and the TUI
reads the same one when it watches a daemon. A run started in one place
is then visible in the other, rather than each keeping its own state.

## The run history

A daemon that only knows about the run in progress cannot say what
happened before it started. The history keeps the last twenty runs, and
writes them out so they survive a restart.

```rust,no_run
use foodshare_orchestrator::history::{History, DEFAULT_LIMIT};

let history = History::load(history::default_path(), DEFAULT_LIMIT)?;
history.record(record)?;
```

The file lives in the state directory, not in the workspace: the history
belongs to the machine, not to the repository. The daemon serves it on
`/runs`.

A verification lands in the same history as a plan's run. The parts of
a run are the domains of a plan, or the stages of a verification, so
both read the same way.

Every front-end records: the daemon, the headless runner, the TUI and
the verification. The history is a record of what ran on the machine,
not of what one of them ran.

## The plan configuration

The plan has five domains, and a file at the workspace root may change
two things about it: which domains run, and what a domain runs. Every
other domain keeps the built-in shape, so a file with one line in it
does not have to restate the whole plan.

```toml
# .foodshare-verify.toml
skip = ["wasm"]

[[domain]]
name = "web"

[[domain.step]]
label = "Web lint"
program = "bun"
args = ["run", "lint"]
cwd = "foodshare-web"
```

A step's `cwd` is relative to the workspace root, so the file is the
same on every machine. The file is optional: without it, the built-in
plan is the plan. `.foodshare-verify.toml.example` in the repository root
is a starting point.

The same file configures the full verification. Its stages run in order
after the toolchain policy check and the disk healing, and the file
replaces the ones after those:

```toml
verify_skip = ["node-guard"]

[[verify]]
label = "Rust workspace tests"
program = "cargo"
args = ["test", "--workspace"]
cwd = "foodshare-tools"
```

## Cancellation

A cancellation reaches the process that is running, not only the steps
after it. The step leads its own process group, so stopping it stops
everything it started: `cargo test` leaves the test binaries running
otherwise, and they keep the build directory locked.

The verification's stages go through the same runner as the plan's
steps, so they get the same timeout, the same cancellation and the same
errors. `fs-verify` stops on Ctrl-C rather than orphaning the build it
is running.

## Timeouts

A step that overruns its timeout is stopped, so a hung process fails the
step rather than hanging the orchestrator — and with it the daemon. The
default is thirty minutes, which is generous for a build, and
`FOODSHARE_STEP_TIMEOUT_SECS` overrides it.

## Retries and disk healing

A failing step is retried, and the disk is healed between attempts: a
build that runs out of space is the most common reason for a failure that
goes away on its own.

```rust,no_run
use foodshare_orchestrator::disk;

# async fn run(root: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
let report = disk::heal(root, disk::MIN_FREE_GB, false).await?;
for action in &report.actions {
    println!("{action}");
}
# Ok(())
# }
```

## The full verification

`fs-verify` runs the cross-repository check: the toolchain policy in
every repository, the disk, the Rust workspace, the web build, the
mobile smoke tests and the backend edge function tests. It is a plan of
its own — it reaches into every repository, and it runs the mobile
*smoke* suite rather than the mobile domain.

```rust,no_run
use foodshare_orchestrator::{Verifier, Workspace};

let workspace = Workspace::discover()?;
let verifier = Verifier::new(&workspace);
let report = verifier.run(workspace.root()).await;

for stage in &report.stages {
    println!("{}: {}", stage.label, stage.success);
}
```

The stages can be left out, for the places where they do not apply: the
mobile smoke tests need a booted simulator, and the toolchain policy
check is a separate command of its own.

## Workspace discovery

The workspace root is the directory that holds `foodshare-app`. It is
found by walking up from the current directory, so the answer is the same
whether the tools are run from the workspace, from a repository in it, or
from a directory inside one. `FOODSHARE_WORKSPACE_ROOT` overrides it.

Every binary in this repository uses this one answer. The tools are run
from all sorts of directories, and five copies of the same lookup gave
five different answers.

It lives in `foodshare-core` rather than here: it is shared
infrastructure, and the binaries that only need a path should not have to
depend on the orchestration to get one.

```rust,no_run
use foodshare_core::workspace::Workspace;

# fn run() {
let workspace = Workspace::discover().expect("workspace");
println!("{}", workspace.root().display());
println!("{}", workspace.web().display());
# }
```

A binary that takes an `--app-dir` uses `Workspace::with_app_dir`, which
keeps the app repository where it was given and finds the other
repositories beside it.

## Front-ends

| Front-end                    | How it drives the orchestrator              |
| ---------------------------- | ------------------------------------------- |
| `fs-auto`                    | The headless run-until-green command        |
| `fs-tui`                     | The live monitor, over the same state       |
| `fs-orchestrator serve`      | The HTTP daemon                             |

The library itself has no HTTP dependency, so the CLI and the TUI do not
pay for it.
