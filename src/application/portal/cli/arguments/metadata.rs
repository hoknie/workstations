#[derive(clap::Args)]
pub(crate) struct Metadata {
    #[arg(long)]
    pub description: Option<String>,
    #[arg(long)]
    pub environment: Option<String>,
    #[arg(long)]
    pub owner: Option<String>,
}
