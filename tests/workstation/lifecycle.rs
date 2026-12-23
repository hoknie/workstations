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
