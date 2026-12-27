#[derive(Clone, Debug, Default)]
pub(in crate::portal::access) struct SessionState {
    pub fresh_until: i64,
    pub session: Option<String>,
    pub local: bool,
}
