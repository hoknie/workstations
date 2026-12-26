use serde_json::Value;
use std::{fs, process::Command};
use unicode_width::UnicodeWidthStr;

use super::fixture::{Fixture, HEAD};
#[test]
fn status_aligns_both_sections_by_display_width() {
    let f = Fixture::new(
        r#"
services:
  very-long-service-identifier-123456:
    control: {command: demo}
  сервис-数据库数据库数据库数据库数据库数据库数据库:
    control: {command: demo}
    endpoints:
      a: {url: '127.0.0.1:11001'}
      b: {url: '127.0.0.1:11002'}
      c: {url: '127.0.0.1:11003'}
      d: {url: '127.0.0.1:11004'}
infrastructure:
  db: {control: {command: demo}}
"#,
    );
    let table = f.ok(&["status"]);
    assert_eq!(table, f.ok(&["ps"]));
    assert_eq!(table, f.ok(&["status", "--format=std"]));
    assert!(table.contains("* db ") && !table.contains("i:db"));
    let json: Value = serde_json::from_str(&f.ok(&["ps", "--format=json"])).unwrap();
    let yaml: Value = yaml_serde::from_str(&f.ok(&["status", "--format=yaml"])).unwrap();
    assert_eq!(json["services"], yaml["services"]);
    assert!(
        json["services"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["name"] == "i:db")
    );
    assert!(!f.run(&["ps", "--format=text"]).status.success());
    assert!(!f.run(&["ps", "--json", "--format=yaml"]).status.success());
    assert!(table.contains("very-long-service-identifier-123456"));
    assert!(table.contains("сервис-数据库数据库数据库数据库数据库数据库数据库"));
    let offset = |line: &str, field: &str| line.split_once(field).unwrap().0.width();
    let header = table.lines().find(|l| l.contains("RESOURCE")).unwrap();
    let rows: Vec<_> = table.lines().filter(|l| l.starts_with("* ")).collect();
    assert_eq!(rows.len(), 3);
    for row in rows {
        let state = row.split_whitespace().nth(2).unwrap();
        assert_eq!(offset(row, state), offset(header, "STATE"));
        assert_eq!(offset(row, "local /"), offset(header, "SCOPE"));
    }
    let ports = table.lines().find(|l| l.contains("11001")).unwrap();
    assert_eq!(offset(ports, "11001"), offset(header, "PORTS"));
}

#[test]
fn configured_profile_follows_yaml_until_overridden() {
    let body = "default_profile: first\nprofiles:\n  first: {scope: local}\n  second: {scope: local}\nservices:\n  api: {control: {command: demo}}\n";
    let f = Fixture::new(body);
    let status = |args: &[&str]| serde_json::from_str::<Value>(&f.ok(args)).unwrap();
    let current = || status(&["status", "--json"])["profile"].clone();
    assert_eq!(current(), "first");
    f.ok(&["profile", "use", "second"]);
    assert_eq!(
        status(&["status", "--json", "-p", "first"])["profile"],
        "first"
    );
    assert_eq!(current(), "second");
    f.ok(&["profile", "reset"]);
    assert_eq!(current(), "first");
    let change = |id: &str| {
        fs::write(
            f.0.join("workspace.yaml"),
            format!("{HEAD}{}", body.replacen("first", id, 1)),
        )
        .unwrap()
    };
    change("second");
    assert_eq!(current(), "second");
    for id in ["missing", "''", "42"] {
        change(id);
        assert!(!f.run(&["config", "check", "-p", "first"]).status.success());
    }
}

#[test]
fn sample_profiles_and_exact_tags() {
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ws"))
            .arg("--example")
            .args(args)
            .output()
            .unwrap()
    };
    let out = run(&["config", "check"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = run(&["status", "--json", "-p", "backend"]);
    let snapshot: Value = serde_json::from_slice(&out.stdout).unwrap();
    let catalog = snapshot["services"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "catalog")
        .unwrap();
    assert_eq!(catalog["control"], "local");
    assert_eq!(
        catalog["dependencies"],
        serde_json::json!(["i:db", "i:kafka", "i:rabbitmq"])
    );
    assert_eq!(catalog["state"], "preview");
    let table = String::from_utf8(run(&["status", "-p", "backend"]).stdout).unwrap();
    assert!(table.contains("compose via SSH (kafka-server) [kafka, kafka-ui] - read only"));
    assert!(table.contains("local / compose [pgsql] - read only"));
    assert!(!run(&["up", "catalog"]).status.success());
}

#[test]
fn pending_dependencies_follow_conditions_and_skip_optional_branches() {
    use serde_json::json;
    use std::collections::{BTreeMap, BTreeSet};
    use workspaces::Workspace;
    let control = json!({"local":{"run":"true","read_only":false}});
    let doc = json!({
        "scopes":{"default":"local","registry":{"local":{"type":"local","read_only":false}}},
        "infrastructure":{"broker":{"control":control}},
        "services":{
            "ui":{"control":control,"dependencies":["i:broker",{"service":"cache","optional":true}]},
            "client":{"control":control,"dependencies":["ui",{"infrastructure":"broker","condition":"healthy"}]},
            "cache":{"control":control}
        }
    });
    let ws = Workspace::resolve(&doc, "", workspaces::RunMode::Development).unwrap();
    use workspaces::{Health, ResourceState};
    let mut states = BTreeMap::from([
        ("ui", (ResourceState::Running, Health::Unchecked)),
        ("i:broker", (ResourceState::Running, Health::Starting)),
    ]);
    let pending = |name: &str, states: &BTreeMap<_, _>| {
        ws.pending_dependencies(ws.get(name).unwrap(), states)
    };
    assert!(pending("ui", &states).is_empty());
    assert_eq!(pending("client", &states), BTreeSet::from(["i:broker"]));
    states.insert("i:broker", (ResourceState::Running, Health::Healthy));
    assert!(pending("client", &states).is_empty());
    states.insert("i:broker", (ResourceState::Stopped, Health::Unchecked));
    assert_eq!(pending("ui", &states), BTreeSet::from(["i:broker"]));
}
