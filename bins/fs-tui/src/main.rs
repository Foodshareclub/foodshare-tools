//! FoodShare TUI — live mono-ecosystem build/test monitor
//!
//! The TUI is a front-end over `foodshare-orchestrator`: the same
//! implementation the CLI and the HTTP daemon drive. It shows the five
//! verification domains and their live state, and starts them on demand.
//!
//! - Rust 2024 (cargo test --workspace, bench)
//! - WASM (wasm-pack 5 crates)
//! - Web (Next.js Turbopack, tsrs, oxlint/biome)
//! - Backend (deno edge function tests)
//! - Mobile (Skip transpile, Maestro, Gradle)
//!
//! Run: `cargo run --bin fs-tui` or `cargo run --bin fs-tui -- verify`

mod app;
mod cli;
mod daemon;
mod ui;

use std::io;
use std::time::Duration;

use anyhow::Result;
use clap::Parser;
use crossterm::{
    event::{self, Event},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{backend::Backend, prelude::*};

use app::{App, Source};
use cli::Cli;
use daemon::DaemonClient;
use ui::ui;

use foodshare_orchestrator::{Options, Orchestrator, Workspace};

/// How often the screen is redrawn.
const TICK: Duration = Duration::from_millis(200);

/// How long the keyboard is polled for between redraws.
const POLL: Duration = Duration::from_millis(50);

async fn run_app<B: Backend>(terminal: &mut Terminal<B>, mut app: App) -> Result<()>
where
    B::Error: Send + Sync + 'static,
{
    let mut tick = tokio::time::interval(TICK);

    loop {
        terminal.draw(|f| ui(f, &app))?;

        tokio::select! {
            _ = tick.tick() => {
                app.on_tick().await;
            }
            maybe_event = async {
                if event::poll(POLL).unwrap_or(false) {
                    Some(event::read())
                } else {
                    None
                }
            } => {
                if let Some(Ok(Event::Key(key))) = maybe_event {
                    app.on_key(key.code);
                    if app.should_quit {
                        return Ok(());
                    }
                }
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let workspace = Workspace::discover()?;
    let history = foodshare_orchestrator::history::History::load(
        cli.state
            .or_else(foodshare_orchestrator::history::default_path),
        foodshare_orchestrator::history::DEFAULT_LIMIT,
    )?;
    let orchestrator = Orchestrator::from_workspace(workspace.clone(), Options::default())?
        .with_history(std::sync::Arc::new(history));

    // Non-interactive mode: run one domain, or the whole plan. With a
    // daemon, the daemon runs it — the same run, in the same place.
    if let Some(command) = cli.command {
        let client = cli.daemon.as_ref().map(DaemonClient::new);
        let code = match (command.domain(), client) {
            (Some(kind), Some(client)) => {
                println!("fs-tui: asking the daemon to run {}", kind.label());
                match client.run_and_wait(kind).await {
                    Some(outcome) => {
                        println!(
                            "{} {} ({}ms)",
                            outcome.kind.label(),
                            if outcome.success { "PASS" } else { "FAIL" },
                            outcome.duration_ms
                        );
                        i32::from(!outcome.success)
                    }
                    None => {
                        println!("❌ the daemon did not answer");
                        1
                    }
                }
            }
            (Some(kind), None) => {
                println!("fs-tui: running {}", kind.label());
                let outcome = orchestrator.run_domain(kind).await?;
                println!(
                    "{} {} ({}ms)",
                    outcome.kind.label(),
                    if outcome.success { "PASS" } else { "FAIL" },
                    outcome.duration_ms
                );
                i32::from(!outcome.success)
            }
            (None, Some(client)) => {
                println!("fs-tui: asking the daemon to verify every domain");
                match client.run_all_and_wait().await {
                    Some(outcome) => {
                        print_outcome(&outcome);
                        i32::from(!outcome.success)
                    }
                    None => {
                        println!("❌ the daemon did not answer");
                        1
                    }
                }
            }
            (None, None) => {
                println!("fs-tui: verifying every domain");
                let outcome = orchestrator.run_plan().await?;
                print_outcome(&outcome);
                i32::from(!outcome.success)
            }
        };
        std::process::exit(code);
    }

    // Interactive TUI
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let source = match cli.daemon {
        Some(url) => {
            println!("fs-tui: watching the daemon at {url}");
            Source::Remote(DaemonClient::new(url))
        }
        None => Source::Local(orchestrator),
    };

    let app = App::new(source, workspace);
    let res = run_app(&mut terminal, app).await;

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    if let Err(e) = res {
        eprintln!("tui error: {e:?}");
    }
    Ok(())
}

/// Print what a run did.
fn print_outcome(outcome: &foodshare_orchestrator::PlanOutcome) {
    for domain in &outcome.domains {
        println!(
            "{} {} ({}ms)",
            domain.kind.label(),
            if domain.success { "PASS" } else { "FAIL" },
            domain.duration_ms
        );
    }
    if outcome.success {
        println!("🎉 all green in {}ms", outcome.duration_ms);
    } else {
        println!("❌ failed after {}ms", outcome.duration_ms);
    }
}
