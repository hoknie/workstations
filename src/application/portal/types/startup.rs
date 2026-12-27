use std::path::PathBuf;
pub(crate) struct PortalStartup {
    pub home: PathBuf,
    pub path: PathBuf,
    pub cfg: serde_json::Value,
    pub team: bool,
}

use anyhow::{Result, ensure};
use tokio::net::TcpListener;
impl PortalStartup {
    pub(in crate::portal) async fn bind(&self, port: u16) -> Result<TcpListener> {
        let cfg = &self.cfg;
        let host = cfg["host"]
            .as_str()
            .unwrap_or("127.0.0.1")
            .parse::<std::net::IpAddr>()?;
        ensure!(
            self.team
                || host.is_loopback()
                    && cfg.get("trusted_proxy").is_none()
                    && cfg.get("public_url").is_none(),
            "personal portal requires loopback"
        );
        Ok(TcpListener::bind((host, port)).await?)
    }
}
