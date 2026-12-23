mod support;

use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};
use unicode_width::UnicodeWidthStr;
use uuid::Uuid;

const HEAD: &str = "version: 1\nscopes:\n  default: local\n  registry:\n    local: {type: local, read_only: false}\n";
struct Fixture(PathBuf);
impl Fixture {
    fn new(body: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ws-{}", Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("workspace.yaml"), format!("{HEAD}{body}")).unwrap();
        Self(dir)
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ws"))
            .current_dir(&self.0)
            .env("HOME", &self.0)
            .args(args)
            .output()
            .unwrap()
    }
    fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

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
    f.ok(&["profile", "second"]);
    assert_eq!(
        status(&["status", "--json", "-p", "first"])["profile"],
        "first"
    );
    assert_eq!(current(), "second");
    f.ok(&["profile"]);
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
        assert!(!f.run(&["check", "-p", "first"]).status.success());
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
    let out = run(&["check"]);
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
fn invalid_documents_fail_before_execution() {
    for body in [
        "version: 1",
        "unknown: true",
        "ui: {require_key: 'false'}",
        "env: {private: [BAD-NAME]}",
        "env: {private: [SECRET, SECRET]}",
        "env: {endpoint_vars: [BAD-NAME]}",
        "profiles: {bad: {scope: absent}}",
        "services: {x: {control: {compose: {ref: missing, services: [x]}}}}",
        "services: {x: {control: {command: test}, dependencies: [missing]}}",
        "services: {x: {control: {command: test}, dependencies: [y]}, y: {control: {command: test}, dependencies: [x]}}",
        "profiles: {p: {scope: local, overrides: {services: {x: {control: compose}}}}}",
    ] {
        assert!(
            !Fixture::new(body).run(&["check"]).status.success(),
            "{body}"
        );
    }
}
#[test]
fn overlay_and_cli_precedence() {
    let f = Fixture::new(
        r#"
env:
  vars: {VALUE: base, EXTRA: keep}
services:
  x:
    control:
      command: 'echo "$VALUE $EXTRA ${MISSING_WS_KEY:-fallback}"'
      read_only: false
"#,
    );
    fs::write(
        f.0.join("workspace.local.yaml"),
        "env: {vars: {VALUE: overlay}}",
    )
    .unwrap();
    assert!(f.ok(&["up", "x"]).contains("overlay keep fallback"));
    assert!(
        f.ok(&["--set", "VALUE=cli", "up", "x"])
            .contains("cli keep fallback")
    );
}
#[test]
fn permissions_and_secrets() {
    let f = Fixture::new(
        r#"
env: {public: [TOKEN, APP_PORT, OTHER], private: [OTHER], vars: {TOKEN: secret_marker, OTHER: hidden_marker, APP_PORT: "8021"}}
services:
  locked:
    control: {command: 'touch forbidden'}
  limited:
    control:
      local:
        run: 'touch forbidden'
        read_only: false
        permissions: {start: false, exec: false}
        actions:
          test: {name: Run, command: 'touch forbidden'}
"#,
    );
    for args in [
        &["up", "locked"][..],
        &["up", "limited"],
        &["action", "limited", "test"],
        &["restart", "limited"],
    ] {
        assert!(!f.run(args).status.success());
    }
    assert!(!f.0.join("forbidden").exists());
    let status = f.ok(&["status", "--json"]);
    assert!(!status.contains("secret_marker") && !status.contains("hidden_marker"));
    let status: Value = serde_json::from_str(&status).unwrap();
    let variables = &status["services"][0]["variables"];
    assert_eq!(variables["APP_PORT"]["value"], "8021");
    assert_eq!(variables["OTHER"]["source"], "workspace");
    assert!(variables["TOKEN"]["value"].is_null());
}
#[test]
fn dependency_order_optional_and_deduplication() {
    let f = Fixture::new(
        r#"
infrastructure:
  db:
    tags: [db]
    control: {command: 'echo db >> order', read_only: false}
services:
  api:
    dependencies: [i:db, infra:tag:db, {service: broken, optional: true}]
    control: {command: 'echo api >> order', read_only: false}
  broken:
    control: {command: 'exit 1', read_only: false}
"#,
    );
    f.ok(&["up", "api"]);
    assert_eq!(fs::read_to_string(f.0.join("order")).unwrap(), "db\napi\n");
}
#[test]
fn existing_listener_cannot_make_a_new_local_process_healthy() {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let f = Fixture::new(&format!(
        r#"
services:
  api:
    healthcheck:
      tcp: {{host: 127.0.0.1, port: {port}}}
    control:
      local:
        read_only: false
        wait_healthy: true
        run: 'exec sleep 1'
        hooks:
          before_start: [{{command: 'touch prepared'}}]
"#
    ));
    let out = f.run(&["up", "api"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("port conflict"));
    assert!(!f.0.join("prepared").exists());
    assert!(f.ok(&["status", "--json"]).contains("stopped"));
}

#[test]
fn local_lifecycle_and_hooks() {
    let f = Fixture::new(
        r#"
services:
  worker:
    control:
      local:
        run: 'echo alive && touch log-ready && exec sleep 30'
        read_only: false
        hooks:
          before_start: [{command: 'echo preparing >> events'}]
          after_start: [{command: 'echo started >> events'}]
          before_stop: [{command: 'echo stopping >> events'}]
        actions:
          hello: {name: Hello, command: 'echo world'}
"#,
    );
    assert!(f.ok(&["logs", "worker"]).trim().is_empty());
    f.ok(&["up", "worker"]);
    support::wait_for_log_marker(&f.0);
    let status = f.run(&["status", "--json"]);
    let logs = f.run(&["logs", "worker"]);
    let action = f.run(&["action", "worker", "hello"]);
    f.ok(&["stop", "worker"]);
    assert!(String::from_utf8_lossy(&status.stdout).contains("running"));
    let output = String::from_utf8_lossy(&logs.stdout);
    assert!(output.starts_with("[ws ") && output.contains("Z] alive"));
    assert!(String::from_utf8_lossy(&action.stdout).contains("world"));
    assert_eq!(
        fs::read_to_string(f.0.join("events")).unwrap(),
        "preparing\nstarted\nstopping\n"
    );
    assert!(f.ok(&["status", "--json"]).contains("stopped"));
}

#[test]
fn compose_template_uses_exact_service_and_project() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new(
        r#"
compose:
  main: {file: compose.yml, project: project-x}
services:
  worker:
    control:
      compose:
        ref: main
        services: [jobs]
        read_only: false
"#,
    );
    let docker = f.0.join("docker");
    fs::write(&docker,"#!/bin/sh\necho \"$@\" >> calls\necho '[{\"Service\":\"jobs\",\"State\":\"running\",\"Health\":\"healthy\"}]'\n").unwrap();
    fs::set_permissions(&docker, fs::Permissions::from_mode(0o700)).unwrap();
    let path = format!("PATH={}", f.0.display());
    f.ok(&["--set", &path, "up", "worker"]);
    let snapshot = f.ok(&["--set", &path, "status", "--json"]);
    assert!(snapshot.contains("healthy"));
    assert!(
        fs::read_to_string(f.0.join("calls"))
            .unwrap()
            .contains("compose -f compose.yml -p project-x up -d --no-deps -- jobs")
    );
}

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
    f.ok(&["profile", "back"]);
    f.ok(&["bind", "web", "--control", "local", "--scope", "local"]);
    let snapshot = || serde_json::from_str::<Value>(&f.ok(&["status", "--json"])).unwrap();
    assert_eq!(snapshot()["profile"], "back");
    let status = snapshot();
    let web = &status["services"][0];
    assert_eq!(web["control"], "local");
    assert_eq!(web["scope"], "local");
    assert_eq!(web["profile_control"], "command");
    assert_eq!(web["profile_scope"], "other");
    for (key, id) in [("--scope", "missing"), ("--control", "compose")] {
        assert!(!f.run(&["bind", "web", key, id]).status.success());
    }
    assert_eq!(snapshot()["services"][0]["binding"]["control"], "local");
    f.ok(&["profile"]);
    assert_eq!(snapshot()["services"][0]["control"], "command");
    f.ok(&["profile", "back"]);
    f.ok(&["bind", "web"]);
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
fn workspace_discovery_prefers_explicit_then_local_then_home() {
    let f = Fixture::new("name: local_app\nservices: {api: {control: {command: demo}}}\n");
    let home = f.0.join(".config/workstation");
    fs::create_dir_all(&home).unwrap();
    let local = f.0.join("workspace.yaml");
    let write = |path, name| {
        fs::write(
            path,
            format!("{HEAD}name: {name}\nservices:\n  api:\n    control:\n      command: demo\n"),
        )
        .unwrap()
    };
    write(home.join("workspace.yaml"), "home_app");
    write(f.0.join("config.yaml"), "explicit_app");
    assert!(f.ok(&["-c", "config.yaml"]).contains("explicit_app"));
    assert!(!f.run(&["-c", "missing.yaml"]).status.success());
    assert!(f.ok(&[]).contains("local_app"));
    fs::write(&local, "invalid: [").unwrap();
    assert!(!f.run(&["check"]).status.success());
    fs::remove_file(&local).unwrap();
    std::os::unix::fs::symlink("missing.yaml", &local).unwrap();
    assert!(!f.run(&["check"]).status.success());
    fs::remove_file(&local).unwrap();
    assert!(f.ok(&[]).contains("home_app"));
    assert!(
        f.ok(&["--example", "check"])
            .contains("config.example.yaml")
    );
}

#[test]
fn missing_workspace_reports_both_paths_without_using_samples() {
    let f = Fixture::new("");
    fs::create_dir(f.0.join("config")).unwrap();
    fs::rename(f.0.join("workspace.yaml"), f.0.join("config/config.yaml")).unwrap();
    fs::copy(
        f.0.join("config/config.yaml"),
        f.0.join("config/workspace.yaml"),
    )
    .unwrap();
    let out = f.run(&[]);
    assert!(!out.status.success());
    let error = String::from_utf8(out.stderr).unwrap();
    for hint in [
        "./workspace.yaml",
        ".config/workstation/workspace.yaml",
        "-c PATH",
        "--example",
    ] {
        assert!(error.contains(hint), "{error}");
    }
}

#[test]
fn check_warns_about_stale_schema_without_changing_the_workspace() {
    let f = Fixture::new("services: {}\n");
    let local = f.0.join("workspace.yaml");
    let version = f.ok(&["--version"]);
    let version = version.trim().strip_prefix("ws ").unwrap();
    let stale = format!(
        "# yaml-language-server: $schema=https://raw.githubusercontent.com/hoknie/workstations/v0.0.1/assets/workspace.schema.json\n{HEAD}"
    );
    let check = |args: &[&str], hint: &str| {
        let out = f.run(args);
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains("OK Valid"));
        let warning = String::from_utf8(out.stderr).unwrap();
        for part in ["Warning:", "v0.0.1", &format!("ws v{version}"), hint] {
            assert!(warning.contains(part), "{warning}");
        }
    };
    assert!(f.run(&["check"]).stderr.is_empty());
    fs::write(&local, &stale).unwrap();
    check(&["check"], "ws init --schema");
    assert_eq!(fs::read_to_string(&local).unwrap(), stale);
    assert!(f.run(&["--example", "check"]).stderr.is_empty());
    f.ok(&["init", "--schema"]);
    assert!(f.run(&["check"]).stderr.is_empty());

