//! Unit tests for the runner module.

use super::*;
use crate::domain::{DomainKind, Step};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::unbounded_channel;

fn step(program: &str, args: &[&str]) -> Step {
    Step::new(DomainKind::Rust, "test", program, args, ".")
}

/// A flag that is never set.
fn not_cancelled() -> AtomicBool {
    AtomicBool::new(false)
}

#[tokio::test]
async fn test_successful_step_reports_success() {
    let (tx, mut rx) = unbounded_channel();
    let outcome = run_step(&step("echo", &["hello"]), &tx, &not_cancelled())
        .await
        .expect("step runs");
    assert!(outcome.success);
    assert_eq!(outcome.exit_code, 0);

    let mut lines = Vec::new();
    while let Ok(line) = rx.try_recv() {
        lines.push(line.text);
    }
    assert_eq!(lines, vec!["hello"]);
}

#[tokio::test]
async fn test_failing_step_reports_failure() {
    let (tx, _rx) = unbounded_channel();
    let outcome = run_step(&step("false", &[]), &tx, &not_cancelled())
        .await
        .expect("step runs");
    assert!(!outcome.success);
    assert_eq!(outcome.exit_code, 1);
}

#[tokio::test]
async fn test_stderr_is_streamed_separately() {
    let (tx, mut rx) = unbounded_channel();
    let outcome = run_step(
        &step("sh", &["-c", "echo out; echo err 1>&2"]),
        &tx,
        &not_cancelled(),
    )
    .await
    .expect("step runs");
    assert!(outcome.success);

    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    while let Ok(line) = rx.try_recv() {
        match line.stream {
            Stream::Stdout => stdout.push(line.text),
            Stream::Stderr => stderr.push(line.text),
        }
    }
    assert_eq!(stdout, vec!["out"]);
    assert_eq!(stderr, vec!["err"]);
}

#[tokio::test]
async fn test_missing_program_is_a_command_not_found_error() {
    let (tx, _rx) = unbounded_channel();
    let error = run_step(
        &step("definitely-not-a-real-program-xyz", &[]),
        &tx,
        &not_cancelled(),
    )
    .await
    .expect_err("spawn fails");
    assert_eq!(
        error.code,
        foodshare_core::error::ErrorCode::CommandNotFound
    );
}

#[tokio::test]
async fn test_env_is_applied() {
    let (tx, mut rx) = unbounded_channel();
    let step = step("sh", &["-c", "echo $FOODSHARE_TEST_VAR"]).with_env("FOODSHARE_TEST_VAR", "42");
    run_step(&step, &tx, &not_cancelled())
        .await
        .expect("step runs");
    let mut lines = Vec::new();
    while let Ok(line) = rx.try_recv() {
        lines.push(line.text);
    }
    assert_eq!(lines, vec!["42"]);
}

#[test]
fn test_backoff_grows() {
    assert_eq!(backoff(1), Duration::from_secs(1));
    assert_eq!(backoff(3), Duration::from_secs(3));
    assert_eq!(backoff(0), Duration::from_secs(1));
}

#[test]
fn test_the_step_timeout_falls_back_to_the_default() {
    assert_eq!(parse_step_timeout(None), DEFAULT_STEP_TIMEOUT);
    assert_eq!(parse_step_timeout(Some("")), DEFAULT_STEP_TIMEOUT);
    assert_eq!(
        parse_step_timeout(Some("not a number")),
        DEFAULT_STEP_TIMEOUT
    );
    // Zero would mean "no limit", which is not what was asked for.
    assert_eq!(parse_step_timeout(Some("0")), DEFAULT_STEP_TIMEOUT);
    assert_eq!(parse_step_timeout(Some(" 90 ")), Duration::from_secs(90));
}

#[tokio::test]
async fn test_a_step_that_overruns_its_timeout_is_stopped() {
    let (tx, _rx) = unbounded_channel();
    let step = Step::new(DomainKind::Rust, "sleeper", "sh", &["-c", "sleep 30"], ".");
    let error = run_step_with_timeout(&step, &tx, Duration::from_millis(200), &not_cancelled())
        .await
        .expect_err("the step times out");
    assert!(
        error.to_string().contains("did not finish within"),
        "got: {error}"
    );
}

#[tokio::test]
async fn test_a_cancelled_step_is_stopped() {
    let (tx, _rx) = unbounded_channel();
    let cancelled = std::sync::Arc::new(AtomicBool::new(false));
    let step = Step::new(DomainKind::Rust, "sleeper", "sh", &["-c", "sleep 30"], ".");

    // Set the flag once the step is under way.
    let flag = cancelled.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        flag.store(true, Ordering::SeqCst);
    });

    let started = Instant::now();
    let error = run_step(&step, &tx, &cancelled)
        .await
        .expect_err("the step is cancelled");
    assert!(error.to_string().contains("cancelled"), "got: {error}");
    // It did not wait for the sleep to finish.
    assert!(started.elapsed() < Duration::from_secs(5));
}

/// The processes that are still running a command line holding `marker`.
///
/// `ps` is asked rather than `pgrep`, and it is asked directly rather
/// than through a shell: on Linux `pgrep -f` matches the command line
/// of the process that asks it, so `pgrep -f 'sleep 37'` counts the
/// command that asked, and the count is never zero.
///
/// A killed process that has not been reaped yet is a zombie, and a
/// zombie is gone for good — it cannot run anything, and it does not
/// count.
#[cfg(unix)]
fn still_running(marker: &str) -> Vec<String> {
    let listing = std::process::Command::new("ps")
        .arg("-A")
        .arg("-o")
        .arg("pid=,stat=,args=")
        .output();
    let Ok(listing) = listing else {
        return Vec::new();
    };
    String::from_utf8_lossy(&listing.stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let _pid = fields.next()?;
            let state = fields.next()?;
            let args = fields.collect::<Vec<_>>().join(" ");
            if args.contains(marker) && !state.starts_with('Z') {
                Some(args)
            } else {
                None
            }
        })
        .collect()
}

#[cfg(unix)]
#[tokio::test]
async fn test_a_cancelled_step_stops_what_it_started() {
    let (tx, _rx) = unbounded_channel();
    let cancelled = std::sync::Arc::new(AtomicBool::new(false));
    // The step starts a child of its own, the way `cargo test` does.
    // The step's sleeps carry a per-run unique duration as their
    // marker, so the leftover scan below counts only the step's own
    // processes: an unrelated host process — another session's
    // `sleep 37`, or even a `sleep 3700`, which used to substring-
    // match the marker — can no longer turn this test red. The pid
    // keeps two concurrent runs of this test on one host apart even
    // if they sample the same nanosecond.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("the clock is set")
        .subsec_nanos();
    let unique = nanos ^ std::process::id();
    let marker = format!("sleep 37.{unique:09}");
    let script = format!("{marker} & {marker}");
    let step = Step::new(
        DomainKind::Rust,
        "parent",
        "sh",
        &["-c", script.as_str()],
        ".",
    );

    let flag = cancelled.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        flag.store(true, Ordering::SeqCst);
    });

    let _ = run_step(&step, &tx, &cancelled).await;
    // Give the group a moment to be signalled.
    tokio::time::sleep(Duration::from_millis(800)).await;

    // Nothing of the step is left running.
    let leftover = still_running(&marker);
    assert!(
        leftover.is_empty(),
        "the step left processes behind: {leftover:?}"
    );
}
