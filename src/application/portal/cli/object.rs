#[derive(clap::Args)]
pub(crate) struct Object {
    #[arg(value_parser=["list","save","remove","rotate"])]
    pub action: String,
    /// JSON object, or an ID for remove/rotate
    pub value: Option<String>,
}
