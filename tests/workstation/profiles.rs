use serde_json::Value;
use std::{fs, process::Command};

use super::fixture::Fixture;
#[test]
fn explicit_selection_survives_restart_and_is_scoped_to_profile() {
    let f = Fixture::new(
        r#"
    other: {type: local, read_only: false}
profiles:
  back:
    scope: local
    overrides:
      services:
        web: {scope: other, control: command}
services:
  web:
    control:
      default: command
      command: echo
      local: {run: 'sleep 1'}
"#,
    );
    f.ok(&["profile", "use", "back"]);
    f.ok(&[
        "binding",
        "set",
        "web",
        "--control",
        "local",
        "--scope",
        "local",
    ]);
    let snapshot = || serde_json::from_str::<Value>(&f.ok(&["status", "--json"])).unwrap();
    assert_eq!(snapshot()["profile"], "back");
    let status = snapshot();
    let web = &status["services"][0];
    assert_eq!(web["control"], "local");
    assert_eq!(web["scope"], "local");
    assert_eq!(web["profile_control"], "command");
    assert_eq!(web["profile_scope"], "other");
    for (key, id) in [("--scope", "missing"), ("--control", "compose")] {
        assert!(!f.run(&["binding", "set", "web", key, id]).status.success());
    }
    assert_eq!(snapshot()["services"][0]["binding"]["control"], "local");
    f.ok(&["profile", "reset"]);
    assert_eq!(snapshot()["services"][0]["control"], "command");
    f.ok(&["profile", "use", "back"]);
    f.ok(&["binding", "reset", "web"]);
    assert!(snapshot()["services"][0]["binding"].is_null());
}

#[test]
fn remote_address_fallback_keeps_local_controls_available_offline() {
    use workstation::infrastructure::environment::{Vars, expand};
    let mut vars = Vars::new();
    let key = "infrastructure.db.endpoints.pg.url";
    assert!(expand(&format!("${{{key}}}"), &vars).is_err());
    assert!(expand(&format!("${{{key}:?required}}"), &vars).is_err());
    let optional = format!("${{{key}:-}}");
    assert_eq!(expand(&optional, &vars).unwrap(), "");
    vars.insert(key.into(), "db.internal:5432".into());
    assert_eq!(expand(&optional, &vars).unwrap(), "db.internal:5432");
}

#[test]
fn remote_dependency_uses_peer_endpoint_and_never_runs_locally() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new(
        r#"
profiles:
  hybrid:
    scope: local
    overrides:
      services:
        api: {scope: dev}
services:
  api:
    control: {command: 'touch forbidden', read_only: false}
    endpoints: {http: {url: 'http://localhost:1234'}}
  client:
    dependencies: [api]
    control: {command: 'echo ${services.api.endpoints.http.url}',read_only: false}
"#,
    );
    fs::write(f.0.join("workspace.local.yaml"),"scopes: {registry: {dev: {type: sandbox, url: 'https://peer.invalid', api_key: fake-key, instance: demo, ca_file: peer.pem}}}").unwrap();
    let curl = f.0.join("curl");
    fs::write(&curl,r#"#!/bin/sh
read header
[ "$2" = "--cacert" ] && [ "$3" = "$PWD/peer.pem" ] || exit 1
[ "$header" = "Authorization: Bearer fake-key" ] || exit 1
echo '{"instance":"demo","services":[{"name":"api","kind":"app","state":"running","health":"healthy","endpoints":{"http":"https://api.invalid"}}]}'
"#).unwrap();
    fs::set_permissions(&curl, fs::Permissions::from_mode(0o700)).unwrap();
    let invoke = |name: &str| {
        Command::new(env!("CARGO_BIN_EXE_ws"))
            .current_dir(&f.0)
            .env("HOME", &f.0)
            .env("PATH", format!("{}:/usr/bin:/bin", f.0.display()))
            .args(["-p", "hybrid", "up", name])
            .output()
            .unwrap()
    };
    assert!(!invoke("client").status.success());
    fs::write(f.0.join("peer.pem"), "fixture").unwrap();
    let out = invoke("client");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("https://api.invalid"));
    assert!(!invoke("api").status.success());
    fs::write(curl, "#!/bin/sh\necho '{}'\n").unwrap();
    assert!(!invoke("client").status.success());
    assert!(!f.0.join("forbidden").exists());
}

#[test]
fn groups_show_help_and_only_explicit_resets_clear_overrides() {
    let f = Fixture::new(
        "profiles: {back: {scope: local}}\nservices: {web: {control: {command: demo}}}\n",
    );
    f.ok(&["profile", "use", "back"]);
    for group in ["profile", "config", "binding", "server", "server token"] {
        assert!(
            f.ok(&group.split_whitespace().collect::<Vec<_>>())
                .contains("Usage:")
        );
    }
    assert_eq!(f.ok(&["profile", "current"]).trim(), "back");
    assert!(f.ok(&["profile", "list"]).contains("* back"));
    assert!(!f.run(&["profile", "switch", "missing"]).status.success());
    assert!(!f.run(&["profile", "use", ""]).status.success());
    assert!(!f.run(&["--port", "0", "status"]).status.success());
    f.ok(&["binding", "set", "web", "--scope", "local"]);
    assert!(!f.run(&["binding", "set", "web"]).status.success());
    let list = || serde_json::from_str::<Value>(&f.ok(&["binding", "list", "--json"])).unwrap();
    assert_eq!(list()["resources"][0]["binding"]["scope"], "local");
    assert!(!f.run(&["binding", "show", "missing"]).status.success());
    f.ok(&["binding", "reset", "web"]);
    assert_eq!(list()["resources"], serde_json::json!([]));
    assert!(
        f.ok(&["binding", "show", "web"])
            .contains("control=command")
    );
}

#[test]
fn server_commands_manage_grants_without_listing_secrets() {
    let f = Fixture::new(
        "server: {enabled: false}\nservices: {api: {control: {local: {run: 'sleep 1', read_only: false}}}}\n",
    );
    let server =
        |action| serde_json::from_str::<Value>(&f.ok(&["server", action, "--json"])).unwrap();
    assert_eq!(server("enable")["enabled"], true);
    assert_eq!(server("disable")["enabled"], false);
    assert_eq!(server("reset")["overridden"], false);
    assert_eq!(server("status")["enabled"], false);
    let token = f.ok(&[
        "server",
        "token",
        "generate",
        "dev",
        "--grant",
        "api=logs",
        "--ttl-seconds",
        "120",
    ]);
    let list = || {
        let output = f.ok(&["server", "token", "list", "--json"]);
        assert!(!output.contains(token.trim()));
        serde_json::from_str::<Value>(&output).unwrap()
    };
    let issued = list();
    assert_eq!(issued["tokens"]["dev"]["grants"]["api"][0], "logs");
    assert!(!f.ok(&["server", "token", "--help"]).contains("update"));
    for flags in [vec!["--grant", "api=restart"], vec!["--status-only"]] {
        let mut args = vec!["server", "token", "update", "dev"];
        args.extend(flags);
        let out = f.run(&args);
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&out.stderr).contains("unrecognized subcommand 'update'"));
        assert_eq!(list(), issued);
    }
    let replacement = f.ok(&["server", "token", "generate", "dev", "--status-only"]);
    assert!(replacement.trim() != token.trim());
    assert_eq!(list()["tokens"]["dev"]["grants"], serde_json::json!({}));
    f.ok(&["server", "token", "revoke", "dev"]);
    assert!(list()["tokens"]["dev"].is_null());
}
