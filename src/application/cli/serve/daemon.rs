use super::{DaemonCommand, DaemonReply};
use crate::cli::mode::Mode;
use crate::kernel::router::{App, router};
use anyhow::{Context, Result};
use infrastructure::providers::application_state::{ApplicationState, EXAMPLE};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    process::Command,
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, UnixListener},
    sync::Mutex,
    time::timeout,
};

use super::control::{dashboard_token, request, show, shutdown, socket};

pub async fn start(
    path: &Path,
    station: ApplicationState,
    port_override: Option<u16>,
    mode: Mode,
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
        station.mode.as_ref(),
        port,
        local_session,
        explicit_profile,
    )
        .hash(&mut hash);
    let message = format!("link-{:016x}", hash.finish());
    if mode == Mode::Foreground && restart {
        shutdown(&socket).await?;
    }
    if mode != Mode::Foreground {
        // Spawn a plain foreground server. Replaying "restart" would stop it twice.
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.args(["ui", "process", "start", "--foreground", "--port"])
            .arg(port.to_string());
        if path == Path::new(EXAMPLE) {
            cmd.arg("--example");
        } else {
            cmd.arg("--config").arg(path);
        }
        cmd.arg("--mode").arg(station.mode.as_ref());
        if no_key {
            cmd.arg("--no-key");
        }
        if let Some(profile) = explicit_profile {
            cmd.arg("--profile").arg(profile);
        }
        for (key, value) in &station.vars {
            cmd.arg("--set").arg(format!("{key}={value}"));
        }
        let link = crate::cli::background::Background::new(&socket, mode == Mode::Daemon)
            .start(
                cmd,
                restart,
                async || request(&socket, &message).await,
                async || shutdown(&socket).await,
            )
            .await?;
        return show(&link, &socket, None).await;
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
        live: crate::handlers::live::Hub::with_store(
            infrastructure::storage::server::ActivityStore(socket.with_extension("activity.json")),
        ),
        publication: Default::default(),
    };
    crate::kernel::publication::reconcile(&app).await?;
    let mut refresh = tokio::time::interval(Duration::from_secs(1));
    let mut routes = router(
        app.clone(),
        local_session,
        include_bytes!(concat!(env!("OUT_DIR"), "/app.js")).to_vec(),
        include_bytes!(concat!(env!("OUT_DIR"), "/app.css")).to_vec(),
    );
    let browser = Arc::new(std::sync::Mutex::new(crate::browser::BrowserAccess::new(
        socket.with_extension(format!("{}.browsers", listener.local_addr()?.port())),
        format!("http://{}", app.host),
        token,
    )));
    if !local_session {
        routes = routes.merge(crate::browser::routes(browser.clone()));
    }
    if socket.try_exists()? {
        fs::remove_file(&socket)?;
    }
    let control = UnixListener::bind(&socket)?;
    let code =
        (crate::browser::interactive() && !local_session).then(|| browser.lock().unwrap().issue());
    show(&link, &socket, code).await?;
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
                let code;
                let response = match input.parse::<DaemonCommand>() {
                    Ok(event @ (DaemonCommand::TokenChanged|DaemonCommand::AdminChanged)) => {
                        let revision = (event == DaemonCommand::TokenChanged).then(|| uuid::Uuid::new_v4().to_string());
                        app.live.admin_changed(revision.as_deref());
                        DaemonReply::Notified.as_ref()
                    }
                    Ok(DaemonCommand::Pair) if !local_session => {
                        code = browser.lock().unwrap().issue();
                        &code
                    }
                    Ok(DaemonCommand::Status) => DaemonReply::Running.as_ref(),
                    Ok(DaemonCommand::Cancel) if app.live.cancel(None).is_ok() => DaemonReply::Cancelled.as_ref(),
                    Ok(DaemonCommand::Cancel) => DaemonReply::Inactive.as_ref(),
                    Ok(DaemonCommand::Stop) if app.live.is_busy() || app.station.try_lock().is_err() => DaemonReply::Busy.as_ref(),
                    Ok(DaemonCommand::Stop) => {
                        drop(server);
                        if let Some(task) = app.publication.lock().await.take() {
                            task.abort();
                            let _ = task.await;
                        }
                        fs::remove_file(&socket)?;
                        drop(lock);
                        let _ = conn.write_all(DaemonReply::Stopped.as_ref().as_bytes()).await;
                        return Ok(());
                    }
                    Err(_) if input == message => &link,
                    _ => DaemonReply::Mismatch.as_ref(),
                };
                let _ = conn.write_all(response.as_bytes()).await;
            }
        }
    }
}
