use anyhow::{Result, ensure};
use reqwest::{Client, Response, Url, redirect::Policy};
use serde_json::Value;
use std::time::Duration;

pub(in crate::portal::engine) const MAX: usize = 4 * 1024 * 1024;

/// A registered origin must not be able to redirect a bearer credential.
pub(in crate::portal::engine) fn endpoint(base: &str, path: &str) -> Result<Url> {
    let url = super::super::super::registry::endpoint(base)?;
    Ok(url.join(path)?)
}

pub(in crate::portal::engine) fn client() -> Result<Client> {
    Ok(Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(10))
        .build()?)
}

pub(in crate::portal::engine) async fn body(mut response: Response) -> Result<Value> {
    ensure!(response.status().is_success(), "server request rejected");
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(body.len() + chunk.len() <= MAX, "response too large");
        body.extend_from_slice(&chunk);
    }
    Ok(serde_json::from_slice(&body)?)
}
