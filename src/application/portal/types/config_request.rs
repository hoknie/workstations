#[derive(Clone, Copy)]
pub(crate) enum ConfigRequest<'a> {
    Read,
    History,
    Edit(&'a serde_json::Value),
}
