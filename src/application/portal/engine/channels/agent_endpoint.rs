use super::agent::exchange;
use anyhow::Result;
use serde_json::Value;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::time::{sleep, timeout};
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, http::HeaderValue};
use url::Url;
pub(super) struct AgentEndpoint {
    base: Url,
    socket: Url,
    authorization: HeaderValue,
}
impl AgentEndpoint {
    pub(super) fn new(base: Url, key: String) -> Result<Self> {
        let mut endpoint = base.join("/ws/portal/agent")?;
        endpoint
            .set_scheme(if base.scheme() == "https" {
                "wss"
            } else {
                "ws"
            })
            .map_err(|_| anyhow::anyhow!("invalid server"))?;

        let mut authorization = HeaderValue::try_from(format!("Bearer {key}"))?;
        authorization.set_sensitive(true);
        Ok(Self {
            base,
            socket: endpoint,
            authorization,
        })
    }
    pub(super) async fn run(self, entry: Value, online: Option<Arc<AtomicBool>>) -> Result<()> {
        let mut delay = 1;
        loop {
            let mut request = self.socket.as_str().into_client_request()?;
            request
                .headers_mut()
                .insert("authorization", self.authorization.clone());
            match timeout(
                Duration::from_secs(10),
                tokio_tungstenite::connect_async(request),
            )
            .await
            {
                Ok(Ok((socket, _))) => {
                    delay = 1;
                    if let Some(state) = &online {
                        state.store(true, Ordering::Release);
                    } else {
                        println!("Connected to {}", self.base);
                    }
                    let _ = exchange(socket, &entry).await;
                    if let Some(state) = &online {
                        state.store(false, Ordering::Release);
                    }
                }
                Ok(Err(tokio_tungstenite::tungstenite::Error::Http(response)))
                    if matches!(response.status().as_u16(), 401 | 403) =>
                {
                    anyhow::bail!("registration rejected")
                }
                _ => {}
            }
            if online.is_none() {
                eprintln!("Portal disconnected, retrying in {delay}s");
            }
            sleep(Duration::from_secs(delay)).await;
            delay = (delay * 2).min(60);
        }
    }
}
