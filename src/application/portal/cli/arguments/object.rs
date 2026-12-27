#[derive(clap::Args)]
pub(crate) struct Object {
    #[arg(value_enum)]
    pub action: crate::portal::access::AdminAction,
    /// JSON object, or an ID for remove/rotate
    pub value: Option<String>,
}
