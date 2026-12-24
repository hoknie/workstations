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
    assert!(!f.0.join(".schemas").exists());
    assert!(!f.0.join(".schemas/workspace.schema.json").exists());

    fs::remove_file(&workspace).unwrap();
    let args = ["init", "--auto-complete=jetbrains"];
    f.ok(&args);
    let original = fs::read_to_string(&workspace).unwrap();
    assert!(!f.0.join("workspace.schema.json").exists());
    assert!(!f.0.join("schemas").exists());
    assert!(
        original.starts_with("# yaml-language-server: $schema=./.schemas/workspace.schema.json\n")
    );
    let schema: serde_json::Value =
        serde_json::from_slice(&fs::read(f.0.join(".schemas/workspace.schema.json")).unwrap())
            .unwrap();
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
    let item =
        &schema["definitions"]["resource"]["properties"]["dependencies"]["anyOf"][1]["items"];
    let path = regex::Regex::new(item["if"]["pattern"].as_str().unwrap()).unwrap();
    for id in [
        "i:kafka",
        "infra:jaeger",
        "s:api",
        "service:tag:core",
        "api",
        "i:test.yaml",
    ] {
        assert!(!path.is_match(id), "{id}");
    }
    for file in ["./kafka.yaml", "../items/link.yml", "dependency.yaml"] {
        assert!(path.is_match(file), "{file}");
    }
    assert_eq!(item["then"]["$ref"], "#/definitions/includePath");
    assert_eq!(item["else"]["allOf"][0]["$ref"], "#/definitions/dependency");
    assert!(f.0.join(".idea/watcherTasks.xml").is_file());
    f.ok(&args);
    assert_eq!(original, fs::read_to_string(&workspace).unwrap());
    f.ok(&["config", "check"]);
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
    assert!(!f.0.join(".schemas/workspace.schema.json").exists());
    fs::remove_file(&tasks).unwrap();
    f.ok(&args);
    assert!(
        fs::read_to_string(&tasks)
            .unwrap()
            .contains("config sync -c &quot;$ProjectFileDir$/my config.yaml&quot;")
    );
    assert!(fs::read_to_string(&custom).unwrap().ends_with(HEAD));
}

#[test]
fn jetbrains_watcher_follows_nested_includes_and_cleans_up() {
    let f = Fixture::new("services: {}\n");
    f.ok(&["init", "--auto-complete=jetbrains"]);
    let sync = || {
        f.ok(&["config", "sync"]);
    };
    let path = f.0.join("workspace.yaml");
    let original = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{original}tags: !include ./tags.yaml\n")).unwrap();
    sync();
    let tags = f.0.join("tags.yaml");
    let empty = fs::read_to_string(&tags).unwrap();
    assert!(empty.contains("./.schemas/tags.schema.json"));
    assert!(empty.ends_with("\n{}\n"));
    f.ok(&["config", "check"]);
    // Legacy filenames use the hash of the schema before the Compose guard.
    use sha2::{Digest, Sha256};
    let mut schema: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(f.0.join(".schemas/tags.schema.json")).unwrap())
            .unwrap();
    let fields = schema.as_object_mut().unwrap();
    fields.remove("$schema");
    fields.remove("definitions");
    fields["properties"].as_object_mut().unwrap().remove("<<");
    let hash = format!("{:x}", Sha256::digest(schema.to_string()));
    let legacy = &format!(".schemas/include-{}.schema.json", &hash[..16]);
    fs::rename(f.0.join(".schemas/tags.schema.json"), f.0.join(legacy)).unwrap();
    fs::write(&tags, empty.replace(".schemas/tags.schema.json", legacy)).unwrap();
    sync();
    assert_eq!(fs::read_to_string(&tags).unwrap(), empty);
    assert!(!f.0.join(legacy).exists());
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
    f.ok(&["config", "check"]);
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
            .contains("../.schemas/services.schema.json")
    );
    fs::write(&list, "api: !include ./parts/worker.yaml\n").unwrap();
    sync();
    let child = f.0.join("nested/parts/worker.yaml");
    let template = fs::read_to_string(&child).unwrap();
    assert!(
        template.starts_with(
            "# yaml-language-server: $schema=../../.schemas/services.api.schema.json\n"
        )
    );
    assert!(template.contains("control:\n  command:"));
    let legacy = ".schemas/resource.schema.json";
    fs::rename(
        f.0.join(".schemas/services.api.schema.json"),
        f.0.join(legacy),
    )
    .unwrap();
    fs::write(
        &child,
        template.replace(".schemas/services.api.schema.json", legacy),
    )
    .unwrap();
    sync();
    assert_eq!(fs::read_to_string(&child).unwrap(), template);
    assert!(!f.0.join(legacy).exists());
    let edited = template.replace("command: ''", "command: echo ok");
    fs::write(&child, &edited).unwrap();
    sync();
    f.ok(&["config", "check"]);
    assert_eq!(fs::read_to_string(&child).unwrap(), edited);
    fs::write(&path, original).unwrap();
    sync();
    let resource = f.0.join(".schemas/services.api.schema.json");
    assert!(resource.is_file());
    fs::remove_file(child).unwrap();
    sync();
    assert!(!resource.exists());
}

