use super::{DaemonCommand, DaemonReply};
use anyhow::{Context, Result, bail, ensure};
use infrastructure::providers::application_state::EXAMPLE;
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{ErrorKind, Write},
    os::unix::{
        fs::{MetadataExt, OpenOptionsExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
    time::{sleep, timeout},
};
use uuid::Uuid;

pub(super) const DEADLINE: Duration = Duration::from_secs(5);

pub(super) fn socket(path: &Path) -> Result<PathBuf> {
    // Keep control traffic and capability URLs out of shared project directories.
    let dir = infrastructure::storage::server::control_directory()?;
    let mut hash = DefaultHasher::new();
    if path == Path::new(EXAMPLE) {
        path.hash(&mut hash);
    } else {
        path.canonicalize()?.hash(&mut hash);
    }
    Ok(dir.join(format!("{:016x}.sock", hash.finish())))
}

// A fixed dashboard URL also needs a stable fragment. Keep it in the
// owner-only control directory and scope it to this workspace and port.
pub(super) fn dashboard_token(socket: &Path, port: Option<u16>) -> Result<String> {
    let generate = || format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let Some(port) = port else {
        return Ok(generate());
    };
    let path = socket.with_extension(format!("{port}.token"));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
    {
        Ok(mut file) => {
            let token = generate();
            file.write_all(token.as_bytes())?;
            Ok(token)
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            let meta = fs::symlink_metadata(&path)?;
            ensure!(
                meta.is_file() && meta.mode() & 0o077 == 0 && meta.len() == 64,
                "expected private dashboard token file {}",
                path.display()
            );
            let token = fs::read_to_string(&path)?;
            ensure!(
                token.bytes().all(|b| b.is_ascii_hexdigit()),
                "invalid dashboard token file {}",
                path.display()
            );
            Ok(token)
        }
        Err(e) => Err(e.into()),
    }
}

pub(super) async fn request(path: &Path, message: &str) -> Result<Option<String>> {
    timeout(DEADLINE, async {
        let mut conn = match UnixStream::connect(path).await {
            Ok(conn) => conn,
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused) => {
                return Ok(None);
            }
            Err(e) => return Err(e.into()),
        };
        conn.write_all(message.as_bytes()).await?;
        conn.shutdown().await?;
        let mut response = String::new();
        conn.take(512).read_to_string(&mut response).await?;
        ensure!(!response.is_empty(), "dashboard closed the control socket");
        Ok(Some(response))
    })
    .await
    .context("dashboard control timed out")?
}

pub(in crate::cli) async fn notify_admin(path: &Path, task: crate::cases::servers::ServerAction) {
    use crate::cases::servers::ServerAction;
    let message = match task {
        ServerAction::Status => return,
        op if op.changes_default_token() => DaemonCommand::TokenChanged,
        _ => DaemonCommand::AdminChanged,
    };
    // The write has committed even if the dashboard exits during notification.
    if let Ok(endpoint) = socket(path) {
        let _ = timeout(
            Duration::from_millis(500),
            request(&endpoint, message.as_ref()),
        )
        .await;
    }
}

async fn pairing_code(socket: &Path) -> Result<String> {
    request(socket, DaemonCommand::Pair.as_ref())
        .await?
        .context("dashboard is not running")
}
pub async fn pair(path: &Path) -> Result<()> {
    crate::browser::print_code(&pairing_code(&socket(path)?).await?)
}

pub async fn cancel(path: &Path) -> Result<()> {
    match request(&socket(path)?, DaemonCommand::Cancel.as_ref())
        .await?
        .map(|s| s.parse::<DaemonReply>())
    {
        Some(Ok(DaemonReply::Cancelled)) => println!("Cancellation requested"),
        Some(_) => bail!("no cancellable dashboard operation"),
        None => bail!("dashboard is not running"),
    }
    Ok(())
}

pub async fn stop(path: &Path) -> Result<()> {
    if shutdown(&socket(path)?).await? {
        println!("Dashboard stopped");
    } else {
        println!("Dashboard is not running");
    }
    Ok(())
}

pub(super) async fn shutdown(socket: &Path) -> Result<bool> {
    match request(socket, DaemonCommand::Stop.as_ref())
        .await?
        .map(|s| s.parse::<DaemonReply>())
    {
        Some(Ok(DaemonReply::Stopped)) => Ok(true),
        None => Ok(false),
        _ => bail!("dashboard busy, wait for completion or run 'ws ui cancel'"),
    }
}

pub(super) async fn show(response: &str, socket: &Path, code: Option<String>) -> Result<()> {
    ensure!(
        response.starts_with("http://127.0.0.1:"),
        "dashboard already running with different settings; run 'ws ui process restart'"
    );
    if crate::browser::interactive() && response.contains('#') {
        let code = match code {
            Some(value) => value,
            None => pairing_code(socket).await?,
        };
        crate::browser::launch(response, &code);
    } else {
        println!("Workstation    {response}");
    }
    Ok(())
}

pub(super) async fn launch(path: &Path, message: &str, mut cmd: Command) -> Result<()> {
    if let Some(link) = request(path, message).await? {
        return show(&link, path, None).await;
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    // SAFETY: setsid is async-signal-safe and doesn't touch the parent runtime.
    unsafe {
        cmd.pre_exec(|| nix::unistd::setsid().map(|_| ()).map_err(Into::into));
    }
    let mut child = cmd.spawn()?;
    let started = Instant::now();
    let failure = loop {
        if started.elapsed() >= DEADLINE {
            break anyhow::anyhow!("dashboard did not start within 5 seconds");
        }
        match request(path, message).await {
            Ok(Some(link)) => match show(&link, path, None).await {
                Ok(()) => return Ok(()),
                Err(e) => break e,
            },
            Err(e) => break e,
            Ok(None) => {}
        }
        if child.try_wait()?.is_some() {
            let output = child.wait_with_output()?;
            bail!(
                "dashboard startup failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        sleep(Duration::from_millis(25)).await;
    };
    let _ = child.kill();
    let _ = child.wait();
    Err(failure)
}

pub async fn status(path: &Path, json: bool) -> Result<()> {
    let running = match request(&socket(path)?, DaemonCommand::Status.as_ref())
        .await?
        .map(|s| s.parse::<DaemonReply>())
    {
        // Older dashboards reply "mismatch" to unknown control messages.
        Some(Ok(DaemonReply::Running | DaemonReply::Mismatch)) => true,
        None => false,
        _ => bail!("unexpected dashboard response"),
    };
    if json {
        println!("{}", serde_json::json!({"running":running}));
    } else {
        println!(
            "Dashboard is {}",
            if running { "running" } else { "stopped" }
        );
    }
    Ok(())
}
