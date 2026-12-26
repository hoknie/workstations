#[derive(clap::Args)]
pub(crate) struct Manage {
    #[arg(value_parser=["list","add","remove","update"])]
    pub action: String,
    /// File, organization URL, or registration ID for remove/update
    pub target: Option<String>,
    #[arg(long)]
    pub name: Option<String>,
    #[arg(long)]
    pub path: Option<std::path::PathBuf>,
    #[arg(long)]
    pub url: Option<String>,
    /// Use env:NAME or file:PATH to keep a key out of shell history
    #[arg(long)]
    pub token: Option<String>,
    #[arg(long)]
    pub description: Option<String>,
    #[arg(long)]
    pub environment: Option<String>,
    #[arg(long)]
    pub owner: Option<String>,
}
