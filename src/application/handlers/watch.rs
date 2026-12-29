use super::{
    App,
    request::workspace::Input,
    socket::response,
    workspaces::{dispatch, watch_status},
};
use serde_json::{Value, json};
use tokio::{
    sync::mpsc,
    time::{Duration, sleep},
};
use workspaces::{Operation as Op, SocketEvent};
impl App {
    pub(super) async fn watch(self, mut input: Input, id: String, out: mpsc::Sender<Value>) {
        let logs = input.action == Op::Logs;
        // Subscribe before reading so a save during a probe also triggers a refresh.
        let mut bindings = self.live.watch_bindings();
        let mut last = None;
        let (health, mut updates) = mpsc::channel(8);
        let mut first = true;
        loop {
            // A reconnect can start while the peer key is invalid. Keep the log
            // watch alive and revalidate each request until access returns.
            let result = if first || logs {
                dispatch(self.clone(), input.clone(), None).await
            } else {
                let app = self.clone();
                let request = input.clone();
                let health = health.clone();
                let (send, mut frames) = mpsc::channel(4);
                tokio::spawn(async move {
                    let partial = send.clone();
                    let result = watch_status(&app, request, move |data| {
                        let _ = partial.blocking_send(Ok(data));
                    })
                    .await;
                    let _ = send.send(result).await;
                });
                let Some(result) = frames.recv().await else {
                    break;
                };
                // A slow probe must not keep the next status timer from starting.
                tokio::spawn(async move {
                    while let Some(Ok(data)) = frames.recv().await {
                        if health.send(data).await.is_err() {
                            break;
                        }
                    }
                });
                result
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
            if input.action == Op::Layout {
                input.action = Op::Status;
                first = false;
                continue;
            }
            first = false;
            let interval = Duration::from_secs(if logs {
                1
            } else if self.live.is_busy() {
                2
            } else {
                6
            });
            let deadline = sleep(interval);
            tokio::pin!(deadline);
            loop {
                tokio::select! {
                    _ = &mut deadline => break,
                    _ = bindings.changed() => break,
                    Some(update) = updates.recv() => {
                        if let Some(frame) = &mut last
                            && Self::merge_health(&mut frame["data"],&update)
                            && out.send(frame.clone()).await.is_err()
                        {
                            return;
                        }
                    }
                }
            }
        }
    }

    fn merge_health(current: &mut Value, update: &Value) -> bool {
        if current["profile"] != update["profile"] {
            return false;
        }
        let Some(rows) = current["services"].as_array_mut() else {
            return false;
        };
        let mut changed = false;
        for row in rows {
            if row["health_pending"] != true {
                continue;
            }
            if let Some(fresh) = workspaces::items(&update["services"]).find(|r| {
                r["name"] == row["name"]
                    && r["health_id"].is_string()
                    && r["health_id"] == row["health_id"]
                    && r["health_pending"] != true
                    && r["state"] == row["state"]
            }) {
                row["health"] = fresh["health"].clone();
                row.as_object_mut().unwrap().remove("health_pending");
                changed = true;
            }
        }
        changed
    }
}
