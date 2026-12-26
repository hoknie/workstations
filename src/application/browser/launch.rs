use anyhow::{Result, ensure};
use std::{
    io::IsTerminal,
    process::{Command, Stdio},
};

pub(crate) fn interactive() -> bool {
    std::io::stdout().is_terminal() && std::env::var("WS_NO_OPEN").as_deref() != Ok("1")
}

pub(crate) fn print_code(code: &str) -> Result<()> {
    ensure!(
        code.len() == 12 && code.bytes().all(|b| b.is_ascii_hexdigit()),
        "browser pairing unavailable, restart the local server"
    );
    println!("{code}");
    Ok(())
}

pub(crate) fn launch(link: &str, code: &str) {
    let address = link.split('#').next().unwrap_or_default();
    println!("{address}");
    if code.len() != 12 || !code.bytes().all(|b| b.is_ascii_hexdigit()) {
        eprintln!("Browser pairing unavailable. Restart the local server.");
        return;
    }
    let opener = if cfg!(target_os = "macos") {
        "/usr/bin/open"
    } else {
        "xdg-open"
    };
    let mut command = Command::new(opener);
    command
        .arg(format!("{address}#pair={code}"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // macOS open exits when Launch Services accepts the URL. Wait for that
    // handoff before a short-lived terminal can hang up the child process.
    if cfg!(target_os = "macos") {
        if command.status().is_ok_and(|status| status.success()) {
            return;
        }
    } else {
        use std::os::unix::process::CommandExt;
        if let Ok(mut child) = command.process_group(0).spawn() {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            return;
        }
    }
    eprintln!("Open the address and enter this one-time code within 2 minutes: {code}");
}
