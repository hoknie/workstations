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
fn local_sessions_are_opt_in_and_scoped_to_the_dashboard_origin() {
    let p = Project(PathBuf::from("/tmp").join(format!("ws-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&p.0).unwrap();
    let config = p.0.join("workspace.yaml");
    let configure = |require_key: bool| {
        fs::write(&config, format!(
        "version: 1\nui: {{port: 0, require_key: {require_key}}}\nscopes:\n  default: local\n  registry:\n    local: {{type: local}}\nservices:\n  api: {{control: {{command: demo}}}}\n"
    )).unwrap()
    };
    let session = |host: &str, origin: &str| {
        let mut conn = TcpStream::connect(host).unwrap();
        conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(conn, "POST /session HTTP/1.1\r\nHost: {host}\r\nOrigin: {origin}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        let mut response = String::new();
        conn.read_to_string(&mut response).unwrap();
        response
    };
    configure(false);
    let url = p.run(&["start"]);
    let origin = url
        .split_whitespace()
        .last()
        .unwrap()
        .strip_suffix('/')
        .unwrap();
    let host = origin.strip_prefix("http://").unwrap();
    assert!(session(host, "https://example.org").starts_with("HTTP/1.1 403"));
    let response = session(host, origin);
    assert!(response.starts_with("HTTP/1.1 200"));
    let key = response.split_once("\r\n\r\n").unwrap().1;
    assert_eq!(key.len(), 64);
    let mut denied = connect(host, "");
    assert!(matches!(denied.read().unwrap(), Message::Close(_)));
    receive(&mut connect(host, key), |v| v["type"] == "ready");
    configure(true);
    let secure = p.run(&["restart"]);
    let (origin, _) = secure
        .split_whitespace()
        .last()
        .unwrap()
        .split_once("/#")
        .unwrap();
    let host = origin.strip_prefix("http://").unwrap();
    assert!(session(host, origin).starts_with("HTTP/1.1 404"));
    assert!(
        !p.ws()
            .args(["start", "--no-key"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(p.run(&["restart", "--no-key"]).trim_end().ends_with('/'));
    assert!(p.run(&["restart"]).contains("/#"));
}

#[test]
fn dashboard_detaches_reuses_and_stops_without_node_or_cargo() {
    let project = Project(PathBuf::from("/tmp").join(format!("ws-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&project.0).unwrap();
    let config = project.0.join("workspace.yaml");
    fs::write(&config, "version: 1\nscopes:\n  default: local\n  registry:\n    local: {type: local}\nservices:\n  api: {control: {command: demo}}\n").unwrap();
    let occupied = reserve_port();
    let port = occupied.local_addr().unwrap().port().to_string();
    let conflict = project
        .ws()
        .args(["start", "--port", &port])
        .output()
        .unwrap();
    assert!(!conflict.status.success());
    assert!(!String::from_utf8_lossy(&conflict.stdout).contains("http://"));
    assert!(project.run(&["status"]).contains("stopped"));
    let url = project.run(&["start", "--port", "0"]);
    assert_eq!(
        project.run(&["status", "--json"]).trim(),
        r#"{"running":true}"#
    );
    assert!(url == project.run(&["start", "--port", "0"]));
    let (host, token) = url
        .trim()
        .split_once("http://")
        .unwrap()
        .1
        .split_once("/#")
        .unwrap();
    assert_eq!(token.len(), 64);
    for path in ["/", "/app.js", "/app.css"] {
        let mut conn = TcpStream::connect(host).unwrap();
        conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(
            conn,
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        conn.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200"));
        assert!(response.split_once("\r\n\r\n").unwrap().1.len() > 100);
        assert!(!response.contains(token));
    }
    assert!(
        !project
            .ws()
            .arg("cancel")
            .output()
            .unwrap()
            .status
            .success()
    );
    fs::write(&config, "broken: [").unwrap();
    assert!(
        !project
            .ws()
            .arg("restart")
            .output()
            .unwrap()
            .status
            .success()
    );
    let mut still_running = connect(host, token);
    receive(&mut still_running, |v| v["type"] == "ready");
    assert!(project.run(&["stop"]).contains("stopped"));
    assert!(project.run(&["stop"]).contains("not running"));
}

#[test]
fn configured_dashboard_url_survives_restart_and_cli_can_override_port() {
    let p = Project(PathBuf::from("/tmp").join(format!("ws-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&p.0).unwrap();
    let file = p.0.join("workspace.yaml");
    let write = |port: &str| {
        fs::write(&file, format!("version: 1\nui: {{port: {port}}}\nscopes:\n  default: local\n  registry:\n    local: {{type: local}}\nservices:\n  api: {{control: {{command: demo}}}}\n")).unwrap()
    };
    for invalid in ["-1", "65536", "'7310'", "1.5"] {
        write(invalid);
        assert!(
            !Command::new(env!("CARGO_BIN_EXE_ws"))
                .current_dir(&p.0)
                .env("HOME", &p.0)
                .args(["config", "check"])
                .output()
                .unwrap()
                .status
                .success()
        );
    }
    let reserve = reserve_port();
    let port = reserve.local_addr().unwrap().port();
    write(&port.to_string());
    assert!(!p.ws().arg("start").output().unwrap().status.success());
    let temporary = p.run(&["start", "--port", "0"]);
    assert!(!temporary.contains(&format!(":{port}/")));
    drop(reserve);
    let url = p.run(&["restart"]);
    assert!(url.contains(&format!("127.0.0.1:{port}/#")));
    assert!(url == p.run(&["restart"]));
    p.run(&["stop"]);
    assert!(url == p.run(&["restart"]));
    write("0");
    let changed = p.run(&["restart"]);
    assert!(changed != url);
    assert!(changed == p.run(&["start"]));
}
