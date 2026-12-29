use super::super::{cancellation::Cancellation, channel::Request};
use crate::portal::Portal;
use anyhow::{Context, Result, ensure};
use axum::extract::ws::{Message, WebSocket};
use infrastructure::portal::RecordKind;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{LazyLock, Mutex},
    time::Duration,
};
use tokio::{
    sync::{mpsc, oneshot},
    time::{Instant, timeout},
};
use uuid::Uuid;
use workspaces::Operation as Op;

type Channel = mpsc::Sender<Request>;
type Registry = HashMap<(PathBuf, String), Channel>;
static LINKS: LazyLock<Mutex<Registry>> = LazyLock::new(Default::default);

pub(in crate::portal::engine) fn disconnect(p: &Portal, id: &str) {
    LINKS
        .lock()
        .unwrap()
        .remove(&(p.configuration.home.clone(), id.to_string()));
}

async fn enabled(p: &Portal, id: &str) -> bool {
    matches!(p.db.get(RecordKind::Device, id).await, Ok(Some(_)))
        && matches!(p.db.get(RecordKind::Workspace,id).await,Ok(Some(value)) if value["reverse"]==true)
}

pub(in crate::portal::engine) async fn request(
    p: &Portal,
    id: &str,
    payload: Value,
) -> Result<Value> {
    ensure!(enabled(p, id).await, "registration revoked");
    let key = (p.configuration.home.clone(), id.to_owned());
    let link = LINKS
        .lock()
        .unwrap()
        .get(&key)
        .cloned()
        .context(portal_domain::OperationFailure::AgentUnavailable)?;
    let (result, reply) = oneshot::channel();
    let (seconds, failure) = match workspaces::text(&payload["action"]).parse() {
        Ok(
            Op::Describe
            | Op::Layout
            | Op::Status
            | Op::Placement
            | Op::Logs
            | Op::Runtime
            | Op::Variables,
        ) => (15, portal_domain::OperationFailure::AgentUnavailable),
        _ => (300, portal_domain::OperationFailure::OutcomeUnknown),
    };
    link.try_send(Request { payload, result })
        .map_err(|_| anyhow::anyhow!("server busy"))?;
    let envelope = timeout(Duration::from_secs(seconds), reply)
        .await
        .context(failure)?
        .context(failure)?;
    ensure!(envelope["ok"] == true, "agent operation failed");
    Ok(envelope["data"].clone())
}

pub(in crate::portal::engine) async fn serve(p: Portal, id: String, mut socket: WebSocket) {
    let key = (p.configuration.home.clone(), id.clone());
    let (tx, mut queue) = mpsc::channel::<Request>(32);
    let marker = tx.downgrade();
    LINKS.lock().unwrap().insert(key.clone(), tx);
    let mut pending = HashMap::<String, (oneshot::Sender<Value>, Option<Cancellation>)>::new();
    let (cancel, mut stops) = mpsc::channel::<String>(32);
    let mut tick = tokio::time::interval(Duration::from_secs(10));
    let mut last = Instant::now();
    loop {
        let send = tokio::select! {
            input=socket.recv()=>{
                let Some(Ok(frame))=input else{break};
                last=Instant::now();
                match frame{
                    Message::Close(_)=>break,
                    Message::Text(text)=>{
                        let Ok(msg)=serde_json::from_str::<Value>(&text)else{break};
                        if let Some(key)=msg["request"].as_str() && let Some((reply,_))=pending.remove(key){
                            let _=reply.send(msg);
                        }
                        continue;
                    }
                    _=>continue,
                }
            }
            request=queue.recv()=>{
                let Some(req)=request else{break};
                if req.result.is_closed() || pending.len()>=32 {continue;}
                if !enabled(&p,&id).await {break;}
                let request=Uuid::new_v4().to_string();
                let guard=req.payload["operation_id"].as_str().and_then(|id|{
                    let stop=cancel.clone();
                    let key=request.clone();
                    Cancellation::register(id,move||stop.try_send(key.clone()).is_ok())
                });
                let msg=json!({"request":request,"command":req.payload,"protocol":2});
                pending.insert(request,(req.result,guard));
                Message::Text(msg.to_string().into())
            }
            Some(request)=stops.recv()=>{
                if !pending.contains_key(&request){continue;}
                Message::Text(json!({"protocol":2,"cancel":request}).to_string().into())
            }
            _=tick.tick()=>{
                pending.retain(|_,(r,_)|!r.is_closed());
                if last.elapsed()>Duration::from_secs(30) || !enabled(&p,&id).await {break;}
                Message::Ping(Vec::new().into())
            }
        };
        if !matches!(
            timeout(Duration::from_secs(10), socket.send(send)).await,
            Ok(Ok(()))
        ) {
            break;
        }
    }
    let mut links = LINKS.lock().unwrap();
    if links.get(&key).is_some_and(|current| {
        marker
            .upgrade()
            .is_some_and(|ours| ours.same_channel(current))
    }) {
        links.remove(&key);
    }
}
