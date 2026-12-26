use super::request::subscription::Subscription;
use super::{
    request::workspace::Input,
    workspaces::{dispatch, read},
};
use crate::kernel::router::App;
use anyhow::Result;
use axum::{
    extract::{
        Query, State,
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
    },
    response::Response,
};
use serde_json::{Value, json};
use tokio::{
    sync::{broadcast, mpsc},
    task::JoinSet,
    time::{Duration, sleep, timeout},
};
use uuid::Uuid;
use workspaces::Diagnostic;
use workspaces::Operation as Op;
use workspaces::SocketEvent;

pub(crate) async fn upgrade(
    State(app): State<App>,
    Query(subscription): Query<Subscription>,
    ws: WebSocketUpgrade,
) -> Response {
    ws.max_frame_size(16384)
        .max_message_size(16384)
        .on_upgrade(move |socket| async move {
            let _ = connection(socket, app, subscription.resume).await;
        })
}

async fn send(socket: &mut WebSocket, value: Value) -> Result<()> {
    timeout(
        Duration::from_secs(5),
        socket.send(Message::Text(value.to_string().into())),
    )
    .await??;
    Ok(())
}

fn response(kind: SocketEvent, id: &str, result: Result<Value>) -> Value {
    match result {
        Ok(data) => json!({"type":kind,"id":id,"data":data}),
        Err(error) => json!({"type":kind,"id":id,"error":Diagnostic::from_error(&error)}),
    }
}

// A watch ends on replacement, explicit unsubscribe or socket close. Only the
// latest snapshot is relevant, so unchanged tails never cross the wire.
async fn watch(app: App, input: Input, id: String, out: mpsc::Sender<Value>) {
    let logs = input.action == Op::Logs;
    // Subscribe before reading so a save during a probe also triggers a refresh.
    let mut bindings = app.live.watch_bindings();
    let mut last = None;
    let mut first = true;
    loop {
        // A reconnect can start while the peer key is invalid. Keep the log
        // watch alive and revalidate each request until access returns.
        let result = if first || logs {
            dispatch(app.clone(), input.clone(), None).await
        } else {
            read(&app, input.clone()).await
        };
        if first && !logs && result.is_err() {
            let _ = out.send(response(SocketEvent::Result, &id, result)).await;
            break;
        }
        let update = response(
            if logs {
                SocketEvent::Logs
            } else {
                SocketEvent::Status
            },
            &id,
            result,
        );
        if last.as_ref() != Some(&update) {
            let mut frame = update.clone();
            if first {
                frame["type"] = json!(SocketEvent::Result);
            }
            if out.send(frame).await.is_err() {
                break;
            }
            last = Some(update);
        }
        first = false;
        let interval = Duration::from_secs(if logs {
            1
        } else if app.live.is_busy() {
            2
        } else {
            6
        });
        tokio::select! {
            _ = sleep(interval) => {}
            _ = bindings.changed() => {}
        }
    }
}

async fn connection(mut socket: WebSocket, app: App, resume: Option<String>) -> Result<()> {
    // The bearer stays in the first frame, never in a URL or access log.
    let auth = timeout(Duration::from_secs(5), socket.recv()).await?;
    if !matches!(auth,Some(Ok(Message::Text(ref key))) if Some(key.as_str())==app.auth.strip_prefix("Bearer "))
    {
        socket
            .send(Message::Close(Some(CloseFrame {
                code: 1008,
                reason: "Unauthorized".into(),
            })))
            .await?;
        return Ok(());
    }
    let (ready, mut events) = app.live.subscribe(resume.as_deref());
    send(&mut socket, ready).await?;
    let (out, mut replies) = mpsc::channel(16);
    let mut jobs = JoinSet::new();
    let mut status = None;
    let mut logs = None;
    loop {
        tokio::select! {
            frame=socket.recv()=>{
                let Some(frame)=frame else {break};
                let text=match frame? {
                    Message::Text(text)=>text,
                    Message::Close(_)=>break,
                    _=>continue,
                };
                let Ok(mut body) = serde_json::from_str::<Value>(&text) else {
                    send(&mut socket, response(SocketEvent::Result, "", Err(Diagnostic::invalid_request().into()))).await?;
                    continue;
                };
                let Some(id) = body["id"].as_str().map(str::to_owned) else {
                    send(&mut socket,response(SocketEvent::Result,"",Err(Diagnostic::missing_id().into()))).await?;
                    continue;
                };
                if id.is_empty() || id.len()>128 {
                    send(&mut socket,response(SocketEvent::Result,"",Err(Diagnostic::invalid_id().into()))).await?;
                    continue;
                }
                body.as_object_mut().unwrap().remove("id");
                let result=match body["action"].as_str().and_then(|s|s.parse::<Op>().ok()) {
                    Some(Op::Activity)=>match body["operation"].as_str() {
                        Some(key) if Uuid::try_parse(key).is_ok() => Ok(app.live.activity_events(key)),
                        _ => Err(Diagnostic::invalid_request().into()),
                    },
                    Some(Op::Cancel)=>app.live.cancel(Some(body["operation"].as_str().unwrap_or(""))).map(|_|json!({})),
                    Some(Op::Unwatch)=>{
                        if let Some(job)=logs.take(){tokio::task::AbortHandle::abort(&job);}
                        Ok(json!({}))
                    }
                    _ if jobs.len()>=12=>Err(Diagnostic::too_many_requests().into()),
                    _=>match serde_json::from_value::<Input<String>>(body)
                        .map_err(|_| Diagnostic::invalid_request())
                        .and_then(Input::parse) {
                        Err(diagnostic)=>Err(diagnostic.into()),
                        Ok(input)=>{
                            let tx=out.clone();
                            let state=app.clone();
                            if input.action==Op::Status || (input.action==Op::Logs && input.log_offset==0){
                                let slot=if input.action==Op::Status {&mut status} else {&mut logs};
                                if let Some(job)=slot.replace(jobs.spawn(watch(state,input,id,tx))){job.abort();}
                            }else{
                                jobs.spawn(async move{
                                    let result=dispatch(state,input,Some(&id)).await;
                                    let _=tx.send(response(SocketEvent::Result,&id,result)).await;
                                });
                            }
                            continue;
                        }
                    }
                };
                send(&mut socket,response(SocketEvent::Result,&id,result)).await?;
            }
            Some(reply)=replies.recv()=>send(&mut socket,reply).await?,
            event=events.recv()=>match event {
                Ok(event)=>send(&mut socket,event).await?,
                Err(broadcast::error::RecvError::Lagged(_))=>{
                    let (ready,rx)=app.live.subscribe(resume.as_deref());
                    events=rx;
                    send(&mut socket,ready).await?;
                }
                Err(_)=>break,
            },
            Some(_) = jobs.join_next(), if !jobs.is_empty()=>{}
        }
    }
    Ok(())
}
