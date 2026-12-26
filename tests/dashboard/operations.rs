use serde_json::{Value, json};
use std::{fs, path::PathBuf, process::Command};
use tungstenite::Message;

use super::connection::{connect, receive};
use super::fixture::Project;
use crate::support;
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
    let launched = cli(&["ui", "start", "--port", "0"]);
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
    let url = cli(&["ui", "start", "--port", "0"]);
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
    cli(&["profile", "switch", "first"]);
    assert_eq!(cli(&["profile", "current"]).trim(), "first");
    assert!(trace().ends_with("stop-second\nstart-first\n"));
    cli(&["down"]);
}
