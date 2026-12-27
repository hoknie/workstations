use std::time::Instant;

pub(super) struct StartupTarget {
    pub order: u64,
    pub profile: String,
    pub deadline: Option<Instant>,
}
