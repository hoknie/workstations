use super::super::{client, local};
use super::agent_endpoint::AgentEndpoint;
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
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use workspaces::Operation as Op;
use workspaces::text;

async fn credential(url: &str, path: &Path, ticket: Option<&str>) -> Result<String> {
    let file = path.join(format!("portal-{:x}.json", Sha256::digest(url.as_bytes())));
    let record = if let Some(ticket) = ticket {
        let record = register(url, ticket).await?;
        let data = serde_json::to_vec(&record)?;
        infrastructure::portal::blocking(move || private_write(&file, &data)).await?;
        record
    } else {
        let metadata = tokio::fs::symlink_metadata(&file)
            .await
            .context("no registration for this workspace and organization")?;
        ensure!(
            metadata.is_file() && metadata.permissions().mode() & 0o077 == 0,
            "invalid device file permissions"
        );
        serde_json::from_slice(&tokio::fs::read(file).await?)?
    };
    Ok(record["credential"]
        .as_str()
        .context("missing device credential")?
        .into())
}

pub(in crate::portal::engine) async fn register(url: &str, ticket: &str) -> Result<Value> {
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
    let path = tokio::fs::canonicalize(path).await?;
    let entry = json!({"path":path});
    let source = entry.clone();
    let station = infrastructure::portal::blocking(move || local::load(&source)).await?;
    ensure!(!station.preview, "cannot register preview");
    let dir = station.paths.state.join("portal-agent");
    private_dir(&dir)?;
    let ticket = token
        .map(|s| {
            if s.starts_with("env:") || s.starts_with("file:") {
                super::super::super::Portal::external(s)
            } else {
                Ok(s.to_owned())
            }
        })
        .transpose()?;
    let key = credential(base.as_str(), &dir, ticket.as_deref()).await?;
    drop(ticket);
    AgentEndpoint::new(base, key)?.run(entry, None).await
}

pub(super) async fn exchange<S>(
    mut socket: tokio_tungstenite::WebSocketStream<S>,
    entry: &Value,
) -> Result<()>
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
        Ok(Op::Status) => background_status(entry),
        Ok(read @ (Op::Describe | Op::Layout)) => local::read(&entry, read),
        _ => local::perform(&entry, q),
    };
    match result {
        Ok(data) => json!({"request":packet["request"],"ok":true,"data":data}),
        Err(_) => json!({"request":packet["request"],"ok":false}),
    }
}

// The reverse link accepts one reply per request. Reply once all host states
// are available and allow the health cache to finish independently.
fn background_status(entry: Value) -> Result<Value> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::Builder::new().spawn(progress::inherit(move || {
        let result = local::read_with_updates(
            &entry,
            Op::Status,
            Some(&|data| {
                if workspaces::items(&data["services"]).all(|s| s["host_pending"].is_null()) {
                    let _ = tx.try_send(Ok(data));
                }
            }),
        );
        let _ = tx.try_send(result);
    }))?;
    rx.recv()?
}
