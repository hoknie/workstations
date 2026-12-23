use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

// "up" confirms spawn, but the child writes its first log line asynchronously.
pub fn wait_for_log_marker(root: &Path) {
    let marker = root.join("log-ready");
    let deadline = Instant::now() + Duration::from_secs(5);
    while !marker.try_exists().unwrap() {
        assert!(Instant::now() < deadline, "missing {}", marker.display());
        thread::sleep(Duration::from_millis(10));
    }
}
