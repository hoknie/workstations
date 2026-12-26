use super::Portal;
use anyhow::{Context, Result, ensure};
use axum::{Extension, Router};
use hyper::server::conn::http1;
use hyper_util::{
    rt::{TokioIo, TokioTimer},
    service::TowerToHyperService,
};
use std::{net::IpAddr, sync::Arc, time::Duration};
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

pub fn acceptor(p: &Portal) -> Result<Option<TlsAcceptor>> {
    let Some(tls) = p.cfg.get("tls") else {
        return Ok(None);
    };
    let base = p.path.parent().context("invalid config location")?;
    let chain =
        CertificateDer::pem_file_iter(base.join(tls["cert"].as_str().context("missing cert")?))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
    let key = PrivateKeyDer::from_pem_file(base.join(tls["key"].as_str().context("missing key")?))?;
    Ok(Some(TlsAcceptor::from(Arc::new(
        ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(chain, key)?,
    ))))
}
async fn respond(io: impl AsyncRead + AsyncWrite + Unpin + Send + 'static, routes: Router) {
    let _ = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(Duration::from_secs(10))
        .serve_connection(TokioIo::new(io), TowerToHyperService::new(routes))
        .with_upgrades()
        .await;
}
pub async fn serve(
    listener: TcpListener,
    p: Portal,
    routes: Router,
    tls: Option<TlsAcceptor>,
) -> Result<()> {
    let mut clients = JoinSet::new();
    let proxy = p.cfg["trusted_proxy"]
        .as_str()
        .map(str::parse::<IpAddr>)
        .transpose()?;
    ensure!(
        listener.local_addr()?.ip().is_loopback() || tls.is_some() || proxy.is_some(),
        "network access requires TLS or a trusted reverse proxy"
    );
    loop {
        tokio::select! {
        _=p.shutdown.notified()=>break,
        client=listener.accept(),if clients.len()<512=>{
        let(stream,addr)=client?;
        if proxy.is_some_and(|trusted|trusted!=addr.ip()){continue}
        let tls=tls.clone();let routes=routes.clone().layer(Extension(addr.ip()));
        clients.spawn(async move{
        if let Some(tls)=tls{
        if let Ok(Ok(stream))=timeout(Duration::from_secs(6),tls.accept(stream)).await{respond(stream,routes).await;}
        }else{respond(stream,routes).await;}
        });
        }
        _=clients.join_next(),if !clients.is_empty()=>{}
        }
    }
    Ok(())
}
