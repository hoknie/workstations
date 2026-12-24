use std::fs;

use super::fixture::Fixture;
use crate::support;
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
fn standalone_start_keeps_endpoint_variables_and_checks_permissions() {
    let f = Fixture::new(
        r#"
services:
  dep:
    endpoints: {http: {url: 'http://localhost:1234'}}
    control: {command: 'echo dep >> trace', read_only: false}
  api:
    dependencies: [dep]
    control: {command: 'echo ${services.dep.endpoints.http.url} >> trace', read_only: false}
  denied:
    control: {command: 'echo denied >> trace', read_only: true}
"#,
    );
    for targets in [vec![], vec!["api", "denied"], vec!["denied"]] {
        let mut args = vec!["up", "--no-deps"];
        args.extend(targets);
        assert!(!f.run(&args).status.success());
    }
    f.ok(&["up", "--no-deps", "api"]);
    let trace = f.0.join("trace");
    assert_eq!(
        fs::read_to_string(&trace).unwrap(),
        "http://localhost:1234\n"
    );
    f.ok(&["up", "--no-deps", "api", "dep", "api"]);
    assert_eq!(
        fs::read_to_string(&trace).unwrap(),
        "http://localhost:1234\ndep\nhttp://localhost:1234\n"
    );
    fs::write(&trace, "").unwrap();
    f.ok(&["up", "api"]);
    assert_eq!(
        fs::read_to_string(trace).unwrap(),
        "dep\nhttp://localhost:1234\n"
    );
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
    let config = f.0.join("workspace.yaml");
    let source = fs::read_to_string(&config).unwrap();
    fs::write(
        config,
        source.replace(
            "services: [jobs]",
            "services: [jobs]\n        include_dependencies: true",
        ),
    )
    .unwrap();
    let calls = f.0.join("calls");
    fs::write(&calls, "").unwrap();
    f.ok(&["--set", &path, "up", "--no-deps", "worker"]);
    assert!(
        fs::read_to_string(&calls)
            .unwrap()
            .contains("up -d --no-deps -- jobs")
    );
    fs::write(&calls, "").unwrap();
    f.ok(&["--set", &path, "restart", "--no-deps", "worker"]);
    let restarted = fs::read_to_string(&calls).unwrap();
    assert!(restarted.contains("stop") && restarted.contains("up -d --no-deps -- jobs"));
    f.ok(&["--set", &path, "up", "worker"]);
    assert!(fs::read_to_string(calls).unwrap().contains("up -d -- jobs"));
}

#[test]
fn postgres_credentials_reach_hooks_and_process_on_first_start() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new(
        r#"
infrastructure:
  postgres:
    endpoints: {local: {url: "127.0.0.1:15433"}}
    control:
      compose:
        file: compose.yaml
        services: [db]
        read_only: false
        wait_healthy: true
        provision_postgres: {exclude: [legacy]}
services:
  worker:
    dependencies: ["i:postgres"]
    control:
      local:
        read_only: false
        env: {vars: {PGPORT: "9999"}}
        hooks:
          before_start:
            - command: 'test "$PGUSER:$PGDATABASE:$PGPORT" = worker:worker:9999 && test -n "$PGPASSWORD" && touch prepared'
        run: 'test "$DATABASE_URL" = "postgresql://worker:$PGPASSWORD@127.0.0.1:15433/worker" && touch log-ready && exec sleep 30'
  legacy:
    dependencies: ["i:postgres"]
    control:
      local:
        read_only: false
        run: exec sleep 30
        hooks:
          before_start: [{command: 'test -z "$PGPASSWORD"'}]
  other:
    control:
      local:
        read_only: false
        run: exec sleep 30
        hooks:
          before_start: [{command: 'test -z "$PGPASSWORD"'}]
"#,
    );
    let docker = f.0.join("docker");
    fs::write(
        &docker,
        r#"#!/bin/sh
case " $* " in
  *" exec "*)
    test ! -f forbid-setup || exit 1
    test "$WS_DB_NAME" = worker || exit 1
    cat >/dev/null
    if [ -n "$WS_DB_PASSWORD" ]; then
      touch provisioned
    elif [ -f provisioned ]; then
      echo 't|worker'
    else
      echo 'f|'
    fi ;;
  *" ps "*) echo '[{"Service":"db","State":"running","Health":"healthy"}]' ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&docker, fs::Permissions::from_mode(0o700)).unwrap();
    let path = format!("PATH={}:/usr/bin:/bin", f.0.display());
    f.ok(&["--set", &path, "up", "worker", "other", "legacy"]);
    support::wait_for_log_marker(&f.0);
    let file = f.0.join("var/postgres/worker.env");
    let contents = fs::read_to_string(&file).unwrap();
    let password = contents
        .lines()
        .find_map(|line| line.strip_prefix("PGPASSWORD="))
        .unwrap();
    let snapshot = f.ok(&["--set", &path, "status", "--json"]);
    f.ok(&["--set", &path, "up", "i:postgres"]);
    fs::write(f.0.join("forbid-setup"), "").unwrap();
    fs::remove_file(f.0.join("prepared")).unwrap();
    f.ok(&["--set", &path, "restart", "worker"]);
    assert!(f.0.join("prepared").exists());
    f.ok(&["--set", &path, "stop", "worker"]);
    fs::remove_file(f.0.join("prepared")).unwrap();
    f.ok(&["--set", &path, "up", "worker"]);
    assert!(f.0.join("prepared").exists());
    fs::remove_file(f.0.join("forbid-setup")).unwrap();
    f.ok(&["--set", &path, "stop", "worker", "other", "legacy"]);
    assert!(!snapshot.contains(password));
    assert!(f.0.join("prepared").exists());
    assert!(f.0.join("provisioned").exists());
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(contents, fs::read_to_string(&file).unwrap());
    assert!(!f.0.join("var/postgres/legacy.env").exists());
    assert!(!f.0.join("var/postgres/other.env").exists());
    fs::remove_file(&file).unwrap();
    assert!(
        !f.run(&["--set", &path, "up", "i:postgres"])
            .status
            .success()
    );
    assert!(!file.exists());
}

#[test]
fn logs_tail_all_and_permissions() {
    let f = Fixture::new(
        r#"
services:
  reader:
    control:
      local:
        read_only: false
        run: 'seq 1 155 && echo last && touch log-ready && exec sleep 30'
  secret:
    control:
      local:
        read_only: false
        permissions: {logs: false}
        run: 'echo forbidden && exec sleep 30'
"#,
    );
    f.ok(&["up"]);
    support::wait_for_log_marker(&f.0);
    let recent = f.ok(&["logs", "reader"]);
    let all = f.ok(&["logs"]);
    let full = f.ok(&["logs", "--tail", "120", "--no-follow"]);
    let empty = f.ok(&["logs", "reader", "--tail", "0", "--no-follow"]);
    let denied = f.run(&["logs", "secret"]);
    f.ok(&["down"]);
    assert_eq!(recent.lines().count(), 50);
    assert_eq!(all.lines().count(), 50);
    assert_eq!(full.lines().count(), 120);
    assert!(full.lines().all(|l| l.starts_with("[reader] ")));
    assert!(full.trim().ends_with("last"));
    assert!(empty.is_empty());
    assert!(!denied.status.success());
}
