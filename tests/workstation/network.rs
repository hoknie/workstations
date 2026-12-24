use serde_json::Value;
use std::{fs, process::Command};

use super::fixture::Fixture;
#[test]
fn home_workspace_resolves_relative_files_from_its_directory() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new("");
    fs::remove_file(f.0.join("workspace.yaml")).unwrap();
    let home = f.0.join(".config/workstation");
    fs::create_dir_all(&home).unwrap();
    fs::write(
        home.join("workspace.yaml"),
        r#"version: 1
env:
  file: .env
  template: .env.example
  generate: [API_SECRET]
  public: [API_PORT]
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
profiles:
  cached:
    scope: local
    env: {vars: {CACHE: "on"}}
infrastructure:
  cache:
    control: {command: 'echo cache'}
services:
  api:
    dependencies: [{infrastructure: cache, when_env: {CACHE: "on"}}]
    endpoints: {http: {url: 'http://localhost:${API_PORT}'}}
    control: {local: {run: 'sleep 30'}}
"#,
    )
    .unwrap();
    fs::write(
        home.join(".env.example"),
        "API_SECRET=\nAPI_PORT=9000\nCACHE=off\n",
    )
    .unwrap();
    f.ok(&["config", "check"]);
    f.ok(&["init", "--global"]);
    let path = home.join(".env");
    let content = fs::read_to_string(&path).unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let secret = content
        .lines()
        .find_map(|l| l.strip_prefix("API_SECRET="))
        .unwrap();
    assert_eq!(secret.len(), 64);
    f.ok(&["-c", ".config/workstation/workspace.yaml", "init"]);
    assert_eq!(fs::read_to_string(path).unwrap(), content);
    let snapshot = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_ws"))
            .current_dir(&f.0)
            .env("HOME", &f.0)
            .env("PATH", format!("{}:/usr/bin:/bin", f.0.display()))
            .args(["status", "--json"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{} {}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
        assert!(!String::from_utf8_lossy(&out.stdout).contains(secret));
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let row = |v: &Value, id: &str| {
        v["services"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == id)
            .unwrap()
            .clone()
    };
    let base = snapshot(&["--set", "API_PORT=9012"]);
    assert_eq!(base["services"].as_array().unwrap().len(), 2);
    assert_eq!(row(&base, "api")["ports"][0], "9012");
    assert_eq!(row(&base, "api")["dependencies"], serde_json::json!([]));
    assert_eq!(
        row(&snapshot(&["-p", "cached"]), "api")["dependencies"],
        serde_json::json!(["i:cache"])
    );
}
