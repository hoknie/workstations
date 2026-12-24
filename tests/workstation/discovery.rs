use std::fs;

use super::fixture::{Fixture, HEAD};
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
    assert!(
        f.ok(&["-c", "config.yaml", "status"])
            .contains("explicit_app")
    );
    assert!(!f.run(&["-c", "missing.yaml", "status"]).status.success());
    assert!(f.ok(&["status"]).contains("local_app"));
    fs::write(&local, "invalid: [").unwrap();
    assert!(!f.run(&["config", "check"]).status.success());
    fs::remove_file(&local).unwrap();
    std::os::unix::fs::symlink("missing.yaml", &local).unwrap();
    assert!(!f.run(&["config", "check"]).status.success());
    fs::remove_file(&local).unwrap();
    assert!(f.ok(&["status"]).contains("home_app"));
    assert!(
        f.ok(&["--example", "config", "check"])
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
    let help = f.ok(&[]);
    assert_eq!(help, f.ok(&["--help"]));
    assert!(help.contains("config") && help.contains("status"));
    let out = f.run(&["status"]);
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
    assert!(f.run(&["config", "check"]).stderr.is_empty());
    fs::write(&local, &stale).unwrap();
    check(&["config", "check"], "ws init --schema");
    assert_eq!(fs::read_to_string(&local).unwrap(), stale);
    assert!(f.run(&["--example", "config", "check"]).stderr.is_empty());
    f.ok(&["init", "--schema"]);
    assert!(f.run(&["config", "check"]).stderr.is_empty());

    fs::write(f.0.join("my config.yaml"), &stale).unwrap();
    check(
        &["config", "check", "-c", "my config.yaml"],
        "ws -c 'my config.yaml' init --schema",
    );
    fs::remove_file(&local).unwrap();
    f.ok(&["init", "--global"]);
    fs::write(f.0.join(".config/workstation/workspace.yaml"), &stale).unwrap();
    check(&["config", "check"], "ws init --global --schema");
    f.ok(&["init", "--global", "--schema"]);
    assert!(f.run(&["config", "check"]).stderr.is_empty());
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
    f.ok(&["config", "check"]);
    f.ok(&["init", "--schema"]);
    f.ok(&["init", "--schema"]);
    assert_eq!(fs::read_to_string(&local).unwrap(), expected);
    f.ok(&["config", "check"]);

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
        f.ok(&["config", "check"])
            .contains(".config/workstation/workspace.yaml")
    );
    fs::write(&home, format!("{HEAD}name: Personal\n")).unwrap();

    f.ok(&["init"]);
    assert!(f.ok(&["config", "check"]).contains("0 resources"));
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
    assert!(f.ok(&["status"]).contains("Personal"));
    f.ok(&["init"]);
    assert!(f.ok(&["status"]).contains("My workspace"));
}

#[test]
fn config_render_expands_includes_and_applies_overrides() {
    let f = Fixture::new("name: base\nservices: !include services.yaml\n");
    fs::write(
        f.0.join("services.yaml"),
        "api: {control: {command: demo}}\n",
    )
    .unwrap();
    fs::write(f.0.join("workspace.local.yaml"), "name: patched\n").unwrap();
    let yaml = f.ok(&["config", "render"]);
    assert_eq!(yaml, f.ok(&["config", "render", "--format=yaml"]));
    let doc: serde_json::Value = yaml_serde::from_str(&yaml).unwrap();
    let json = f.ok(&["config", "render", "--format=json"]);
    assert_eq!(
        doc,
        serde_json::from_str::<serde_json::Value>(&json).unwrap()
    );
    assert_eq!(doc["name"], "patched");
    assert_eq!(doc["services"]["api"]["control"]["command"], "demo");
    assert!(
        !f.run(&["config", "render", "--format=std"])
            .status
            .success()
    );
    fs::write(f.0.join("services.yaml"), "[").unwrap();
    let invalid = f.run(&["config", "render"]);
    assert!(!invalid.status.success() && invalid.stdout.is_empty());
}

#[test]
fn removed_top_level_commands_are_rejected_by_the_parser() {
    let f = Fixture::new("services: {}\n");
    for name in ["check", "sync", "bind", "admin"] {
        let output = f.run(&[name, "--help"]);
        assert_eq!(output.status.code(), Some(2), "{name}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("unrecognized subcommand"));
    }
}
