use anyhow::Result;
use nix::{
    sys::signal::{Signal, killpg},
    unistd::Pid,
};
use std::{
    io::{self, Read, Write},
    os::unix::process::CommandExt,
    process::{Command, Output, Stdio},
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

use super::{Lines, active, check};

const TICK: Duration = Duration::from_millis(50);

/// Drain both pipes concurrently, but run callbacks only on the operation's thread.
/// Process groups keep cancellation effective while the shell is waiting on a build.
pub(crate) fn output(
    cmd: &mut Command,
    input: Option<String>,
    mut observe: impl FnMut(Option<&str>),
) -> Result<Output> {
    check()?;
    if !active() && input.is_none() {
        return Ok(cmd.output()?);
    }
    if active() {
        cmd.process_group(0);
    }
    if input.is_some() {
        cmd.stdin(Stdio::piped());
    }
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let (tx, rx) = mpsc::sync_channel(32);
    let read = |mut pipe: Box<dyn Read + Send>, channel: usize| {
        let tx = tx.clone();
        thread::spawn(move || {
            let mut buf = [0; 8192];
            loop {
                let chunk = match pipe.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => Ok((channel, buf[..n].to_vec())),
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => Err(e),
                };
                let done = chunk.is_err();
                if tx.send(chunk).is_err() || done {
                    break;
                }
            }
        });
    };
    read(Box::new(child.stdout.take().unwrap()), 0);
    read(Box::new(child.stderr.take().unwrap()), 1);
    if let Some(input) = input {
        let mut stdin = child.stdin.take().unwrap();
        let errors = tx.clone();
        thread::spawn(move || {
            if let Err(e) = stdin.write_all(input.as_bytes()) {
                let _ = errors.send(Err(e));
            }
        });
    }
    drop(tx);
    let mut buffers = [Vec::new(), Vec::new()];
    let mut lines = [Lines::default(), Lines::default()];
    let mut exited = None;
    let result: Result<_> = (|| loop {
        check()?;
        if exited.is_none()
            && let Some(status) = child.try_wait()?
        {
            exited = Some((status, Instant::now()));
        }
        // A detached grandchild may inherit a pipe. Never wait indefinitely for EOF.
        if let Some((status, since)) = exited
            && since.elapsed() > Duration::from_millis(500)
        {
            break Ok(status);
        }
        match rx.recv_timeout(TICK) {
            Ok(chunk) => {
                let (channel, chunk) = chunk?;
                if active() {
                    lines[channel].push(&chunk, &mut observe);
                }
                let buf = &mut buffers[channel];
                buf.extend(chunk);
                if active() && buf.len() > 1024 * 1024 {
                    buf.drain(..512 * 1024);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                if let Some((status, _)) = exited {
                    break Ok(status);
                }
                if !active() {
                    break Ok(child.wait()?);
                }
                thread::sleep(TICK);
            }
        }
    })();
    if result.is_err() && exited.is_none() {
        if active() {
            let _ = killpg(Pid::from_raw(child.id() as i32), Signal::SIGKILL);
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    let status = result?;
    for line in &mut lines {
        line.finish(&mut observe);
    }
    let [stdout, stderr] = buffers;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

/// Redaction must see whole lines, even if a credential spans multiple reads.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::cancelled;
    use crate::progress::{cleanup, with};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    #[test]
    fn cancellation_interrupts_a_busy_shell_and_restores_the_outer_scope() {
        let cancel = Arc::new(AtomicBool::new(false));
        let mut seen = Vec::new();
        with(
            cancel.clone(),
            |_, _, _| {},
            || {
                let start = Instant::now();
                let result = output(
                    Command::new("sh").args(["-c", "echo hello; echo warning >&2; sleep 5"]),
                    None,
                    |line| {
                        seen.push(line.unwrap().to_owned());
                        if seen.len() == 2 {
                            cancel.store(true, Ordering::Release);
                        }
                    },
                );
                assert!(result.is_err());
                assert!(start.elapsed() < Duration::from_secs(3));
                seen.sort();
                assert_eq!(seen, ["hello", "warning"]);
                cleanup(|| assert!(active() && !cancelled()));
                assert!(cancelled());
            },
        );
        assert!(!active() && !cancelled());
    }

    #[test]
    fn fragmented_output_preserves_complete_lines() {
        let mut lines = Lines::default();
        let mut seen = Vec::new();
        let mut capture = |line: Option<&str>| seen.push(line.unwrap().to_owned());
        lines.push(b"secret=first-", &mut capture);
        lines.push(b"second\r\nnext\rprogress", &mut capture);
        lines.finish(capture);
        assert_eq!(seen, ["secret=first-second", "next", "progress"]);
    }
}
