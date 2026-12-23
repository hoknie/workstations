use serde_json::Value;
use std::fs;

use super::fixture::Fixture;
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
