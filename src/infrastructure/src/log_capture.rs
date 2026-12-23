//! The writer must outlive both a short-lived CLI and a restarted dashboard.
use std::{
    fs::File,
    io::{self, PipeWriter, Read, Write},
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

pub const CAPTURE_ARG: &str = "--internal-log-capture";

pub fn utc_time() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = now.as_secs();
    format!(
        "{:02}:{:02}:{:02}.{:03}Z",
        seconds / 3600 % 24,
        seconds / 60 % 60,
        seconds % 60,
        now.subsec_millis()
    )
}

pub(crate) fn writer(log: File) -> io::Result<PipeWriter> {
    let (reader, writer) = io::pipe()?;
    let mut capture = Command::new(std::env::current_exe()?)
        .arg(CAPTURE_ARG)
        .env_clear()
        .process_group(0)
        .stdin(reader)
        .stdout(log)
        .stderr(Stdio::null())
        .spawn()?;
    thread::spawn(move || {
        let _ = capture.wait();
    });
    Ok(writer)
}

pub fn capture(mut input: impl Read, mut output: impl Write) -> io::Result<()> {
    let mut buffer = [0; 8192];
    let mut start = true;
    loop {
        let size = input.read(&mut buffer)?;
        if size == 0 {
            return Ok(());
        }
        for part in buffer[..size].split_inclusive(|&byte| byte == b'\n') {
            if start {
                write!(output, "[ws {}] ", utc_time())?;
            }
            output.write_all(part)?;
            start = part.ends_with(b"\n");
        }
        output.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps_lines_once_across_reads_and_preserves_empty_lines() {
        let input = format!("{}\n\nend", "x".repeat(9000));
        let mut output = Vec::new();
        capture(input.as_bytes(), &mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        let prefix = regex::Regex::new(r"(?m)^\[ws \d\d:\d\d:\d\d\.\d{3}Z\] ").unwrap();
        assert_eq!(prefix.find_iter(&text).count(), 3);
        assert_eq!(prefix.replace_all(&text, ""), input);
    }
}
