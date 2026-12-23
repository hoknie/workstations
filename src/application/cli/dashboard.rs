use clap::Subcommand;

#[derive(Subcommand)]
pub(super) enum Dashboard {
    /// Reload the dashboard and print its URL, leaving services running
    Restart,
    /// Cancel the current dashboard operation immediately
    Cancel,
    /// Stop only the dashboard for this workspace
    Stop,
}
