//! The TUI's screen: header, domain table, log pane, footer.

use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Cell, Paragraph, Row, Table, Wrap},
};

use foodshare_orchestrator::Status;

use crate::app::App;

fn status_style(status: Status) -> Style {
    let color = match status {
        Status::Idle => Color::DarkGray,
        Status::Running => Color::Yellow,
        Status::Pass => Color::Green,
        Status::Fail => Color::Red,
    };
    Style::default().fg(color)
}

#[allow(clippy::too_many_lines)]
pub fn ui(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(9),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(f.area());

    // Header
    let title = Paragraph::new(
        "  FoodShare Mono-Ecosystem — Rust 2024 + Bun + Next.js 16 + Supabase (TUI)",
    )
    .style(
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )
    .block(Block::default().borders(Borders::ALL).title(" fs-tui "));
    f.render_widget(title, chunks[0]);

    // Domains table
    let header = Row::new(vec![
        Cell::from(" Domain "),
        Cell::from(" Status "),
        Cell::from(" Detail "),
    ])
    .style(
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    )
    .height(1);

    let snapshot = app.state.clone();
    let rows = App::domains().into_iter().enumerate().map(|(index, kind)| {
        let domain = snapshot.domain(kind);
        let status = domain.map_or(Status::Idle, |d| d.status);
        let style = if index == app.selected {
            Style::default().bg(Color::DarkGray).fg(Color::White)
        } else {
            Style::default()
        };
        // The step that is running is more useful than the fixed detail.
        let detail = domain
            .and_then(|d| d.current_step.clone())
            .unwrap_or_else(|| kind.detail().to_string());
        Row::new(vec![
            Cell::from(format!(" {} {} ", kind.icon(), kind.label())),
            Cell::from(format!(" {} ", status.label())).style(status_style(status)),
            Cell::from(format!(" {detail} ")),
        ])
        .style(style)
        .height(1)
    });

    let table = Table::new(
        rows,
        [
            Constraint::Length(14),
            Constraint::Length(10),
            Constraint::Min(30),
        ],
    )
    .header(header)
    .block(
        Block::default()
            .borders(Borders::ALL)
            .title(" Domains (j/k select, r run, v verify) "),
    )
    .row_highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    f.render_widget(table, chunks[1]);

    // Logs for the selected domain
    let lines: Vec<foodshare_orchestrator::LogLine> = snapshot
        .domain(app.selected_domain())
        .map(|d| d.logs.clone())
        .unwrap_or_default();

    // The pane shows the tail of the log, and can be scrolled back
    // through it.
    let height = chunks[2].height.saturating_sub(2) as usize;
    let end = lines.len().saturating_sub(app.log_scroll);
    let start = end.saturating_sub(height);
    let visible = &lines[start..end];

    let mut spans: Vec<Line> = Vec::with_capacity(visible.len());
    for line in visible {
        // An error line that looks like any other line is an error line
        // nobody sees.
        let style = match line.stream {
            foodshare_orchestrator::Stream::Stderr => Style::default().fg(Color::Red),
            foodshare_orchestrator::Stream::Stdout => Style::default().fg(Color::White),
        };
        spans.push(Line::from(line.text.clone()).style(style));
    }

    let title = if app.log_scroll > 0 {
        format!(
            " Logs: {} {} (scrolled {} lines up — PageDown to return) ",
            app.selected_domain().icon(),
            app.selected_domain().label(),
            app.log_scroll
        )
    } else {
        format!(
            " Logs: {} {} ",
            app.selected_domain().icon(),
            app.selected_domain().label()
        )
    };

    let logs = Paragraph::new(spans)
        .block(Block::default().borders(Borders::ALL).title(title))
        .wrap(Wrap { trim: true });
    f.render_widget(logs, chunks[2]);

    // Footer
    let elapsed = app.started.map_or_else(
        || "-".into(),
        |s| format!("{:.1}s", s.elapsed().as_secs_f32()),
    );
    let footer = Paragraph::new(format!(
        " {} | elapsed: {} | {}",
        app.message,
        elapsed,
        app.selected_domain().detail()
    ))
    .style(Style::default().fg(Color::DarkGray))
    .block(Block::default().borders(Borders::ALL).title(" Help "));
    f.render_widget(footer, chunks[3]);
}
