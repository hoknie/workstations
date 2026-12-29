use super::registration;

use crate::portal::types::startup::PortalStartup;
use crate::portal::{Portal, backup, operations, registry, server, tls};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{UnixListener, UnixStream},
    time::{sleep, timeout},
};
use workspaces::text;
pub(super) fn socket(home: &Path) -> PathBuf {
    home.join("control.sock")
}
pub(super) async fn control(home: &Path, command: &str) -> Result<String> {
    timeout(Duration::from_secs(3), async {
        let mut s = UnixStream::connect(socket(home)).await?;
        s.write_all(command.as_bytes()).await?;
        s.shutdown().await?;
        let mut v = String::new();
        s.take(8192).read_to_string(&mut v).await?;
        ensure!(!v.is_empty(), "empty response");
        Ok(v)
    })
    .await?
}
pub(super) async fn query(home: &Path, command: super::PortalCommand) -> Result<Option<String>> {
    match control(home, command.as_ref()).await {
        Ok(value) => Ok(Some(value)),
        Err(e)
            if e.downcast_ref::<std::io::Error>().is_some_and(|err| {
                matches!(
                    err.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
                )
            }) =>
        {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}
pub(super) async fn stop(home: &Path) -> Result<bool> {
    if let Some(reply) = query(home, super::PortalCommand::Stop).await? {
        ensure!(
            reply == super::PortalReply::Stopping.as_ref(),
            "portal busy"
        );
        for _ in 0..100 {
            if !socket(home).exists() {
                return Ok(true);
            }
            sleep(Duration::from_millis(50)).await;
        }
        anyhow::bail!("portal still stopping")
    }
    Ok(false)
}
pub(super) fn command(path: &Path, team: bool, port: u16) -> Result<Command> {
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.args(["portal", "--foreground", "--port", &port.to_string()]);
    if path.exists() {
        cmd.arg("-c").arg(path);
    }
    cmd.arg("process").arg(if team { "serve" } else { "start" });
    Ok(cmd)
}
pub(super) fn origin(cfg: &Value, addr: std::net::SocketAddr) -> Result<String> {
    let secure = cfg["tls"].is_object() || cfg["trusted_proxy"].is_string();
    let proto = if secure { "https" } else { "http" };
    let fallback = format!("{proto}://{addr}");
    let url = registry::endpoint(cfg["public_url"].as_str().unwrap_or(&fallback))?;
    ensure!(url.scheme() == proto, "unexpected public URL scheme");
    Ok(url.origin().ascii_serialization())
}
pub(super) fn lock(home: &Path) -> Result<fs::File> {
    let file = fs::File::create(home.join("server.lock"))?;
    file.try_lock().context("portal already running")?;
    Ok(file)
}
pub(super) async fn foreground(startup: PortalStartup, port: u16) -> Result<()> {
    let _lock = lock(&startup.home)?;
    let listener = startup.bind(port).await?;
    let host = listener.local_addr()?.ip();
    let origin = origin(&startup.cfg, listener.local_addr()?)?;
    let p = Portal::new(startup, origin).await?;
    let home = p.configuration.home.clone();
    let team = p.configuration.team;
    let tls = tls::acceptor(&p)?;
    ensure!(
        host.is_loopback() || tls.is_some() || p.configuration.cfg["trusted_proxy"].is_string(),
        "TLS required"
    );
    operations::recover(&p).await?;
    crate::portal::engine::managed::resume(&p).await?;
    let mut routes = server::router(p.clone());
    let browser = if team {
        None
    } else {
        use sha2::{Digest, Sha256};
        let scope = Sha256::digest(p.configuration.path.as_os_str().as_encoded_bytes());
        let file = home.join(format!(
            "browser-{scope:x}-{}.json",
            listener.local_addr()?.port()
        ));
        let access =
            std::sync::Arc::new(std::sync::Mutex::new(crate::browser::BrowserAccess::new(
                file,
                p.configuration.origin.clone(),
                p.configuration.token.clone(),
            )));
        routes = routes.merge(crate::browser::routes(access.clone()));
        Some(access)
    };
    let file = socket(&home);
    if file.try_exists()? {
        fs::remove_file(&file)?
    }
    let unix = UnixListener::bind(&file)?;
    let url = format!("{}/", p.configuration.origin);
    let link = if team {
        url.clone()
    } else {
        format!("{url}#token={}", p.configuration.token)
    };
    if let Some(access) = &browser
        && crate::browser::interactive()
    {
        crate::browser::launch(&link, &access.lock().unwrap().issue());
    } else {
        println!("{link}");
    }
    if team
        && p.db.list(RecordKind::Users).await?.is_empty()
        && p.configuration.cfg["users"]
            .as_array()
            .is_none_or(|v| v.is_empty())
        && p.db.get(RecordKind::Meta, "bootstrapped").await?.is_none()
    {
        let setup = crate::portal::access::bootstrap(&p).await?;
        p.db.put(RecordKind::Meta, "bootstrapped", &serde_json::json!(true))
            .await?;
        if std::io::IsTerminal::is_terminal(&std::io::stdout()) {
            println!("One-time setup: {setup}");
        } else {
            eprintln!("Use ws portal access recover on this host to obtain the setup URL.");
        }
    }
    tokio::spawn(backup::scheduled(p.clone()));
    let mut serve = Box::pin(p.serve_http(listener, tls, routes));
    let result = loop {
        tokio::select! {
            result = &mut serve => break result,
            _ = tokio::signal::ctrl_c() => break Ok(()),
            incoming = unix.accept() => {
                let (io, _) = incoming?;
                let mut command = Vec::new();
                let mut reader = BufReader::new(io);
                let mut bounded = (&mut reader).take(8192);
                let read = bounded.read_until(0, &mut command);
                if !matches!(timeout(Duration::from_secs(1), read).await, Ok(Ok(_))) {
                    continue;
                }
                if command == b"mcp\0" {
                    let portal = p.clone();
                    tokio::spawn(async move {
                        let _ = crate::portal::mcp::serve(portal, reader).await;
                    });
                    continue;
                }
                let mut io = reader.into_inner();
                let Ok(command) = String::from_utf8(command) else { continue };
                let code;
                let response = match command.parse::<super::PortalCommand>() {
                    Ok(super::PortalCommand::Pair) if let Some(access) = &browser => {
                        code = access.lock().unwrap().issue();
                        &code
                    }
                    Ok(super::PortalCommand::Url) => &url,
                    Ok(super::PortalCommand::Link) => &link,
                    Ok(super::PortalCommand::Stop) => {
                        if p.db.list(RecordKind::Operation).await?.iter().any(|v| text(&v["status"]) == portal_domain::OperationStatus::Running.as_ref()) {
                            super::PortalReply::Busy.as_ref()
                        } else {
                            p.lifecycle.shutdown.notify_one();
                            super::PortalReply::Stopping.as_ref()
                        }
                    }
                    Err(_) if !team && command.starts_with("register ") => {
                        if registration::register(&p, &command[9..]).await.is_ok() { super::PortalReply::Ok.as_ref() } else { super::PortalReply::Failed.as_ref() }
                    }
                    _ => super::PortalReply::Unsupported.as_ref(),
                };
                let _ = io.write_all(response.as_bytes()).await;
            }
        }
    };
    let _ = fs::remove_file(file);
    result
}
