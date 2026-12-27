use super::tls::respond;
use crate::portal::Portal;
use anyhow::{Result, ensure};
use axum::{Extension, Router};
use std::{net::IpAddr, time::Duration};
use tokio::{net::TcpListener, task::JoinSet, time::timeout};
use tokio_rustls::TlsAcceptor;
impl Portal {
    pub(in crate::portal) async fn serve_http(
        &self,
        listener: TcpListener,
        tls: Option<TlsAcceptor>,
        routes: Router,
    ) -> Result<()> {
        let mut clients = JoinSet::new();
        let proxy = self.configuration.cfg["trusted_proxy"]
            .as_str()
            .map(str::parse::<IpAddr>)
            .transpose()?;
        ensure!(
            listener.local_addr()?.ip().is_loopback() || tls.is_some() || proxy.is_some(),
            "network access requires TLS or a trusted reverse proxy"
        );
        loop {
            tokio::select! {
            _=self.lifecycle.shutdown.notified()=>break,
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
}
