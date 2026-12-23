use serde_json::Value;
use std::{net::TcpStream, time::Duration};
use tokio::net::TcpSocket;
use tungstenite::{Message, WebSocket, client::IntoClientRequest};

// A concurrent process launch can briefly keep a listener alive after drop.
// Reserve the port without ever accepting connections.
pub(super) fn reserve_port() -> TcpSocket {
    let socket = TcpSocket::new_v4().unwrap();
    socket.bind(([127, 0, 0, 1], 0).into()).unwrap();
    socket
}

pub(super) fn connect(host: &str, key: &str) -> WebSocket<TcpStream> {
    let mut request = format!("ws://{host}/ws").into_client_request().unwrap();
    request
        .headers_mut()
        .insert("Origin", format!("http://{host}").parse().unwrap());
    let stream = TcpStream::connect(host).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(6)))
        .unwrap();
    let mut socket = tungstenite::client(request, stream).unwrap().0;
    socket.send(Message::text(key)).unwrap();
    socket
}

pub(super) fn receive(ws: &mut WebSocket<TcpStream>, until: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..100 {
        let frame = ws.read().unwrap();
        let v: Value = serde_json::from_str(frame.to_text().unwrap()).unwrap();
        assert!(!v.to_string().contains("private-marker"));
        if until(&v) {
            return v;
        }
    }
    panic!("missing websocket event");
}
