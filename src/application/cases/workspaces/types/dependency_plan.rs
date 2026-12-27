use std::collections::BTreeSet;

pub(in crate::cases::workspaces) struct DependencyPlan {
    pub roots: Vec<String>,
    pub order: Vec<String>,
    pub required: BTreeSet<String>,
    pub standalone: bool,
}
