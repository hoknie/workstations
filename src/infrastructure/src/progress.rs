//! Scoped observer for synchronous operations on a blocking worker thread.
use anyhow::{Result, ensure};
use nix::{
    sys::signal::{Signal, killpg},
    unistd::Pid,
};
use std::{
    cell::RefCell,
    io::{self, Read, Write},
    os::unix::process::CommandExt,
    process::{Command, Output, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use workspaces::Diagnostic;
type Observer = Box<dyn Fn(&str, &str, Value) + Send>;
struct Context {
    cancel: Arc<AtomicBool>,
    emit: Observer,
}
thread_local! {
    static CURRENT: RefCell<Option<Context>> = const { RefCell::new(None) };
}

pub fn with<T>(
    cancel: Arc<AtomicBool>,
    emit: impl Fn(&str, &str, Value) + Send + 'static,
    f: impl FnOnce() -> T,
) -> T {
    struct Restore(Option<Context>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CURRENT.replace(self.0.take());
        }
    }
    let _restore = Restore(CURRENT.replace(Some(Context {
        cancel,
        emit: Box::new(emit),
    })));
    f()
}

pub fn cleanup<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Arc<AtomicBool>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CURRENT.with_borrow_mut(|ctx| {
                if let (Some(ctx), Some(flag)) = (ctx, self.0.take()) {
                    ctx.cancel = flag;
                }
            });
        }
    }
    let _restore =
        Restore(CURRENT.with_borrow_mut(|ctx| ctx.as_mut().map(|c| std::mem::take(&mut c.cancel))));
    f()
}

pub fn active() -> bool {
    CURRENT.with_borrow(Option::is_some)
}
pub fn cancelled() -> bool {
    CURRENT.with_borrow(|ctx| {
        ctx.as_ref()
            .is_some_and(|c| c.cancel.load(Ordering::Acquire))
    })
}
pub fn check() -> Result<()> {
    ensure!(!cancelled(), Diagnostic::operation_cancelled());
    Ok(())
}
pub fn log(resource: &str, line: &str) {
    notify(resource, "log", || {
        Value::String(line.chars().take(4096).collect())
    });
}

pub fn emit(resource: &str, stage: &str, message: Diagnostic) {
    notify(resource, stage, || json!(message));
}

fn notify(resource: &str, stage: &str, message: impl FnOnce() -> Value) {
    CURRENT.with_borrow(|ctx| {
        if let Some(c) = ctx {
            (c.emit)(resource, stage, message())
        }
    });
}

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
#[derive(Default)]
pub(crate) struct Lines {
    pending: Vec<u8>,
    oversized: bool,
}
impl Lines {
    pub fn push(&mut self, chunk: &[u8], mut observe: impl FnMut(Option<&str>)) {
        for bytes in chunk.split_inclusive(|b| matches!(b, b'\r' | b'\n')) {
            if self.pending.len() + bytes.len() > 64 * 1024 {
                self.oversized = true;
            }
            if !self.oversized {
                self.pending.extend_from_slice(bytes);
            }
            if matches!(bytes.last(), Some(b'\n' | b'\r')) {
                self.finish(&mut observe);
            }
        }
    }
    pub fn finish(&mut self, mut observe: impl FnMut(Option<&str>)) {
        if self.oversized {
            observe(None);
        } else {
            let text = String::from_utf8_lossy(&self.pending);
            let line = text.trim_end();
            if !line.is_empty() {
                observe(Some(line));
            }
        }
        self.pending.clear();
        self.oversized = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
