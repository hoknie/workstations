use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    path::PathBuf,
    process::Command,
    time::Duration,
};
use tungstenite::Message;

use super::connection::{connect, receive, reserve_port};
use super::fixture::Project;
#[test]
fn snapshot_server_controls_share_private_state_with_cli() {
    let p = Project(PathBuf::from("/tmp").join(format!("ws-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&p.0).unwrap();
    let yaml = p.0.join("workspace.yaml");
    let fixture = "version: 1\nserver: {enabled: false}\nscopes:\n  default: local\n  registry:\n    local: {type: local, instance: test}\nservices:\n  api: {control: {command: demo}}\n";
    fs::write(&yaml, fixture).unwrap();
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ws"))
            .current_dir(&p.0)
            .env("HOME", &p.0)
            .env_remove("WS_PEER_KEY")
            .args(args)
            .output()
            .unwrap()
    };
    let launch = || {
        let out = cli(&["ui", "start", "--port", "0"]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let url = String::from_utf8(out.stdout).unwrap();
        let (host, key) = url
            .trim()
            .split_once("http://")
            .unwrap()
            .1
            .split_once("/#")
            .unwrap();
        (host.to_owned(), key.to_owned())
    };
    let get = |host: &str, key: &str, origin: &str| {
        let mut conn = TcpStream::connect(host).unwrap();
        conn.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(conn, "GET /api/v1/snapshot HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {key}\r\n{origin}Connection: close\r\n\r\n").unwrap();
        let mut response = String::new();
        conn.read_to_string(&mut response).unwrap();
        assert!(!response.contains(key));
        response.split_whitespace().nth(1).unwrap().to_owned()
    };
    assert!(!cli(&["--example", "server", "enable"]).status.success());
    let (host, key) = launch();
    let mut socket = connect(&host, &key);
    receive(&mut socket, |v| v["type"] == "ready");
    for (task, allowed) in [
        ("generate", true),
        ("generate", false),
        ("update", false),
        ("revoke", false),
    ] {
        let mut req = json!({"id":"named","action":"admin","task":task,"token_name":"test"});
        if task != "revoke" {
            req["grants"] = json!({});
        }
        socket.send(Message::text(req.to_string())).unwrap();
        let reply = receive(&mut socket, |v| v["id"] == "named");
        assert_eq!(reply["data"]["token"].is_string(), allowed);
        if !allowed {
            assert_eq!(reply["error"]["code"], "access_denied");
        }
    }
    assert!(cli(&["server", "token", "revoke", "test"]).status.success());
    let mut admin = |task: &str| {
        socket
            .send(Message::text(
                json!({"id":"cmd", "action":"admin","task":task}).to_string(),
            ))
            .unwrap();
        receive(&mut socket, |v| v["id"] == "cmd")
    };
    assert_eq!(admin("bad")["error"]["code"], "unknown_server_action");
    let first = admin("generate")["data"]["token"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(first.len(), 64);
    assert_eq!(get(&host, &first, ""), "403");
    assert_eq!(admin("enable")["data"]["enabled"], true);
    assert_eq!(get(&host, &key, ""), "403");
    assert_eq!(get(&host, &first, "Origin: http://example.test\r\n"), "403");
    assert_eq!(get(&host, &first, ""), "200");
    let status = cli(&["server", "status", "--json"]);
    assert!(status.status.success());
    let data: Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(data["has_token"], true);
    assert!(data.get("token").is_none());
    let next = cli(&["server", "token", "generate"]);
    assert!(next.status.success());
    let next = String::from_utf8(next.stdout).unwrap();
    let next = next.trim();
    assert_ne!(first, next);
    assert_eq!(get(&host, &first, ""), "403");
    assert_eq!(get(&host, next, ""), "200");
    assert!(admin("status")["data"].get("token").is_none());
    assert_eq!(admin("reset")["data"]["enabled"], false);
    assert_eq!(get(&host, next, ""), "403");
    drop(socket);
    p.run(&["stop"]);
    fs::write(&yaml, fixture.replace("enabled: false", "enabled: true")).unwrap();
    let (host, _) = launch();
    assert_eq!(get(&host, next, ""), "200");
    assert!(cli(&["server", "token", "revoke"]).status.success());
    assert_eq!(get(&host, next, ""), "403");
    fs::write(&yaml, fixture.replace("enabled: false", "enabled: 'false'")).unwrap();
    assert!(!cli(&["config", "check"]).status.success());
}

#[test]
fn separate_snapshot_port_exposes_only_authenticated_public_addresses() {
    let p = Project(PathBuf::from("/tmp").join(format!("ws-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&p.0).unwrap();
    let reserve = reserve_port();
    let addr = reserve.local_addr().unwrap();
    let port = addr.port();
    fs::write(
        p.0.join("workspace.yaml"),
        format!(
            r#"
version: 1
server:
  enabled: false
  host: 127.0.0.1
  port: {port}
scopes:
  default: local
  registry:
    local: {{type: local}}
services:
  db:
    control: {{command: demo}}
    endpoints:
      pg: {{url: '127.0.0.1:5432', public_url: 'db.internal:5432'}}
"#
        ),
    )
    .unwrap();
    let out = p
        .ws()
        .env_remove("WS_PEER_KEY")
        .args(["start", "--port", "0"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let url = String::from_utf8(out.stdout).unwrap();
    let (host, key) = url
        .trim()
        .split_once("http://")
        .unwrap()
        .1
        .split_once("/#")
        .unwrap();
    drop(reserve);
    assert!(TcpStream::connect(addr).is_err());
    let mut socket = connect(host, key);
    receive(&mut socket, |v| v["type"] == "ready");
    let mut admin = |task: &str| {
        socket
            .send(Message::text(
                json!({"id":"cmd","action":"admin","task":task}).to_string(),
            ))
            .unwrap();
        receive(&mut socket, |v| v["id"] == "cmd")["data"].clone()
    };
    let token = admin("generate")["token"].as_str().unwrap().to_string();
    let status = admin("enable");
    assert_eq!(status["url"], format!("http://{addr}/api/v1/snapshot"));
    assert!(status["listen_error"].is_null());
    let get = |path: &str, host: &str, auth: &str| {
        let mut conn = TcpStream::connect(addr).unwrap();
        conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(conn, "GET {path} HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {auth}\r\nConnection: close\r\n\r\n").unwrap();
        let mut response = String::new();
        conn.read_to_string(&mut response).unwrap();
        response
    };
    let authority = addr.to_string();
    let path = "/api/v1/snapshot";
    for forbidden in ["/", "/ws", "/api", "/app.js", "/session"] {
        assert!(get(forbidden, &authority, &token).starts_with("HTTP/1.1 404"));
    }
    assert!(get(path, host, &token).starts_with("HTTP/1.1 403"));
    assert!(get(path, &authority, key).starts_with("HTTP/1.1 403"));
    let snapshot = get(path, &authority, &token);
    assert!(snapshot.starts_with("HTTP/1.1 200"));
    assert!(snapshot.contains("db.internal:5432"));
    assert!(!snapshot.contains("127.0.0.1:5432"));
    admin("disable");
    assert!(TcpStream::connect(addr).is_err());
    admin("enable");
    let restarted = p
        .ws()
        .env_remove("WS_PEER_KEY")
        .args(["restart", "--port", "0"])
        .output()
        .unwrap();
    assert!(restarted.status.success());
    assert!(get(path, &authority, &token).starts_with("HTTP/1.1 200"));
}
