use super::fixture::Fixture;
use std::fs;

#[test]
fn independent_branches_overlap_and_dependencies_reverse_on_stop() {
    // The independent worker waits for the end of the other branch. A serial
    // executor or a barrier between all stops and starts cannot pass this test.
    let f = Fixture::new(
        r#"
services:
  db:
    control:
      local:
        run: 'exec sleep 45'
        read_only: false
        hooks:
          before_start: [{command: 'touch db-start; sh wait worker-start'}]
          after_start: [{command: 'touch db-ready'}]
          before_stop: [{command: 'test -f api-stop && touch db-stop'}]
  api:
    dependencies: [db]
    control:
      local:
        run: 'exec sleep 45'
        read_only: false
        hooks:
          before_start: [{command: 'test -f db-ready && touch api-start'}]
          before_stop: [{command: 'touch api-stop; sh wait worker-stop'}]
  worker:
    control:
      local:
        run: 'exec sleep 45'
        read_only: false
        hooks:
          before_start: [{command: 'touch worker-start; sh wait api-start'}]
          before_stop: [{command: 'touch worker-stop; if test -f restarting; then sh wait api-start; else sh wait db-stop; fi'}]
"#,
    );
    fs::write(
        f.0.join("wait"),
        r#"
i=0
while [ ! -f "$1" ]; do
  i=$((i+1))
  [ "$i" -lt 150 ] || exit 1
  sleep 0.03
done
"#,
    )
    .unwrap();
    f.ok(&["up", "api", "worker"]);
    for marker in ["db-ready", "api-start"] {
        fs::remove_file(f.0.join(marker)).unwrap();
    }
    fs::write(f.0.join("restarting"), "").unwrap();
    f.ok(&["restart", "api", "db", "worker"]);
    for marker in ["api-stop", "worker-stop", "db-stop", "restarting"] {
        fs::remove_file(f.0.join(marker)).unwrap();
    }
    f.ok(&["down"]);
    assert!(f.0.join("db-stop").is_file());
}

#[test]
fn failed_prerequisite_blocks_its_consumers_only() {
    let f = Fixture::new(
        r#"
services:
  broken:
    control: {command: 'exit 1', read_only: false}
  blocked:
    dependencies: [broken]
    control: {command: 'touch blocked', read_only: false}
  ready:
    control: {command: 'touch ready', read_only: false}
  other:
    dependencies: [ready]
    control: {command: 'test -f ready && touch done', read_only: false}
"#,
    );
    assert!(!f.run(&["up", "blocked", "other"]).status.success());
    assert!(!f.0.join("blocked").exists());
    assert!(f.0.join("done").exists());
}
