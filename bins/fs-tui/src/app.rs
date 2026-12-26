//! The TUI's own state: where it reads from, and how it reacts to keys.

use std::time::Instant;

use crossterm::event::KeyCode;
use foodshare_orchestrator::{DomainKind, Orchestrator, State, Workspace, disk};

use crate::daemon::DaemonClient;

/// How many lines the log pane scrolls at a time.
const PAGE: usize = 10;

/// Where the TUI reads its state from.
#[derive(Debug, Clone)]
pub enum Source {
    /// The TUI owns the orchestrator.
    Local(Orchestrator),
    /// The TUI watches a daemon that is already running.
    Remote(DaemonClient),
}

impl Source {
    /// The state of the run in progress.
    pub(crate) async fn snapshot(&self) -> State {
        match self {
            Self::Local(orchestrator) => orchestrator.snapshot(),
            Self::Remote(client) => client.status().await.unwrap_or_else(State::idle),
        }
    }
}

/// The TUI's own state.
pub struct App {
    source: Source,
    /// The workspace the tools are run in.
    workspace: Workspace,
    /// The latest state, refreshed on the tick.
    pub state: State,
    pub selected: usize,
    pub started: Option<Instant>,
    pub message: String,
    pub should_quit: bool,
    /// Whether a run is in progress, so a second one is not started.
    running: bool,
    /// How far the log pane is scrolled up from the bottom, in lines.
    pub log_scroll: usize,
}

impl App {
    pub(crate) fn new(source: Source, workspace: Workspace) -> Self {
        Self {
            source,
            workspace,
            state: State::idle(),
            selected: 0,
            started: None,
            message: "q:quit  r:run domain  v:verify all  c:clean disk  PgUp/PgDn:scroll  h:help"
                .into(),
            should_quit: false,
            running: false,
            log_scroll: 0,
        }
    }

    pub(crate) const fn domains() -> [DomainKind; 5] {
        DomainKind::ALL
    }

    pub(crate) const fn selected_domain(&self) -> DomainKind {
        Self::domains()[self.selected]
    }

    pub(crate) fn on_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => {
                // The run belongs to this process, so it goes with it.
                if let Source::Local(orchestrator) = &self.source {
                    orchestrator.cancel();
                }
                self.should_quit = true;
            }
            KeyCode::Char('h') => {
                self.message =
                    "h:help  q:quit  r:run selected  v:verify all  x:cancel  c:clean disk  j/k:nav  PgUp/PgDn:scroll"
                        .into();
            }
            KeyCode::Char('r') => self.start_domain(self.selected_domain()),
            KeyCode::Char('v') => self.start_plan(),
            KeyCode::Char('c') => self.clean_disk(),
            KeyCode::Char('x') => self.cancel_run(),
            KeyCode::PageUp => self.scroll_log_up(PAGE),
            KeyCode::PageDown => self.scroll_log_down(PAGE),
            KeyCode::Home => self.scroll_log_to_top(),
            KeyCode::End => self.scroll_log_to_bottom(),
            KeyCode::Down | KeyCode::Char('j') => {
                self.selected = (self.selected + 1) % Self::domains().len();
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.selected = if self.selected == 0 {
                    Self::domains().len() - 1
                } else {
                    self.selected - 1
                };
            }
            _ => {}
        }
    }

    /// Stop the run in progress.
    fn cancel_run(&mut self) {
        match self.source.clone() {
            Source::Local(orchestrator) => {
                orchestrator.cancel();
                self.message = "⏹ cancelling the run...".into();
            }
            Source::Remote(client) => {
                tokio::spawn(async move {
                    client.cancel().await;
                });
                self.message = "⏹ asked the daemon to stop the run".into();
            }
        }
    }

    /// Scroll the log pane up.
    const fn scroll_log_up(&mut self, lines: usize) {
        self.log_scroll = self.log_scroll.saturating_add(lines);
    }

    /// Scroll the log pane down.
    const fn scroll_log_down(&mut self, lines: usize) {
        self.log_scroll = self.log_scroll.saturating_sub(lines);
    }

    /// Scroll the log pane to the start.
    const fn scroll_log_to_top(&mut self) {
        self.log_scroll = usize::MAX / 2;
    }

    /// Scroll the log pane to the end.
    const fn scroll_log_to_bottom(&mut self) {
        self.log_scroll = 0;
    }

    /// Start one domain, if nothing else is running.
    fn start_domain(&mut self, kind: DomainKind) {
        if self.running {
            self.message = format!("⚠ {} is already running", kind.label());
            return;
        }
        self.running = true;
        self.started = Some(Instant::now());
        self.message = format!("▶ running {}...", kind.label());

        match self.source.clone() {
            Source::Local(orchestrator) => {
                tokio::spawn(async move {
                    let outcome = orchestrator.run_domain(kind).await;
                    match outcome {
                        Ok(outcome) => tracing::info!(
                            domain = kind.name(),
                            success = outcome.success,
                            duration_ms = outcome.duration_ms,
                            "domain finished"
                        ),
                        Err(e) => {
                            tracing::error!(domain = kind.name(), error = %e, "domain failed");
                        }
                    }
                });
            }
            Source::Remote(client) => {
                tokio::spawn(async move {
                    if !client.run(kind).await {
                        tracing::error!(domain = kind.name(), "the daemon did not accept the run");
                    }
                });
            }
        }
    }

    /// Start the whole plan.
    fn start_plan(&mut self) {
        if self.running {
            self.message = "⚠ a run is already in progress".into();
            return;
        }
        self.running = true;
        self.started = Some(Instant::now());
        self.message = "Running full verify — Rust→WASM→Web→Backend→Mobile".into();

        match self.source.clone() {
            Source::Local(orchestrator) => {
                tokio::spawn(async move {
                    let outcome = orchestrator.run_plan().await;
                    match outcome {
                        Ok(outcome) => tracing::info!(
                            success = outcome.success,
                            duration_ms = outcome.duration_ms,
                            "plan finished"
                        ),
                        Err(e) => tracing::error!(error = %e, "plan failed"),
                    }
                });
            }
            Source::Remote(client) => {
                tokio::spawn(async move {
                    if !client.run_all().await {
                        tracing::error!("the daemon did not accept the run");
                    }
                });
            }
        }
    }

    /// Prune the build artefacts.
    fn clean_disk(&mut self) {
        let root = self.workspace.root().to_path_buf();
        let removed = disk::clean_artifacts(&root);
        self.message = if removed.is_empty() {
            "🧹 nothing to clean".into()
        } else {
            format!("🧹 cleaned {} artefact director(ies)", removed.len())
        };
    }

    /// Refresh the state from the source.
    pub(crate) async fn on_tick(&mut self) {
        let snapshot = self.source.snapshot().await;
        if !snapshot.running && self.running {
            self.running = false;
            self.message = "✓ run finished".into();
        }
        self.state = snapshot;
    }
}
