use super::registration;
use crate::portal::{Portal, backup, operations, registry, server, tls};
use anyhow::{Context, Result, ensure};
use infrastructure::portal::RecordKind;
use serde_json::Value;
use std::{
    fs,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, UnixListener, UnixStream},
    time::{sleep, timeout},
};
use workspaces::text;
fn socket(home: &Path) -> PathBuf {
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
pub(super) async fn stop(home: &Path) -> Result<()> {
    if let Ok(reply) = control(home, super::PortalCommand::Stop.as_ref()).await {
        ensure!(
            reply == super::PortalReply::Stopping.as_ref(),
            "portal busy"
        );
        for _ in 0..100 {
            if !socket(home).exists() {
                return Ok(());
            }
            sleep(Duration::from_millis(50)).await;
        }
        anyhow::bail!("portal still stopping")
    }
    Ok(())
}
pub(super) async fn background(home: &Path, path: &Path, team: bool, port: u16) -> Result<String> {
    if let Ok(url) = control(home, super::PortalCommand::Link.as_ref()).await {
        return Ok(url);
    }
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.args(["portal", "--foreground", "--port", &port.to_string()]);
    if path.exists() {
        cmd.arg("-c").arg(path);
    }
    cmd.arg("process").arg(if team { "serve" } else { "start" });
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;
    for _ in 0..150 {
        if let Ok(link) = control(home, super::PortalCommand::Link.as_ref()).await {
            return Ok(link);
        }
        ensure!(
            child.try_wait()?.is_none(),
            "portal exited, retry with --foreground"
        );
        sleep(Duration::from_millis(50)).await;
    }
    anyhow::bail!("portal did not become ready")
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
pub(super) async fn foreground(
    home: PathBuf,
    path: PathBuf,
    cfg: Value,
    team: bool,
    port: u16,
) -> Result<()> {
    let _lock = lock(&home)?;
    let host = cfg["host"]
        .as_str()
        .unwrap_or("127.0.0.1")
        .parse::<std::net::IpAddr>()?;
    ensure!(
        team || host.is_loopback()
            && cfg.get("trusted_proxy").is_none()
            && cfg.get("public_url").is_none(),
        "personal portal requires loopback"
    );
    let listener = TcpListener::bind((host, port)).await?;
    let origin = origin(&cfg, listener.local_addr()?)?;
    let p = Portal::new(home.clone(), path, cfg, team, origin).await?;
    let tls = tls::acceptor(&p)?;
    ensure!(
        host.is_loopback() || tls.is_some() || p.cfg["trusted_proxy"].is_string(),
        "TLS required"
    );
    operations::recover(&p).await?;
    crate::portal::engine::managed::resume(&p).await?;
    let mut routes = server::router(p.clone());
    let browser = if team {
        None
    } else {
        use sha2::{Digest, Sha256};
        let scope = Sha256::digest(p.path.as_os_str().as_encoded_bytes());
        let file = home.join(format!(
            "browser-{scope:x}-{}.json",
            listener.local_addr()?.port()
        ));
        let access = std::sync::Arc::new(std::sync::Mutex::new(
            crate::browser::BrowserAccess::new(file, p.origin.clone(), p.token.clone()),
        ));
        routes = routes.merge(crate::browser::routes(access.clone()));
        Some(access)
    };
    let file = socket(&home);
    if file.try_exists()? {
        fs::remove_file(&file)?
    }
    let unix = UnixListener::bind(&file)?;
    let url = format!("{}/", p.origin);
    let link = if team {
        url.clone()
    } else {
        format!("{url}#token={}", p.token)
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
        && p.cfg["users"].as_array().is_none_or(|v| v.is_empty())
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
    let mut serve = Box::pin(tls::serve(listener, p.clone(), routes, tls));
    let result = loop {
        tokio::select! {
            result = &mut serve => break result,
            _ = tokio::signal::ctrl_c() => break Ok(()),
            incoming = unix.accept() => {
                let (mut io, _) = incoming?;
                let mut command = String::new();
                let mut bounded = (&mut io).take(8192);
                let read = bounded.read_to_string(&mut command);
                if !matches!(timeout(Duration::from_secs(1), read).await, Ok(Ok(_))) {
                    continue;
                }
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
                            p.shutdown.notify_one();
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
