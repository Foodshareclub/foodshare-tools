//! The command runner: spawning, streaming, cancellation and timeout.

use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use foodshare_core::error::{Error, Result};
use tokio::process::Command;
use tokio::sync::mpsc::UnboundedSender;

use crate::domain::Step;
use crate::state::{LogLine, Stream};

use super::outcomes::{CommandOutcome, StepOutcome};
use super::timeout::step_timeout;

/// Run a command, streaming its output to `tx`.
///
/// This is the one place a command is run: the plan's steps and the
/// verification's stages both come through here, so both get the same
/// timeout, the same cancellation and the same errors.
///
/// # Errors
///
/// Returns an error when the plan, step or history operation fails.
#[allow(clippy::too_many_arguments)]
pub async fn run_command(
    label: &str,
    program: &str,
    args: &[String],
    cwd: &std::path::Path,
    env: &[(String, String)],
    tx: &UnboundedSender<LogLine>,
    cancelled: &AtomicBool,
    timeout: Duration,
) -> Result<CommandOutcome> {
    let started = Instant::now();

    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    // The child leads its own process group, so stopping it stops
    // everything it started. `cargo test` leaves the test binaries
    // running otherwise, and they keep the build directory locked.
    #[cfg(unix)]
    command.process_group(0);
    for (key, value) in env {
        command.env(key, value);
    }

    let mut child = command.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Error::command_not_found(program)
                .with_context(format!("running `{label}` in {}", cwd.display()))
        } else {
            Error::process(format!("Failed to spawn `{program}`: {e}"))
                .with_context(format!("running `{label}` in {}", cwd.display()))
        }
    })?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let stdout_task = stdout.map(|out| pump(out, tx.clone(), Stream::Stdout));
    let stderr_task = stderr.map(|err| pump(err, tx.clone(), Stream::Stderr));

    let status = match tokio::time::timeout(timeout, wait_for(label, &mut child, cancelled)).await {
        Ok(Ok(status)) => status,
        Ok(Err(e)) => return Err(e),
        Err(_) => {
            // The command is still running, so it is stopped rather than
            // left behind.
            stop_process(&mut child).await;
            return Err(Error::process(format!(
                "`{label}` did not finish within {}s and was stopped",
                timeout.as_secs()
            )));
        }
    };

    if let Some(task) = stdout_task {
        let () = task.await;
    }
    if let Some(task) = stderr_task {
        let () = task.await;
    }

    Ok(CommandOutcome {
        exit_code: status.code().unwrap_or(-1),
        success: status.success(),
        duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
    })
}

/// Run a step, streaming its output to `tx`.
///
/// The step is not retried here; retrying belongs to the caller, which
/// also owns the disk healing that goes with it. A step that is
/// cancelled is stopped, along with everything it started.
///
/// # Errors
///
/// Returns an error when the plan, step or history operation fails.
pub async fn run_step(
    step: &Step,
    tx: &UnboundedSender<LogLine>,
    cancelled: &AtomicBool,
) -> Result<StepOutcome> {
    run_step_with_timeout(step, tx, step_timeout(), cancelled).await
}

/// Run a step, with an explicit timeout.
///
/// # Errors
///
/// Returns an error when the plan, step or history operation fails.
pub async fn run_step_with_timeout(
    step: &Step,
    tx: &UnboundedSender<LogLine>,
    timeout: Duration,
    cancelled: &AtomicBool,
) -> Result<StepOutcome> {
    let env: Vec<(String, String)> = step
        .env
        .iter()
        .filter_map(|entry| {
            entry
                .split_once('=')
                .map(|(key, value)| (key.to_string(), value.to_string()))
        })
        .collect();

    let outcome = run_command(
        &step.label,
        &step.program,
        &step.args,
        std::path::Path::new(&step.cwd),
        &env,
        tx,
        cancelled,
        timeout,
    )
    .await?;

    Ok(StepOutcome {
        domain: step.domain,
        label: step.label.clone(),
        exit_code: outcome.exit_code,
        success: outcome.success,
        duration_ms: outcome.duration_ms,
    })
}

/// Copy a process's output to a channel, line by line.
async fn pump<R>(stream: R, tx: UnboundedSender<LogLine>, kind: Stream)
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    use tokio::io::{AsyncBufReadExt, BufReader};

    let mut lines = BufReader::new(stream).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if tx
            .send(LogLine {
                stream: kind,
                text: line,
            })
            .is_err()
        {
            // The receiver is gone; nobody is listening any more.
            break;
        }
    }
}

/// Wait for a process, watching for a cancellation.
async fn wait_for(
    label: &str,
    child: &mut tokio::process::Child,
    cancelled: &AtomicBool,
) -> Result<std::process::ExitStatus> {
    loop {
        if cancelled.load(Ordering::SeqCst) {
            stop_process(child).await;
            return Err(Error::process(format!("`{label}` was cancelled")));
        }
        match tokio::time::timeout(CANCEL_POLL, child.wait()).await {
            Ok(Ok(status)) => return Ok(status),
            Ok(Err(e)) => {
                return Err(Error::process(format!("Failed to wait for `{label}`: {e}")));
            }
            // Still running: look again.
            Err(_) => {}
        }
    }
}

/// Stop a process and everything it started.
///
/// The child leads its own process group, so the whole tree goes with it.
/// `cargo test` leaves the test binaries running otherwise, and they
/// would keep the build directory locked.
///
/// The group is signalled with `kill(2)` rather than with the `kill`
/// utility. The utility takes a process group as a *negative* argument
/// and has to tell that apart from a signal name, and on Linux it does
/// not always: `kill -KILL -<pgid>` reported success, yet only the group
/// leader was signalled, and everything the leader had started kept
/// running in the same group. The system call has no such ambiguity.
async fn stop_process(child: &mut tokio::process::Child) {
    #[cfg(unix)]
    if let Some(pid) = child.id() {
        // SAFETY: `kill` takes a process id and a signal, reads no memory
        // and touches no Rust state. A negative id names a process group.
        // The id comes from a child this process started, so the group is
        // its own and nothing else can be in it.
        let pid = i32::try_from(pid).unwrap_or(i32::MAX);
        let sent = unsafe { libc::kill(-pid, libc::SIGKILL) };
        if sent != 0 {
            tracing::debug!(
                "the process group {pid} could not be signalled: {}",
                std::io::Error::last_os_error()
            );
        }
    }
    let _ = child.start_kill();
    let _ = child.wait().await;
}

/// How often a running step is checked for cancellation.
const CANCEL_POLL: Duration = Duration::from_millis(200);

/// How long to wait between retry attempts.
#[must_use]
pub fn backoff(attempt: u32) -> Duration {
    Duration::from_secs(u64::from(attempt.max(1)))
}