    fs::write(f.0.join("my config.yaml"), &stale).unwrap();
    check(
        &["check", "-c", "my config.yaml"],
        "ws -c 'my config.yaml' init --schema",
    );
    fs::remove_file(&local).unwrap();
    f.ok(&["init", "--global"]);
    fs::write(f.0.join(".config/workstation/workspace.yaml"), &stale).unwrap();
    check(&["check"], "ws init --global --schema");
    f.ok(&["init", "--global", "--schema"]);
    assert!(f.run(&["check"]).stderr.is_empty());
}

#[test]
fn init_adds_and_refreshes_only_the_editor_schema_when_requested() {
    let f = Fixture::new("");
    let local = f.0.join("workspace.yaml");
    let home = f.0.join(".config/workstation/workspace.yaml");
    let version = f.ok(&["--version"]);
    let version = version.trim().strip_prefix("ws ").unwrap();
    let directive = format!(
        "# yaml-language-server: $schema=https://raw.githubusercontent.com/hoknie/workstations/v{version}/assets/workspace.schema.json\n"
    );
    fs::remove_file(&local).unwrap();
    f.ok(&["init"]);
    let plain = fs::read_to_string(&local).unwrap();
    assert!(!plain.contains("$schema"));
    let expected = format!("{directive}{plain}");
    f.ok(&["init", "--schema"]);
    assert_eq!(fs::read_to_string(&local).unwrap(), expected);
    fs::remove_file(&local).unwrap();

    f.ok(&["init", "--global", "--schema"]);
    assert_eq!(fs::read_to_string(&home).unwrap(), expected);
    let stale = expected.replace(&format!("/v{version}/"), "/main/");
    fs::write(&home, &stale).unwrap();
    f.ok(&["init", "--global"]);
    assert_eq!(fs::read_to_string(&home).unwrap(), stale);
    f.ok(&["init", "--global", "--schema"]);
    assert_eq!(fs::read_to_string(&home).unwrap(), expected);
    f.ok(&["check"]);
    f.ok(&["init", "--schema"]);
    f.ok(&["init", "--schema"]);
    assert_eq!(fs::read_to_string(&local).unwrap(), expected);
    f.ok(&["check"]);

    let body =
        format!("# team config\n{HEAD}name: 'My project'  # keep\nenv: {{template: .env.example}}");
    let old = format!(
        "{}{}",
        directive.replace(&format!("/v{version}/"), "/v0.0.1/"),
        body
    );
    fs::write(&local, old.replace('\n', "\r\n")).unwrap();
    f.ok(&["init", "--schema"]);
    let refreshed = format!("{directive}{body}").replace('\n', "\r\n");
    assert_eq!(fs::read_to_string(&local).unwrap(), refreshed);
    assert!(!f.0.join(".env").exists());
    assert!(f.ok(&["init", "--schema"]).contains("already current"));
    assert_eq!(fs::read_to_string(&local).unwrap(), refreshed);
}

