use serde_json::Value;
use workspaces::{Health, ResourceState};
pub(super) enum Event {
    Host(
        Vec<(usize, Value)>,
        std::sync::Arc<infrastructure::peer::PeerSnapshot>,
    ),
    Health(usize, anyhow::Result<(ResourceState, Health)>),
}
