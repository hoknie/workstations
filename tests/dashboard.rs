mod support;

use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    path::PathBuf,
    process::Command,
    time::Duration,
};
use tokio::net::TcpSocket;

// A concurrent process launch can briefly keep a listener alive after drop.
// Reserve the port without ever accepting connections.
fn reserve_port() -> TcpSocket {
    let socket = TcpSocket::new_v4().unwrap();
    socket.bind(([127, 0, 0, 1], 0).into()).unwrap();
    socket
}

struct Project(PathBuf);

impl Project {
    fn ws(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ws"));
        cmd.current_dir(&self.0)
            .env("HOME", &self.0)
            .env("PATH", "/nonexistent")
            .arg("ui");
        cmd
    }
    fn run(&self, args: &[&str]) -> String {
        let out = self.ws().args(args).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = self.ws().arg("stop").output();
        let _ = fs::remove_dir_all(&self.0);
    }
}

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
    let url = p.run(&[]);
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
    assert!(!p.ws().arg("--no-key").output().unwrap().status.success());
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
    let conflict = project.ws().args(["--port", &port]).output().unwrap();
    assert!(!conflict.status.success());
    assert!(!String::from_utf8_lossy(&conflict.stdout).contains("http://"));
    let url = project.run(&["--port", "0"]);
    assert!(url == project.run(&["--port", "0"]));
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

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket, client::IntoClientRequest};

