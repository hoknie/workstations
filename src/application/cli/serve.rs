use crate::kernel::router::{App, router};
use anyhow::{Context, Result, bail, ensure};
use infrastructure::providers::application_state::{ApplicationState, EXAMPLE};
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
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, UnixListener, UnixStream},
    sync::Mutex,
    time::{sleep, timeout},
};
use uuid::Uuid;

const DEADLINE: Duration = Duration::from_secs(5);

fn socket(path: &Path) -> Result<PathBuf> {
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
fn dashboard_token(socket: &Path, port: Option<u16>) -> Result<String> {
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

async fn request(path: &Path, message: &str) -> Result<Option<String>> {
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

pub async fn cancel(path: &Path) -> Result<()> {
    match request(&socket(path)?, "cancel").await?.as_deref() {
        Some("cancelled") => println!("Cancellation requested"),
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

async fn shutdown(socket: &Path) -> Result<bool> {
    match request(socket, "stop").await?.as_deref() {
        Some("stopped") => Ok(true),
        None => Ok(false),
        _ => bail!("dashboard busy, wait for completion or run 'ws ui cancel'"),
    }
}

fn show(response: &str) -> Result<()> {
    ensure!(
        response.starts_with("http://127.0.0.1:"),
        "dashboard already running with different settings; run 'ws ui restart'"
    );
    println!("Workstation    {response}");
    Ok(())
}

async fn launch(path: &Path, message: &str, mut cmd: Command) -> Result<()> {
    if let Some(link) = request(path, message).await? {
        return show(&link);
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
            Ok(Some(link)) => match show(&link) {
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

pub async fn start(
    path: &Path,
    station: ApplicationState,
    port_override: Option<u16>,
    foreground: bool,
    no_key: bool,
    restart: bool,
    explicit_profile: Option<&str>,
) -> Result<()> {
    let configured = station.config["ui"]["port"]
        .as_u64()
        .map(u16::try_from)
        .transpose()?;
    let port = port_override.or(configured).unwrap_or(7310);
    let local_session = no_key || station.config["ui"]["require_key"] == false;
    if local_session {
        eprintln!("Warning: any local user can control this dashboard and reveal secrets.");
    }
    let socket = socket(path)?;
    let mut hash = DefaultHasher::new();
    (
        &station.config,
        &station.vars,
        &station.mode,
        port,
        local_session,
        explicit_profile,
    )
        .hash(&mut hash);
    let message = format!("link-{:016x}", hash.finish());
    if restart {
        shutdown(&socket).await?;
    }
    if !foreground {
        // Spawn a plain foreground server. Replaying "restart" would stop it twice.
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.args(["ui", "--foreground", "--port"])
            .arg(port.to_string());
        if path == Path::new(EXAMPLE) {
            cmd.arg("--example");
        } else {
            cmd.arg("--config").arg(path);
        }
        cmd.arg("--mode").arg(&station.mode);
        if no_key {
            cmd.arg("--no-key");
        }
        if let Some(profile) = explicit_profile {
            cmd.arg("--profile").arg(profile);
        }
        for (key, value) in &station.vars {
            cmd.arg("--set").arg(format!("{key}={value}"));
        }
        return launch(&socket, &message, cmd).await;
    }

    let lock = fs::File::create(socket.with_extension("lock"))?;
    lock.try_lock().context("dashboard already running")?;
    let listener = TcpListener::bind(("127.0.0.1", port))
        .await
        .with_context(|| format!("cannot listen on 127.0.0.1:{port}"))?;
    let host = listener.local_addr()?.to_string();
    let persistent = configured.filter(|&p| !local_session && p != 0 && p == port);
    let token = dashboard_token(&socket, persistent)?;
    let mut link = format!("http://{host}/");
    if !local_session {
        link.push('#');
        link.push_str(&token);
    }
    let app = App {
        host,
        auth: format!("Bearer {token}"),
        station: Arc::new(Mutex::new(station)),
        live: Default::default(),
        publication: Default::default(),
    };
    crate::kernel::publication::reconcile(&app).await?;
    let mut refresh = tokio::time::interval(Duration::from_secs(1));
    let routes = router(
        app.clone(),
        local_session,
        include_bytes!(concat!(env!("OUT_DIR"), "/app.js")).to_vec(),
        include_bytes!(concat!(env!("OUT_DIR"), "/app.css")).to_vec(),
    );
    if socket.try_exists()? {
        fs::remove_file(&socket)?;
    }
    let control = UnixListener::bind(&socket)?;
    show(&link)?;
    let mut server = Box::pin(axum::serve(listener, routes).into_future());
    loop {
        tokio::select! {
            _ = refresh.tick() => {
                // CLI overrides may change while the panel is running.
                let _ = crate::kernel::publication::reconcile(&app).await;
            }
            result = &mut server => return Ok(result?),
            accepted = control.accept() => {
                let (mut conn, _) = accepted?;
                let mut input = String::new();
                if !matches!(timeout(Duration::from_secs(1), (&mut conn).take(64).read_to_string(&mut input)).await, Ok(Ok(_))) {
                    continue;
                }
                let response = match input.as_str() {
                    "cancel" if app.live.cancel(None).is_ok() => "cancelled",
                    "cancel" => "inactive",
                    "stop" if app.live.is_busy() || app.station.try_lock().is_err() => "busy",
                    "stop" => {
                        drop(server);
                        if let Some(task) = app.publication.lock().await.take() {
                            task.abort();
                            let _ = task.await;
                        }
                        fs::remove_file(&socket)?;
                        drop(lock);
                        let _ = conn.write_all(b"stopped").await;
                        return Ok(());
                    }
                    value if value == message => &link,
                    _ => "mismatch",
                };
                let _ = conn.write_all(response.as_bytes()).await;
            }
        }
    }
}
