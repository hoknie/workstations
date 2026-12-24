use super::fixture::Fixture;
use std::fs;

#[test]
fn only_successful_jetbrains_setup_warns_about_file_watchers() {
    let f = Fixture::new("");
    let args = ["init", "--auto-complete=jetbrains"];
    fs::remove_file(f.0.join("workspace.yaml")).unwrap();
    for _ in 0..2 {
        let out = f.run(&args);
        assert!(out.status.success());
        let warning = String::from_utf8(out.stderr).unwrap();
        assert!(warning.contains("File Watchers plugin"));
        assert!(warning.contains("Workstations include schemas"));
    }
    for args in [
        &["init"][..],
        &["init", "--auto-complete=vscode"],
        &["config", "sync"],
    ] {
        let out = f.run(args);
        assert!(out.status.success());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("File Watchers"));
    }
    fs::write(f.0.join(".idea/watcherTasks.xml"), "custom").unwrap();
    let failed = f.run(&args);
    assert!(!failed.status.success());
    assert!(!String::from_utf8_lossy(&failed.stderr).contains("File Watchers"));
}

#[test]
fn sync_precedes_validation_and_preserves_custom_files() {
    let f = Fixture::new("tags: !include ./other.yaml\n");
    f.ok(&["init", "--auto-complete=jetbrains"]);
    let watcher = fs::read_to_string(f.0.join(".idea/watcherTasks.xml")).unwrap();
    assert!(watcher.contains("config sync -c"));
    assert!(!watcher.contains("ruby"));
    let file = f.0.join("other.yaml");
    let first = fs::read_to_string(&file).unwrap();
    assert!(first.ends_with("\n{}\n"));
    f.ok(&["config", "sync"]);
    assert_eq!(first, fs::read_to_string(&file).unwrap());
    let foreign = "# yaml-language-server: $schema=./custom.json\n{}\n";
    fs::write(&file, foreign).unwrap();
    f.ok(&["config", "sync"]);
    assert_eq!(fs::read_to_string(file).unwrap(), foreign);
    let outside = f.0.join("custom.yaml");
    fs::write(&outside, "{}\n").unwrap();
    let linked = f.0.join("linked.yaml");
    std::os::unix::fs::symlink(&outside, &linked).unwrap();
    fs::write(f.0.join("workspace.yaml"), "tags: !include ./linked.yaml\n").unwrap();
    f.ok(&["config", "sync"]);
    assert_eq!(fs::read_to_string(outside).unwrap(), "{}\n");
}

#[test]
fn project_exclusions_preserve_existing_settings() {
    let f = Fixture::new("");
    let git = f.0.join(".gitignore");
    fs::write(&git, "# private\r\n.env").unwrap();
    let idea = f.0.join(".idea");
    fs::create_dir(&idea).unwrap();
    let module = idea.join("project.iml");
    fs::write(&module, r#"<module><content url="file://$MODULE_DIR$"><sourceFolder url="file://$MODULE_DIR$/src" /></content></module>"#).unwrap();
    let startup = idea.join("startup.xml");
    fs::write(&startup, r#"<project><component name="ProjectStartupSharedConfiguration"><configurations><configuration id="existing" name="test" /></configurations></component></project>"#).unwrap();
    for _ in 0..2 {
        f.ok(&["init", "--auto-complete=jetbrains"]);
        f.ok(&["init", "--auto-complete=vscode"]);
    }
    assert_eq!(
        fs::read_to_string(git).unwrap(),
        "# private\r\n.env\r\n/.schemas/\r\n"
    );
    let xml = fs::read_to_string(module).unwrap();
    assert!(xml.contains("sourceFolder"));
    assert_eq!(
        xml.matches(r#"<excludeFolder url="file://$MODULE_DIR$/.schemas" />"#)
            .count(),
        1
    );
    let xml = fs::read_to_string(startup).unwrap();
    assert!(xml.contains("existing"));
    assert_eq!(
        xml.matches("Shell Script.Workstations schema watch")
            .count(),
        1
    );
    assert!(
        fs::read_to_string(idea.join("runConfigurations/WorkstationsSchemaWatch.xml"))
            .unwrap()
            .contains("config sync --watch -c")
    );
    let settings: serde_json::Value =
        serde_json::from_slice(&fs::read(f.0.join(".vscode/settings.json")).unwrap()).unwrap();
    for key in ["files.exclude", "search.exclude"] {
        assert_eq!(settings[key][".schemas"], true);
    }
}

#[test]
fn live_sync_tracks_glob_without_a_save_and_prunes_the_last_schema() {
    use std::{
        process::{Command, Stdio},
        thread,
        time::{Duration, Instant},
    };
    let f = Fixture::new("services: !include ./apps/*.yml\n");
    let dir = f.0.join("apps");
    fs::create_dir(&dir).unwrap();
    f.ok(&["init", "--auto-complete=jetbrains"]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_ws"))
        .args(["config", "sync", "--watch"])
        .current_dir(&f.0)
        .env("HOME", &f.0)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let wait = |ready: &dyn Fn() -> bool| {
        let until = Instant::now() + Duration::from_secs(8);
        while !ready() {
            if Instant::now() >= until {
                return false;
            }
            thread::sleep(Duration::from_millis(40));
        }
        true
    };
    let api = dir.join("api.yml");
    let job = dir.join("job.yml");
    let old = f.0.join(".schemas/services.api.schema.json");
    let new = f.0.join(".schemas/services.job.schema.json");
    let test = std::panic::catch_unwind(|| {
        fs::write(&api, "control: {command: demo}\n").unwrap();
        assert!(wait(&|| old.exists()
            && fs::read_to_string(&api)
                .unwrap()
                .contains("services.api.schema.json")));
        fs::rename(&api, &job).unwrap();
        assert!(wait(&|| !old.exists()
            && new.exists()
            && fs::read_to_string(&job)
                .unwrap()
                .contains("services.job.schema.json")));
        fs::remove_file(&job).unwrap();
        assert!(wait(&|| !new.exists()));
        assert!(!f.run(&["config", "check"]).status.success());
        fs::write(&api, "control: {command: demo}\n").unwrap();
        assert!(wait(&|| old.exists()));
    });
    let _ = child.kill();
    child.wait().unwrap();
    if let Err(err) = test {
        std::panic::resume_unwind(err);
    }
}

#[test]
fn service_and_environment_merges_keep_typed_editor_schemas() {
    let f = Fixture::new(
        "services:\n  api:\n    <<: !include ./deps.yaml\n    control:\n      local:\n        run: echo ok\n        env:\n          <<: !include ./keys.yaml\n",
    );
    fs::write(f.0.join("deps.yaml"), "dependencies: []\n").unwrap();
    fs::write(f.0.join("keys.yaml"), "inherit: [PORT]\n").unwrap();
    f.ok(&["init", "--auto-complete=jetbrains"]);
    f.ok(&["config", "sync"]);
    for (file, field) in [("deps.yaml", "dependencies"), ("keys.yaml", "inherit")] {
        let text = fs::read_to_string(f.0.join(file)).unwrap();
        let path = text
            .lines()
            .next()
            .unwrap()
            .split_once("$schema=")
            .unwrap()
            .1;
        let schema: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(f.0.join(path)).unwrap()).unwrap();
        assert!(schema["properties"][field].is_object());
        assert!(schema.get("required").is_none());
    }
}