fn connect(host: &str, key: &str) -> WebSocket<TcpStream> {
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

fn receive(ws: &mut WebSocket<TcpStream>, until: impl Fn(&Value) -> bool) -> Value {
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

#[test]
fn dashboard_recovers_progress_and_cancels_without_stopping_existing_dependencies() {
    let p = Project(PathBuf::from("/tmp").join(format!("ws-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&p.0).unwrap();
    fs::write(
        p.0.join("workspace.yaml"),
        r#"
version: 1
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
env: {vars: {API_SECRET: private-marker}}
services:
  existing:
    control:
      local: {read_only: false, run: 'echo existing-log && touch log-ready && exec sleep 25'}
  fresh:
    control:
      local: {read_only: false, run: 'echo first && exec sleep 25'}
  slow:
    dependencies: [existing, fresh]
    control:
      local:
        read_only: false
        run: 'touch unexpected && exec sleep 25'
        hooks:
          before_start:
            - command: 'echo "building $API_SECRET" >&2 && sleep 15 && touch completed'
"#,
    )
    .unwrap();
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ws"))
            .current_dir(&p.0)
            .env("HOME", &p.0)
            .args(args)
            .output()
            .unwrap()
    };
    let launched = cli(&["ui", "--port", "0"]);
    assert!(launched.status.success());
    let url = String::from_utf8(launched.stdout).unwrap();
    let (host, key) = url
        .trim()
        .split_once("http://")
        .unwrap()
        .1
        .split_once("/#")
        .unwrap();
    let mut denied = connect(host, "invalid");
    assert!(matches!(denied.read().unwrap(), Message::Close(_)));
    assert!(cli(&["up", "existing"]).status.success());
    support::wait_for_log_marker(&p.0);
    let mut first = connect(host, key);
    receive(&mut first, |v| v["type"] == "ready");
    first
        .send(Message::text(
            r#"{"action":"up","names":["slow"],"id":"start"}"#,
        ))
        .unwrap();
    let event = receive(&mut first, |v| {
        v["stage"] == "log" && v["message"].as_str().unwrap().contains("building")
    });
    let busy = cli(&["ui", "restart", "--port", "0"]);
    assert!(!busy.status.success());
    assert!(String::from_utf8_lossy(&busy.stderr).contains("busy"));
    drop(first);
    let mut second = connect(host, key);
    let resumed = receive(&mut second, |v| v["type"] == "ready");
    assert_eq!(resumed["active"]["id"], event["id"]);
    assert_eq!(resumed["active"]["requestId"], "start");
    assert!(!resumed["active"]["events"].as_array().unwrap().is_empty());
    for (op, names) in [("status", vec![]), ("logs", vec!["existing"])] {
        second
            .send(Message::text(
                json!({"id":op,"action":op,"names":names}).to_string(),
            ))
            .unwrap();
        let reply = receive(&mut second, |v| v["id"] == op && v["type"] == "result");
        assert!(reply["error"].is_null(), "{reply}");
        if op == "logs" {
            assert!(
                reply["data"]["output"]
                    .as_str()
                    .unwrap()
                    .contains("existing-log")
            );
        }
    }
    second
        .send(Message::text(
            r#"{"id":"old","action":"cancel","operation":"stale"}"#,
        ))
        .unwrap();
    assert_eq!(
        receive(&mut second, |v| v["id"] == "old")["error"]["code"],
        "operation_finished"
    );
    second
        .send(Message::text(
            json!({"id":"cancel","action":"cancel","operation":event["id"]}).to_string(),
        ))
        .unwrap();
    let finished = receive(&mut second, |v| v["type"] == "finished");
    assert_eq!(finished["cancelled"], true);
    let restart = cli(&["ui", "restart", "--port", "0"]);
    assert!(restart.status.success());
    assert!(restart.stdout != url.as_bytes());
    let status: Value = serde_json::from_slice(&cli(&["status", "--json"]).stdout).unwrap();
    let _ = cli(&["down"]);
    for r in status["services"].as_array().unwrap() {
        assert_eq!(
            r["state"],
            if r["name"] == "existing" {
                "running"
            } else {
                "stopped"
            }
        );
    }
    assert!(!p.0.join("completed").exists() && !p.0.join("unexpected").exists());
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
                .arg("check")
                .output()
                .unwrap()
                .status
                .success()
        );
    }
    let reserve = reserve_port();
    let port = reserve.local_addr().unwrap().port();
    write(&port.to_string());
    assert!(!p.ws().output().unwrap().status.success());
    let temporary = p.run(&["--port", "0"]);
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
    assert!(changed == p.run(&[]));
}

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
        let out = cli(&["ui", "--port", "0"]);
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
    assert!(!cli(&["--example", "admin", "enable"]).status.success());
    let (host, key) = launch();
    let mut socket = connect(&host, &key);
    receive(&mut socket, |v| v["type"] == "ready");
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
    let status = cli(&["admin", "--json"]);
    assert!(status.status.success());
    let data: Value = serde_json::from_slice(&status.stdout).unwrap();
    assert_eq!(data["has_token"], true);
    assert!(data.get("token").is_none());
    let next = cli(&["admin", "generate"]);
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
    assert!(cli(&["admin", "revoke"]).status.success());
    assert_eq!(get(&host, next, ""), "403");
    fs::write(&yaml, fixture.replace("enabled: false", "enabled: 'false'")).unwrap();
    assert!(!cli(&["check"]).status.success());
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
        .args(["--port", "0"])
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

#[test]
fn confirmed_switch_validates_before_stopping_and_remembers_destination() {
    let p = Project(PathBuf::from("/tmp").join(format!("ws-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&p.0).unwrap();
    fs::write(
        p.0.join("workspace.yaml"),
        r#"
version: 1
default_profile: first
profiles:
  first: {scope: local, env: {vars: {STACK: first}}}
  second: {scope: local, env: {vars: {STACK: second}}}
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
services:
  api:
    control:
      local:
        read_only: false
        run: 'exec sleep 30'
        hooks:
          before_start:
            - command: 'echo start-$STACK >> trace'
          before_stop:
            - command: 'echo stop-$STACK >> trace && test ! -f block'
"#,
    )
    .unwrap();
    let cli = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_ws"))
            .current_dir(&p.0)
            .env("HOME", &p.0)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    cli(&["up"]);
    let url = cli(&["ui", "--port", "0"]);
    let (host, key) = url
        .trim()
        .split_once("http://")
        .unwrap()
        .1
        .split_once("/#")
        .unwrap();
    let mut ws = connect(host, key);
    let mut request = |mut body: Value| {
        body["id"] = json!("test");
        ws.send(Message::text(body.to_string())).unwrap();
        receive(&mut ws, |v| v["type"] == "result" && v["id"] == "test")
    };
    let preview = request(json!({"action":"placement","profile":"second"}));
    assert_eq!(
        preview["data"]["resources"],
        json!([{"name":"api","scope":"local","control":"local","binding":false}])
    );
    assert!(!preview.to_string().contains("STACK"));
    assert_eq!(
        request(json!({"action":"status"}))["data"]["profile"],
        "first"
    );
    assert!(!request(json!({"action":"placement","profile":"missing"}))["error"].is_null());
    let switch = json!({"action":"switch","profile":"first","next_profile":"second"});
    let trace = || fs::read_to_string(p.0.join("trace")).unwrap();
    assert_eq!(
        request(json!({"action":"switch","profile":"first","next_profile":"missing"}))["error"],
        json!({"code":"unknown_profile","params":{"profile":"missing"}})
    );
    assert_eq!(trace(), "start-first\n");
    fs::write(p.0.join("block"), "").unwrap();
    let failure = request(switch.clone());
    assert_eq!(failure["error"]["code"], "stack_stop_failed");
    assert_eq!(failure["error"]["cause"]["code"], "command_failed");
    assert_eq!(
        request(json!({"action":"status"}))["data"]["profile"],
        "first"
    );
    fs::remove_file(p.0.join("block")).unwrap();
    let reply = request(switch.clone());
    assert!(reply["error"].is_null(), "{reply}");
    assert_eq!(request(switch)["error"]["code"], "profile_changed");
    assert_eq!(
        trace(),
        "start-first\nstop-first\nstop-first\nstart-second\n"
    );
    assert_eq!(
        request(json!({"action":"status"}))["data"]["profile"],
        "second"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&cli(&["status", "--json"])).unwrap()["profile"],
        "second"
    );
    cli(&["down"]);
}

#[test]
fn binding_changes_reach_another_open_dashboard_before_the_next_poll() {
    let p = Project(PathBuf::from("/tmp").join(format!("ws-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&p.0).unwrap();
    fs::write(
        p.0.join("workspace.yaml"),
        r#"
version: 1
scopes:
  default: local
  registry:
    local: {type: local}
    other: {type: local}
services:
  api: {control: {command: demo}}
"#,
    )
    .unwrap();
    let url = p.run(&["--port", "0"]);
    let (host, key) = url
        .trim()
        .split_once("http://")
        .unwrap()
        .1
        .split_once("/#")
        .unwrap();
    let mut editor = connect(host, key);
    let mut observer = connect(host, key);
    observer
        .get_ref()
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    observer
        .send(Message::text(r#"{"id":"watch","action":"status"}"#))
        .unwrap();
    let initial = receive(&mut observer, |v| v["id"] == "watch");
    assert_eq!(initial["data"]["services"][0]["scope"], "local");
    for (binding, expected) in [(json!({"scope":"other"}), "other"), (json!({}), "local")] {
        editor
            .send(Message::text(
                json!({"id":"save","action":"bind","names":["api"],"binding":binding}).to_string(),
            ))
            .unwrap();
        let response = receive(&mut editor, |v| v["id"] == "save");
        assert!(response["error"].is_null(), "{response}");
        let update = receive(&mut observer, |v| {
            v["type"] == "status" && v["id"] == "watch"
        });
        assert_eq!(update["data"]["services"][0]["scope"], expected);
    }
}

#[test]
fn launch_values_follow_local_visibility_and_reveal_only_declared_keys() {
    for (policy, expected) in [
        (
            "",
            json!({"PORT":"8012","PIN":"marker","JWT_SECRET":"key-marker"}),
        ),
        (
            "private: [PIN]",
            json!({"PORT":"8012","JWT_SECRET":"key-marker"}),
        ),
        ("public: []", json!({})),
        ("public: [PORT]", json!({"PORT":"8012"})),
        (
            "public: [PORT, PIN]\n  private: [PIN]",
            json!({"PORT":"8012"}),
        ),
    ] {
        let p = Project(PathBuf::from("/tmp").join(format!("ws-{}", uuid::Uuid::new_v4())));
        fs::create_dir(&p.0).unwrap();
        fs::write(p.0.join(".env"), "SUBSTITUTION_ONLY=not-for-launch\n").unwrap();
        fs::write(
            p.0.join("workspace.yaml"),
            format!(
                r#"version: 1
scopes:
  default: local
  registry:
    local: {{type: local}}
env:
  {policy}
  vars: {{PORT: "8012", PIN: marker, JWT_SECRET: key-marker}}
services:
  api: {{control: {{command: demo}}}}
"#
            ),
        )
        .unwrap();
        let url = p.run(&["--port", "0"]);
        let (host, token) = url
            .trim()
            .split_once("http://")
            .unwrap()
            .1
            .split_once("/#")
            .unwrap();
        let mut ws = connect(host, token);
        let mut request = |task: Option<&str>| {
            ws.send(Message::text(
                json!({"id":"read","action":"variables","names":["api"],"task":task}).to_string(),
            ))
            .unwrap();
            receive(&mut ws, |v| v["type"] == "result" && v["id"] == "read")
        };
        assert_eq!(request(None)["data"], json!({"values":expected}));
        if expected.get("PIN").is_none() {
            assert_eq!(request(Some("PIN"))["data"], json!({"value":"marker"}));
        }
        for key in ["HOME", "SUBSTITUTION_ONLY", "MISSING"] {
            assert_eq!(request(Some(key))["error"]["code"], "access_denied");
        }
    }
}