#[test]
fn init_targets_one_workspace_and_preserves_existing_files() {
    let f = Fixture::new("");
    let local = f.0.join("workspace.yaml");
    let home = f.0.join(".config/workstation/workspace.yaml");
    fs::remove_file(&local).unwrap();

    fs::write(f.0.join("other.yaml"), HEAD).unwrap();
    assert!(!f.run(&["--example", "init"]).status.success());
    for args in [
        &["-c", "other.yaml", "init", "--global"][..],
        &["init", "--global", "-c", "other.yaml"],
        &["--example", "init", "--global"],
    ] {
        let out = f.run(args);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("--global cannot be combined"));
    }
    assert!(!local.exists() && !home.exists());

    f.ok(&["init", "--global"]);
    assert!(home.is_file() && !local.exists());
    assert!(
        f.ok(&["check"])
            .contains(".config/workstation/workspace.yaml")
    );
    fs::write(&home, format!("{HEAD}name: Personal\n")).unwrap();

    f.ok(&["init"]);
    assert!(f.ok(&["check"]).contains("0 resources"));
    assert!(!f.0.join(".env").exists());
    fs::write(&local, format!("{HEAD}name: Project\n")).unwrap();
    f.ok(&["init"]);
    f.ok(&["init", "--global"]);
    assert_eq!(
        fs::read_to_string(&local).unwrap(),
        format!("{HEAD}name: Project\n")
    );
    assert_eq!(
        fs::read_to_string(&home).unwrap(),
        format!("{HEAD}name: Personal\n")
    );

    fs::write(&local, "invalid: [").unwrap();
    assert!(!f.run(&["init"]).status.success());
    assert_eq!(fs::read_to_string(&local).unwrap(), "invalid: [");
    fs::remove_file(&local).unwrap();
    assert!(f.ok(&[]).contains("Personal"));
    f.ok(&["init"]);
    assert!(f.ok(&[]).contains("My workspace"));
}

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
    f.ok(&["check"]);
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

