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
fn init_auto_complete_is_optional_local_and_repeatable() {
    let f = Fixture::new("");
    let workspace = f.0.join("workspace.yaml");
    fs::remove_file(&workspace).unwrap();
    assert!(!f.run(&["init", "--auto-complete=unknown"]).status.success());
    assert!(!workspace.exists());
    f.ok(&["init"]);
    assert!(!f.0.join(".idea").exists());
    assert!(!f.0.join("schemas").exists());
    assert!(!f.0.join("workspace.schema.json").exists());

    fs::remove_file(&workspace).unwrap();
    let args = ["init", "--auto-complete=jetbrains"];
    f.ok(&args);
    let original = fs::read_to_string(&workspace).unwrap();
    assert!(original.starts_with("# yaml-language-server: $schema=./workspace.schema.json\n"));
    let schema: serde_json::Value =
        serde_json::from_slice(&fs::read(f.0.join("workspace.schema.json")).unwrap()).unwrap();
    for key in ["tags", "server", "ui", "connections", "profiles", "compose"] {
        assert_eq!(
            schema["properties"][key]["anyOf"][0]["$ref"], "#/definitions/includePath",
            "{key}"
        );
    }
    assert_eq!(schema["properties"]["name"]["type"], "string");
    assert_eq!(
        schema["definitions"]["resource"]["properties"]["control"]["anyOf"][0]["$ref"],
        "#/definitions/includePath"
    );
    for name in ["schemas/sync_includes.rb", ".idea/watcherTasks.xml"] {
        assert!(f.0.join(name).is_file());
    }
    f.ok(&args);
    assert_eq!(original, fs::read_to_string(&workspace).unwrap());
    f.ok(&["check"]);
    assert!(
        !f.run(&["init", "--example", "--auto-complete=jetbrains"])
            .status
            .success()
    );
}

#[test]
fn init_auto_complete_respects_target_and_existing_watchers() {
    let f = Fixture::new("");
    f.ok(&["init", "--global", "--schema", "--auto-complete=jetbrains"]);
    assert!(
        f.0.join(".config/workstation/.idea/watcherTasks.xml")
            .is_file()
    );
    let custom = f.0.join("my config.yaml");
    fs::write(&custom, HEAD).unwrap();
    fs::create_dir(f.0.join(".idea")).unwrap();
    let tasks = f.0.join(".idea/watcherTasks.xml");
    fs::write(&tasks, "custom").unwrap();
    let args = [
        "-c",
        "my config.yaml",
        "init",
        "--auto-complete",
        "jetbrains",
    ];
    let failure = f.run(&args);
    assert!(!failure.status.success());
    assert!(String::from_utf8_lossy(&failure.stderr).contains("watcherTasks.xml"));
    assert_eq!(fs::read_to_string(&tasks).unwrap(), "custom");
    assert_eq!(fs::read_to_string(&custom).unwrap(), HEAD);
    assert!(!f.0.join("workspace.schema.json").exists());
    fs::remove_file(&tasks).unwrap();
    f.ok(&args);
    assert!(
        fs::read_to_string(f.0.join("schemas/sync_includes.rb"))
            .unwrap()
            .contains("ROOT + 'my config.yaml'")
    );
    assert!(fs::read_to_string(&custom).unwrap().ends_with(HEAD));
}

#[test]
fn jetbrains_watcher_follows_nested_includes_and_cleans_up() {
    let ruby = std::path::Path::new("/usr/bin/ruby");
    if !ruby.is_file() {
        return;
    }
    let f = Fixture::new("services: {}\n");
    f.ok(&["init", "--auto-complete=jetbrains"]);
    let sync = || {
        let output = std::process::Command::new(ruby)
            .current_dir(&f.0)
            .arg("schemas/sync_includes.rb")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    let path = f.0.join("workspace.yaml");
    let original = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{original}tags: !include ./tags.yaml\n")).unwrap();
    sync();
    let tags = f.0.join("tags.yaml");
    let empty = fs::read_to_string(&tags).unwrap();
    assert!(empty.ends_with("\n{}\n"));
    f.ok(&["check"]);
    fs::write(&tags, empty.trim_end_matches("{}\n")).unwrap();
    sync();
    assert_eq!(fs::read_to_string(&tags).unwrap(), empty);
    fs::write(&tags, "services:\n  core: !include ./core.yaml\n").unwrap();
    sync();
    assert!(
        fs::read_to_string(f.0.join("core.yaml"))
            .unwrap()
            .ends_with("\n{}\n")
    );
    f.ok(&["check"]);
    fs::write(
        &path,
        original.replace("services: {}", "services: !include ./nested/list.yml"),
    )
    .unwrap();
    sync();
    let list = f.0.join("nested/list.yml");
    assert!(
        fs::read_to_string(&list)
            .unwrap()
            .contains("../schemas/services.schema.json")
    );
    fs::write(&list, "api: !include ./parts/worker.yaml\n").unwrap();
    sync();
    let child = f.0.join("nested/parts/worker.yaml");
    let template = fs::read_to_string(&child).unwrap();
    assert!(
        template
            .starts_with("# yaml-language-server: $schema=../../schemas/resource.schema.json\n")
    );
    assert!(template.contains("control:\n  command:"));
    let edited = template.replace("command: ''", "command: echo ok");
    fs::write(&child, &edited).unwrap();
    sync();
    f.ok(&["check"]);
    assert_eq!(fs::read_to_string(&child).unwrap(), edited);
    fs::write(&path, original).unwrap();
    sync();
    let resource = f.0.join("schemas/resource.schema.json");
    assert!(resource.is_file());
    fs::remove_file(child).unwrap();
    sync();
    assert!(!resource.exists());
}
