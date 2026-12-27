use super::super::Portal;

use anyhow::{Context, Result};
use axum::Router;
use hyper::server::conn::http1;
use hyper_util::{
    rt::{TokioIo, TokioTimer},
    service::TowerToHyperService,
};
use std::{sync::Arc, time::Duration};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
    },
};

pub fn acceptor(p: &Portal) -> Result<Option<TlsAcceptor>> {
    let Some(tls) = p.configuration.cfg.get("tls") else {
        return Ok(None);
    };
    let base = p
        .configuration
        .path
        .parent()
        .context("invalid config location")?;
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
pub(super) async fn respond(
    io: impl AsyncRead + AsyncWrite + Unpin + Send + 'static,
    routes: Router,
) {
    let _ = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(Duration::from_secs(10))
        .serve_connection(TokioIo::new(io), TowerToHyperService::new(routes))
        .with_upgrades()
        .await;
}
