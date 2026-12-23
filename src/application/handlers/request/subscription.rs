#[derive(serde::Deserialize)]
pub(crate) struct Subscription {
    pub(crate) resume: Option<String>,
}
