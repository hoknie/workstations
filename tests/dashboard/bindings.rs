use serde_json::json;
use std::{fs, path::PathBuf, time::Duration};
use tungstenite::Message;

use super::connection::{connect, receive};
use super::fixture::Project;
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
    let url = p.run(&["start", "--port", "0"]);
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
        let url = p.run(&["start", "--port", "0"]);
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
