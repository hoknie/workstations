use super::{client, local};
use anyhow::{Context, Result, ensure};
use futures_util::{SinkExt, StreamExt};
use infrastructure::portal::{private_dir, private_write};
use infrastructure::progress;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use std::{os::unix::fs::PermissionsExt, path::Path, time::Duration};
use tokio::time::{sleep, timeout};
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
use workspaces::Operation as Op;
use workspaces::text;

async fn credential(url: &str, path: &Path, ticket: Option<&str>) -> Result<String> {
    let file = path.join(format!("portal-{:x}.json", Sha256::digest(url.as_bytes())));
    let record = if let Some(ticket) = ticket {
        let record = register(url, ticket).await?;
        private_write(&file, &serde_json::to_vec(&record)?)?;
        record
    } else {
        let metadata = std::fs::symlink_metadata(&file)
            .context("no registration for this workspace and organization")?;
        ensure!(
            metadata.is_file() && metadata.permissions().mode() & 0o077 == 0,
            "invalid device file permissions"
        );
        serde_json::from_slice(&std::fs::read(file)?)?
    };
    Ok(record["credential"]
        .as_str()
        .context("missing device credential")?
        .into())
}

pub(super) async fn register(url: &str, ticket: &str) -> Result<Value> {
    let reply = client::client()?
        .post(client::endpoint(url, "/api/portal/join")?)
        .bearer_auth(ticket)
        .json(&json!({}))
        .send()
        .await?;
    ensure!(
        !matches!(reply.status().as_u16(), 401 | 403),
        crate::portal::PortalError::InvalidJoinToken
    );
    let record = client::body(reply).await?;
    ensure!(
        record["protocol"] == 2 && record["credential"].is_string(),
        "unsupported portal"
    );
    Ok(record)
}

/// A joined workspace always uses the local file supplied by the operator.
/// No server frame can select a path or provide shell source.
pub(crate) async fn join(url: &str, path: &Path, token: Option<&str>) -> Result<()> {
    let base = client::endpoint(url, "/")?;
    let path = path.canonicalize()?;
    let entry = json!({"path":path});
    let station = local::load(&entry)?;
    ensure!(!station.preview, "cannot register preview");
    let dir = station.paths.state.join("portal-agent");
    private_dir(&dir)?;
    let ticket = token
        .map(|s| {
            if s.starts_with("env:") || s.starts_with("file:") {
                super::super::Portal::external(s)
            } else {
                Ok(s.to_owned())
            }
        })
        .transpose()?;
    let key = credential(base.as_str(), &dir, ticket.as_deref()).await?;
    drop(ticket);
    run(base, entry, key, None).await
}

pub(super) async fn run(
    base: url::Url,
    entry: Value,
    key: String,
    online: Option<Arc<AtomicBool>>,
) -> Result<()> {
    let mut delay = 1;
    let mut endpoint = base.join("/ws/portal/agent")?;
    endpoint
        .set_scheme(if base.scheme() == "https" {
            "wss"
        } else {
            "ws"
        })
        .map_err(|_| anyhow::anyhow!("invalid server"))?;
    loop {
        let mut request = endpoint.as_str().into_client_request()?;
        request
            .headers_mut()
            .insert("authorization", format!("Bearer {key}").parse()?);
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
                    println!("Connected to {base}");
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

async fn exchange<S>(mut socket: tokio_tungstenite::WebSocketStream<S>, entry: &Value) -> Result<()>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let mut results = tokio::task::JoinSet::<Value>::new();
    let mut active = HashMap::<String, Arc<AtomicBool>>::new();
    loop {
        let message = tokio::select! {
            frame=timeout(Duration::from_secs(35),socket.next())=>{
                let message=frame?.context("disconnected")??;
                match message{
                    Message::Close(_)=>return Ok(()),
                    Message::Ping(data)=>Message::Pong(data),
                    Message::Text(text)=>{
                        ensure!(text.len()<=client::MAX,"request limit");
                        let packet:Value=serde_json::from_str(&text)?;
                        ensure!(packet["protocol"]==2,"unsupported protocol");
                        if let Some(id)=packet["cancel"].as_str(){
                            if let Some(flag)=active.get(id) {flag.store(true,Ordering::Release);}
                            continue;
                        }
                        let id=packet["request"].as_str().context("missing request id")?;
                        ensure!(results.len()<32 && !active.contains_key(id),"request limit");
                        let stop=Arc::new(AtomicBool::new(false));
                        active.insert(id.to_string(),stop.clone());
                        let entry=entry.clone();
                        results.spawn_blocking(move||progress::with(stop,|_,_,_|{},||reply(entry,packet)));
                        continue;
                    }
                    _=>continue,
                }
            }
            Some(done)=results.join_next(),if !results.is_empty()=>{
                let result=done?;
                active.remove(text(&result["request"]));
                Message::Text(result.to_string().into())
            }
        };
        timeout(Duration::from_secs(10), socket.send(message)).await??;
    }
}

fn reply(entry: Value, packet: Value) -> Value {
    let q = &packet["command"];
    let result = match text(&q["action"]).parse() {
        Ok(read @ (Op::Describe | Op::Status)) => local::read(&entry, read),
        _ => local::perform(&entry, q),
    };
    match result {
        Ok(data) => json!({"request":packet["request"],"ok":true,"data":data}),
        Err(_) => json!({"request":packet["request"],"ok":false}),
    }
}
