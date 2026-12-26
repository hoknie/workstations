#[derive(Default)]
pub(super) struct AdminArgs {
    pub(super) task: crate::cases::servers::ServerAction,
    pub(super) list: bool,
    pub(super) name: Option<String>,
    pub(super) grants: Vec<String>,
    pub(super) ttl_seconds: Option<u64>,
    pub(super) status_only: bool,
}
