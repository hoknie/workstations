use super::action::Action;
#[derive(clap::Args)]
pub(crate) struct Options {
    /// Use the organization database for management commands
    #[arg(long, global = true)]
    pub team: bool,
    /// Bind a specific port, or 0 to select one
    #[arg(long, global = true)]
    pub port: Option<u16>,
    /// Run in the foreground
    #[arg(long, global = true)]
    pub foreground: bool,
    #[command(subcommand)]
    pub action: Option<Action>,
}