#[test]
fn vscode_init_installs_local_extension_and_coexists_with_jetbrains() {
    let f = Fixture::new("");
    fs::remove_file(f.0.join("workspace.yaml")).unwrap();
    let args = ["init", "--auto-complete=vscode"];
    f.ok(&args);
    let dir = f.0.join(".vscode");
    let ext = dir.join("extensions/workstations-includes");
    let read =
        |file| -> serde_json::Value { serde_json::from_slice(&fs::read(file).unwrap()).unwrap() };
    assert_eq!(
        read(dir.join("settings.json"))["yaml.customTags"][0],
        "!include scalar"
    );
    assert_eq!(
        read(dir.join("extensions.json"))["recommendations"][0],
        "redhat.vscode-yaml"
    );
    let manifest = read(ext.join("package.json"));
    assert!(ext.join(manifest["main"].as_str().unwrap()).is_file());
    assert_eq!(
        manifest["capabilities"]["untrustedWorkspaces"]["supported"],
        false
    );
    assert!(!f.0.join(".schemas/sync_includes.rb").exists());
    assert!(!f.0.join(".idea").exists());
    f.ok(&args);
    f.ok(&["init", "--auto-complete=jetbrains"]);
    f.ok(&args);
    assert!(f.0.join(".idea/watcherTasks.xml").is_file());
    f.ok(&["config", "check"]);
}

#[test]
fn vscode_init_preserves_jsonc_and_rejects_symlinked_extension_directories() {
    let f = Fixture::new("");
    let dir = f.0.join(".vscode");
    fs::create_dir(&dir).unwrap();
    let settings = "{\n// keep\n\"yaml.customTags\": [\"!other\"],\n}";
    fs::write(dir.join("settings.json"), settings).unwrap();
    fs::write(dir.join("extensions.json"), "{ /* existing */ }").unwrap();
    std::os::unix::fs::symlink(&f.0, dir.join("extensions")).unwrap();
    let args = ["init", "--auto-complete=vscode"];
    assert!(!f.run(&args).status.success());
    assert!(!f.0.join(".schemas").exists());
    fs::remove_file(dir.join("extensions")).unwrap();
    f.ok(&args);
    assert_eq!(
        fs::read_to_string(dir.join("settings.json")).unwrap(),
        settings
    );
    assert_eq!(
        fs::read_to_string(dir.join("extensions.json")).unwrap(),
        "{ /* existing */ }"
    );
}

#[test]
fn jetbrains_disambiguates_only_compose_like_includes() {
    let f = Fixture::new("tags: !include ./groups.yaml\n");
    let groups = f.0.join("groups.yaml");
    let services = "services:\n  core: {visible: false}\n";
    fs::write(&groups, services).unwrap();
    f.ok(&["init", "--auto-complete=vscode"]);
    let sync = || {
        f.ok(&["config", "sync"]);
        fs::read_to_string(&groups).unwrap()
    };
    assert!(!sync().contains("<<:"));
    f.ok(&["init", "--auto-complete=jetbrains"]);
    let compose = f.0.join("docker-compose.local.yml");
    fs::write(&compose, "services: {api: {image: example}}\n").unwrap();
    let marked = sync();
    assert!(marked.ends_with(&format!("<<: {{}}\n{services}")));
    let path = marked
        .lines()
        .next()
        .unwrap()
        .split_once("$schema=")
        .unwrap()
        .1;
    let schema: serde_json::Value =
        serde_json::from_slice(&fs::read(f.0.join(path)).unwrap()).unwrap();
    assert_eq!(schema["properties"]["<<"]["type"], "object");
    assert_eq!(schema["properties"]["<<"]["maxProperties"], 0);
    assert_eq!(schema["properties"]["<<"]["additionalProperties"], false);
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(marked, sync());
    assert_eq!(
        fs::read_to_string(&compose).unwrap(),
        "services: {api: {image: example}}\n"
    );
    f.ok(&["config", "check"]);
    fs::write(&groups, "# note\r\n---\r\n{services: {}}\r\n").unwrap();
    assert!(sync().ends_with("# note\r\n---\r\n{<<: {}, services: {}}\r\n"));
    f.ok(&["config", "check"]);
    fs::write(&groups, "services: {}\ninfrastructure: {}\n").unwrap();
    assert!(!sync().contains("<<:"));
    fs::write(&groups, "services: !include ./more.yaml\n").unwrap();
    assert!(!sync().contains("<<:"));
}
