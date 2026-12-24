use std::fs;

use super::fixture::{Fixture, HEAD};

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
