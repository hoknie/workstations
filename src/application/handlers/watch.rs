use super::{
    App,
    request::workspace::Input,
    socket::response,
    workspaces::{dispatch, read},
};
use serde_json::{Value, json};
use tokio::{
    sync::mpsc,
    time::{Duration, sleep},
};
use workspaces::{Operation as Op, SocketEvent};
impl App {
    pub(super) async fn watch(self, input: Input, id: String, out: mpsc::Sender<Value>) {
        let logs = input.action == Op::Logs;
        // Subscribe before reading so a save during a probe also triggers a refresh.
        let mut bindings = self.live.watch_bindings();
        let mut last = None;
        let mut first = true;
        loop {
            // A reconnect can start while the peer key is invalid. Keep the log
            // watch alive and revalidate each request until access returns.
            let result = if first || logs {
                dispatch(self.clone(), input.clone(), None).await
            } else {
                read(&self, input.clone()).await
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
            } else if self.live.is_busy() {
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
}
