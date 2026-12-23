use serde_json::Value;

use std::time::Duration;
use workspaces::text;

pub(super) fn duration(v: &Value, default: u64) -> Duration {
    let s = text(v);
    let n = s
        .trim_end_matches(['m', 's'])
        .parse::<u64>()
        .unwrap_or(default);
    if s.ends_with("ms") {
        Duration::from_millis(n)
    } else if s.ends_with('m') {
        Duration::from_secs(n.saturating_mul(60))
    } else {
        Duration::from_secs(n)
    }
}
