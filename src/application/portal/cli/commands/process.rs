#[derive(clap::Subcommand)]
pub(crate) enum PortalProcess {
    #[command(flatten)]
    Common(crate::lifecycle::process::Process),
    /// Serve the organization Portal in the foreground
    Serve,
}
