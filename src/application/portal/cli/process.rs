#[derive(clap::Subcommand)]
pub(crate) enum PortalProcess {
    #[command(flatten)]
    Common(crate::cli::process::Process),
    /// Serve the organization Portal in the foreground
    Serve,
}