#[test]
fn network_publication_requires_valid_addresses_and_tls() {
    let check = |settings: &str| {
        Fixture::new(&format!(
            "server: {{{settings}}}\nservices: {{api: {{control: {{command: echo}}}}}}\n"
        ))
        .run(&["check"])
        .status
        .success()
    };
    for bad in [
        "port: 0",
        "port: 65536",
        "host: 'https://bad'",
        "host: 192.0.2.12",
        "tls: {cert: file}",
        "host: 0.0.0.0, tls: {cert: cert.pem, key: key.pem}",
    ] {
        assert!(!check(bad), "{bad}");
    }
    assert!(check(
        "host: 0.0.0.0, public_host: dev.example.org, port: 8443, tls: {cert: cert.pem, key: key.pem}"
    ));
    assert!(check("host: '::1', port: 7311"));
}

#[test]
fn nested_yaml_includes_resolve_before_overrides_and_validation() {
    let f = Fixture::new("services: !include parts/apps.yaml\n");
    fs::create_dir(f.0.join("parts")).unwrap();
    for (path, body) in [
        (
            "parts/apps.yaml",
            "api: !include service.yaml\nworker: !include ./service.yaml\n",
        ),
        (
            "parts/service.yaml",
            "<<: !include base.yaml\ntags: [!include tag.yaml]\n",
        ),
        (
            "parts/base.yaml",
            "control: {command: demo}\nname: Original\n",
        ),
        ("parts/tag.yaml", "example\n"),
        (
            "workspace.local.yaml",
            "services: !include parts/overrides.yaml\n",
        ),
        ("parts/overrides.yaml", "api: {name: Updated}\n"),
    ] {
        fs::write(f.0.join(path), body).unwrap();
    }
    f.ok(&["check"]);
    let data: Value = serde_json::from_str(&f.ok(&["status", "--format=json"])).unwrap();
    let rows = data["services"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    for row in rows {
        assert_eq!(
            row["title"],
            if row["name"] == "api" {
                "Updated"
            } else {
                "Original"
            }
        );
        assert_eq!(row["tags"][0], "example");
    }
}

#[test]
fn invalid_includes_fail_with_context() {
    let f = Fixture::new("services: !include apps.yaml\n");
    for (body, expected) in [
        ("!include ./workspace.yaml", "cyclic !include"),
        ("!include missing.yaml", "missing.yaml"),
        ("!include [api]", "expects a file path"),
        ("!include ''", "empty !include"),
        ("api: {}\napi: {}", "duplicate key"),
        ("api: {unknown: true}", "violates"),
    ] {
        fs::write(f.0.join("apps.yaml"), body).unwrap();
        let out = f.run(&["check"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(expected),
            "{body}: {err}"
        );
    }
}
