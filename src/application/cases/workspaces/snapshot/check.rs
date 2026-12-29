use std::time::Instant;
use workspaces::Health;
// A generation identifies a single probe, not an authorization or resource ID.
// Cache only the observation; each request rebuilds and projects its own rows.
pub(super) struct Check {
    pub(super) target: u64,
    pub(super) generation: String,
    pub(super) started: Instant,
    pub(super) pending: bool,
    pub(super) health: Option<Health>,
}

impl Check {
    pub(super) fn new(target: u64) -> Self {
        Self {
            target,
            generation: uuid::Uuid::new_v4().to_string(),
            started: Instant::now(),
            pending: true,
            health: None,
        }
    }
}
