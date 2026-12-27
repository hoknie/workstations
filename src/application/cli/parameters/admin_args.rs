#[derive(Default)]
pub(in crate::cli) struct AdminArgs {
    pub(in crate::cli) task: crate::cases::servers::ServerAction,
    pub(in crate::cli) list: bool,
    pub(in crate::cli) name: Option<String>,
    pub(in crate::cli) grants: Vec<String>,
    pub(in crate::cli) ttl_seconds: Option<u64>,
    pub(in crate::cli) status_only: bool,
}
