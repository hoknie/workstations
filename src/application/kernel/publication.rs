use super::router::{App, snapshot_router};
use crate::cases::servers;
use anyhow::{Context, Result, ensure};
use axum::Router;
use hyper::server::conn::http1;
use hyper_util::{
    rt::{TokioIo, TokioTimer},
    service::TowerToHyperService,
};
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpListener,
    task::JoinSet,
    time::timeout,
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
    },
};
use workspaces::Diagnostic;

async fn respond(io: impl AsyncRead + AsyncWrite + Unpin, routes: Router) {
    let _ = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(Duration::from_secs(5))
        .keep_alive(false)
        .serve_connection(TokioIo::new(io), TowerToHyperService::new(routes))
        .await;
}

async fn serve(listener: TcpListener, tls: Option<TlsAcceptor>, routes: Router) {
    let mut clients = JoinSet::new();
    loop {
        tokio::select! {
            client = listener.accept(), if clients.len() < 64 => {
                let Ok((stream,_)) = client else {break};
                let tls = tls.clone();
                let routes = routes.clone();
                clients.spawn(async move {
                    if let Some(tls) = tls {
                        if let Ok(Ok(stream)) = timeout(Duration::from_secs(5),tls.accept(stream)).await {
                            respond(stream,routes).await;
                        }
                    } else {
                        respond(stream,routes).await;
                    }
                });
            }
            _ = clients.join_next(), if !clients.is_empty() => {}
        }
    }
}

// The CLI can update the same settings while the dashboard is running.
pub(crate) async fn reconcile(app: &App) -> Result<()> {
    let mut task = app.publication.lock().await;
    let station = app.station.lock().await.clone();
    let Some(server) = config::Server::parse(&station.config)? else {
        return Ok(());
    };
    if station.preview || !servers::is_enabled(&station)? {
        if let Some(handle) = task.take() {
            handle.abort();
            let _ = handle.await;
        }
        return Ok(());
    }
    if task.as_ref().is_some_and(|handle| !handle.is_finished()) {
        return Ok(());
    }
    let tls = if server.tls {
        let files = &station.config["server"]["tls"];
        let cert = station.paths.root.join(workspaces::text(&files["cert"]));
        let key = station.paths.root.join(workspaces::text(&files["key"]));
        let config = tokio::task::spawn_blocking(move || -> Result<_> {
            let chain =
                CertificateDer::pem_file_iter(cert)?.collect::<std::result::Result<Vec<_>, _>>()?;
            let key = PrivateKeyDer::from_pem_file(key)?;
            Ok(ServerConfig::builder()
                .with_no_client_auth()
                .with_single_cert(chain, key)?)
        })
        .await?
        .context(Diagnostic::tls_invalid())?;
        Some(TlsAcceptor::from(Arc::new(config)))
    } else {
        None
    };
    let listener = TcpListener::bind((server.host, server.port))
        .await
        .map_err(|e| {
            Diagnostic::snapshot_bind(format!("{}:{}", server.host, server.port))
                .caused_by(&e.into())
        })?;
    ensure!(
        tls.is_some() || listener.local_addr()?.ip().is_loopback(),
        Diagnostic::tls_required()
    );
    let remote = App {
        reconcile: app.reconcile,
        host: server.authority,
        auth: String::new(),
        publication: Default::default(),
        live: app.live.clone(),
        station: app.station.clone(),
    };
    *task = Some(tokio::spawn(serve(listener, tls, snapshot_router(remote))));
    Ok(())
}
