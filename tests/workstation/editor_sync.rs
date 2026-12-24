use super::fixture::Fixture;
use std::fs;

#[test]
fn sync_precedes_validation_and_preserves_custom_files() {
    let f = Fixture::new("tags: !include ./other.yaml\n");
    f.ok(&["init", "--auto-complete=jetbrains"]);
    let watcher = fs::read_to_string(f.0.join(".idea/watcherTasks.xml")).unwrap();
    assert!(watcher.contains("sync -c"));
    assert!(!watcher.contains("ruby"));
    let file = f.0.join("other.yaml");
    let first = fs::read_to_string(&file).unwrap();
    assert!(first.ends_with("\n{}\n"));
    f.ok(&["sync"]);
    assert_eq!(first, fs::read_to_string(&file).unwrap());
    let foreign = "# yaml-language-server: $schema=./custom.json\n{}\n";
    fs::write(&file, foreign).unwrap();
    f.ok(&["sync"]);
    assert_eq!(fs::read_to_string(file).unwrap(), foreign);
    let outside = f.0.join("custom.yaml");
    fs::write(&outside, "{}\n").unwrap();
    let linked = f.0.join("linked.yaml");
    std::os::unix::fs::symlink(&outside, &linked).unwrap();
    fs::write(f.0.join("workspace.yaml"), "tags: !include ./linked.yaml\n").unwrap();
    f.ok(&["sync"]);
    assert_eq!(fs::read_to_string(outside).unwrap(), "{}\n");
}
